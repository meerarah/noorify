//! HTTP handlers.

use crate::{
    AppState,
    cycle::{self, ActivePeriod},
    db,
    prayer::{self, Prayer, PrayerTimes},
    session::UserPool,
};
use askama::Template;
use axum::{
    Extension,
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Local, NaiveDate};
use sqlx::SqlitePool;
use std::collections::HashMap;

// Location coordinates are resolved dynamically from `prayer::LOCATIONS`.

/// Wraps any error into a 500 response.
pub struct AppError(anyhow::Error);

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        eprintln!("error: {:#}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong").into_response()
    }
}

/// One row in the solat list.
pub struct Row {
    slug: &'static str,
    label: &'static str,
    time: String,
    btn_text: &'static str,
    btn_class: &'static str,
}

#[derive(Template)]
#[template(path = "solat_list.html")]
pub struct SolatList {
    rows: Vec<Row>,
    done: usize,
    active_period: Option<ActivePeriod>,
}

pub struct SolatDayBar {
    label: String,
    count: i64,
    height_pct: i64,
    is_today: bool,
}

#[derive(Template)]
#[template(path = "index.html")]
pub struct IndexPage {
    nav: &'static str,
    period_enabled: bool,
    date_label: String,
    next_label: String,
    next_at_ms: i64,
    error: Option<String>,
    list: SolatList,
    week_bars: Vec<SolatDayBar>,
    week_total: i64,
}

/// Status cycle when tapping: none -> done -> late -> missed -> none
fn next_status(current: Option<&str>) -> Option<&'static str> {
    match current {
        None => Some("done"),
        Some("done") => Some("late"),
        Some("late") => Some("missed"),
        _ => None,
    }
}

/// Get today's times for the user's selected location, from cache if possible.
async fn times_for(state: &AppState, date: NaiveDate, loc_slug: &str) -> anyhow::Result<PrayerTimes> {
    if let Some((d, slug, t)) = state.cache.lock().unwrap().as_ref() {
        if *d == date && slug == loc_slug {
            return Ok(t.clone());
        }
    }
    let loc = prayer::find_location(loc_slug);
    let t = prayer::fetch(&state.http, loc.lat, loc.lng, date).await?;
    *state.cache.lock().unwrap() = Some((date, loc.slug.to_string(), t.clone()));
    Ok(t)
}

fn build_list(
    times: Option<&PrayerTimes>,
    log: &HashMap<String, String>,
    active_period: Option<ActivePeriod>,
) -> SolatList {
    let rows: Vec<Row> = Prayer::ALL
        .into_iter()
        .map(|p| {
            let (btn_text, btn_class) = match log.get(p.slug()).map(String::as_str) {
                Some("done") => ("Done", "status done"),
                Some("late") => ("Late", "status late"),
                Some("missed") => ("Missed", "status missed"),
                _ => ("Mark", "status"),
            };
            Row {
                slug: p.slug(),
                label: p.label(),
                time: times.map_or("--:--".into(), |t| t.get(p).format("%H:%M").to_string()),
                btn_text,
                btn_class,
            }
        })
        .collect();
    let done = log.values().filter(|s| *s == "done" || *s == "late").count();
    SolatList { rows, done, active_period }
}

async fn active_period_today(pool: &SqlitePool, today: NaiveDate) -> anyhow::Result<(bool, Option<ActivePeriod>)> {
    let enabled = db::period_enabled(pool).await?;
    if !enabled {
        return Ok((false, None));
    }
    let periods = db::all_periods(pool).await?;
    Ok((true, cycle::active_on(&periods, today, today)))
}

pub async fn index(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
) -> Result<Html<String>, AppError> {
    let now = Local::now();
    let today = now.date_naive();
    let log = db::day_log(&pool, today).await?;
    let (period_enabled, active_period) = active_period_today(&pool, today).await?;
    let loc_slug = db::prayer_location(&pool).await?;
    let loc = prayer::find_location(&loc_slug);

    let (times, error) = match times_for(&state, today, &loc_slug).await {
        Ok(t) => (Some(t), None),
        Err(e) => (None, Some(format!("Couldn't load prayer times: {e}"))),
    };

    let (next_label, next_at_ms) = match &times {
        Some(t) => {
            let (p, at) = prayer::next_prayer(t, now.naive_local());
            let ms = at
                .and_local_timezone(Local)
                .single()
                .map_or(0, |d| d.timestamp_millis());
            (p.label().to_string(), ms)
        }
        None => (String::new(), 0),
    };

    let daily = db::solat_daily_counts(&pool, today, 7).await?;
    let week_total: i64 = daily.iter().map(|(_, c)| *c).sum();
    let week_bars: Vec<SolatDayBar> = daily
        .into_iter()
        .map(|(d, c)| SolatDayBar {
            label: if d == today { "Today".into() } else { d.format("%a").to_string() },
            count: c,
            height_pct: (c * 20).clamp(0, 100),
            is_today: d == today,
        })
        .collect();

    let page = IndexPage {
        nav: "solat",
        period_enabled,
        date_label: format!("{} · {}", loc.label, now.format("%A, %-d %b")),
        next_label,
        next_at_ms,
        error,
        list: build_list(times.as_ref(), &log, active_period),
        week_bars,
        week_total,
    };
    Ok(Html(page.render()?))
}

/// htmx endpoint: cycle a prayer's status and return the updated list.
pub async fn toggle(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let Ok(p) = slug.parse::<Prayer>() else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let today = Local::now().date_naive();
    let (_, active_period) = active_period_today(&pool, today).await?;
    let log = db::day_log(&pool, today).await?;
    let next = next_status(log.get(p.slug()).map(String::as_str));
    db::set_status(&pool, today, p.slug(), next).await?;

    let log = db::day_log(&pool, today).await?;
    let loc_slug = db::prayer_location(&pool).await?;
    let times = times_for(&state, today, &loc_slug).await.ok();
    Ok(Html(build_list(times.as_ref(), &log, active_period).render()?).into_response())
}

#[cfg(test)]
mod tests {
    use super::next_status;

    #[test]
    fn status_cycles_back_to_none() {
        let mut s = None;
        let mut seen = vec![];
        for _ in 0..4 {
            s = next_status(s);
            seen.push(s);
        }
        assert_eq!(seen, vec![Some("done"), Some("late"), Some("missed"), None]);
    }
}
