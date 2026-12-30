//! Period tracker & ML cycle forecasting HTTP handlers (with interactive calendar).

use crate::{
    AppState,
    cycle::{self, ActivePeriod, PeriodRecord},
    db,
    routes::AppError,
};
use askama::Template;
use axum::{
    extract::{Form, Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Datelike, Duration, Local, Months, NaiveDate};
use serde::Deserialize;

const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

pub struct CalCell {
    day: u32,
    date: String,
    classes: String,
    dot: &'static str,
}

pub struct OptionItem {
    value: String,
    label: String,
    selected: bool,
}

pub struct SelectedPeriodInfo {
    id: i64,
    day_number: i64,
    is_istihadah: bool,
    flow: String,
    mood: String,
    symptoms: String,
}

pub struct PeriodRow {
    id: i64,
    range: String,
    days: i64,
    is_istihadah: bool,
    meta: String,
}

pub struct ForecastView {
    predicted_date: String,
    days_until: i64,
    window: String,
    avg_cycle: String,
    avg_period: String,
    cycles_analyzed: usize,
    model_name: &'static str,
    confidence: &'static str,
}

#[derive(Template)]
#[template(path = "period_panel.html")]
pub struct PeriodPanel {
    today: String,
    month: String,
    prev_month: String,
    next_month: String,
    prev_year: String,
    next_year: String,
    month_options: Vec<OptionItem>,
    year_options: Vec<OptionItem>,
    cells: Vec<Option<CalCell>>,
    selected: String,
    selected_label: String,
    selected_period: Option<SelectedPeriodInfo>,
    ongoing_id_before_selected: Option<i64>,
    active: Option<ActivePeriod>,
    forecast: Option<ForecastView>,
    history: Vec<PeriodRow>,
    error: Option<String>,
}

#[derive(Template)]
#[template(path = "period.html")]
pub struct PeriodPage {
    nav: &'static str,
    period_enabled: bool,
    panel: PeriodPanel,
}

#[derive(Deserialize, Default)]
pub struct ViewQuery {
    month: Option<String>, // "YYYY-MM"
    year: Option<i32>,
    m: Option<u32>,        // 1..=12 (from dropdown)
    day: Option<String>,   // "YYYY-MM-DD"
}

#[derive(Deserialize)]
pub struct AddPeriodForm {
    start_date: String,
    end_date: Option<String>,
    flow: Option<String>,
    mood: Option<String>,
    symptoms: Option<String>,
}

#[derive(Deserialize)]
pub struct NotesForm {
    flow: Option<String>,
    mood: Option<String>,
    symptoms: Option<String>,
    day: Option<String>,
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn format_meta(p: &PeriodRecord) -> String {
    let mut parts = vec![];
    if let Some(f) = &p.flow {
        if !f.is_empty() {
            parts.push(format!("Flow: {f}"));
        }
    }
    if let Some(m) = &p.mood {
        if !m.is_empty() {
            parts.push(format!("Mood: {m}"));
        }
    }
    if let Some(s) = &p.symptoms {
        if !s.is_empty() {
            parts.push(s.clone());
        }
    }
    parts.join(" · ")
}

fn resolve(q: &ViewQuery) -> (NaiveDate, NaiveDate) {
    let today = Local::now().date_naive();
    let selected = q.day.as_deref().and_then(|d| d.parse::<NaiveDate>().ok());
    let month = if let (Some(y), Some(m)) = (q.year, q.m) {
        NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_else(|| today.with_day(1).unwrap())
    } else if let Some(raw) = q.month.as_deref() {
        NaiveDate::parse_from_str(&format!("{raw}-01"), "%Y-%m-%d")
            .unwrap_or_else(|_| today.with_day(1).unwrap())
    } else {
        selected.unwrap_or(today).with_day(1).unwrap()
    };
    let selected = selected.unwrap_or_else(|| {
        if today.with_day(1) == Some(month) {
            today
        } else {
            month
        }
    });
    (month, selected)
}

async fn build_panel(
    state: &AppState,
    month: NaiveDate,
    selected: NaiveDate,
    error: Option<String>,
) -> anyhow::Result<PeriodPanel> {
    let today = Local::now().date_naive();
    let periods = db::all_periods(&state.pool).await?;
    let active = cycle::active_on(&periods, today, today);
    let raw_forecast = cycle::forecast(&periods);

    // Predicted bleeding span (predicted_start .. predicted_start + avg_period_days)
    let pred_range = raw_forecast.as_ref().map(|f| {
        let dur = (f.avg_period_days.round() as i64).clamp(1, 15) - 1;
        (f.window_start, f.predicted_start + Duration::days(dur))
    });

    // Build Monday-first calendar cells for `month`
    let next = month + Months::new(1);
    let last = next.pred_opt().unwrap();
    let blanks = month.weekday().num_days_from_monday() as usize;
    let mut cells: Vec<Option<CalCell>> = (0..blanks).map(|_| None).collect();
    for d in month.iter_days().take_while(|d| *d <= last) {
        let logged = cycle::active_on(&periods, d, today);
        let predicted = logged.is_none()
            && pred_range.is_some_and(|(s, e)| d >= s && d <= e);

        let mut classes = String::from("day");
        if d == selected {
            classes += " selected";
        }
        if d == today {
            classes += " today";
        }
        if let Some(a) = logged {
            classes += if a.is_istihadah { " istihadah-day" } else { " period-day" };
        } else if predicted {
            classes += " predicted-day";
        }

        let dot = if let Some(a) = logged {
            if a.is_istihadah { "dot missed" } else { "dot haid" }
        } else if predicted {
            "dot predicted"
        } else {
            ""
        };

        cells.push(Some(CalCell {
            day: d.day(),
            date: d.to_string(),
            classes,
            dot,
        }));
    }

    let selected_period = cycle::active_on(&periods, selected, today).and_then(|a| {
        let rec = periods.iter().find(|p| p.id == a.id)?;
        Some(SelectedPeriodInfo {
            id: rec.id,
            day_number: a.day_number,
            is_istihadah: a.is_istihadah,
            flow: rec.flow.clone().unwrap_or_default(),
            mood: rec.mood.clone().unwrap_or_default(),
            symptoms: rec.symptoms.clone().unwrap_or_default(),
        })
    });

    // If an ongoing period started on or before `selected`, offer "End period on this day"
    let ongoing_id_before_selected = periods
        .iter()
        .find(|p| p.end_date.is_none() && selected >= p.start_date)
        .map(|p| p.id);

    let forecast = raw_forecast.map(|f| ForecastView {
        predicted_date: f.predicted_start.format("%-d %b %Y").to_string(),
        days_until: (f.predicted_start - today).num_days(),
        window: format!(
            "{} – {}",
            f.window_start.format("%-d %b"),
            f.window_end.format("%-d %b")
        ),
        avg_cycle: format!("{:.1}", f.avg_cycle_days),
        avg_period: format!("{:.1}", f.avg_period_days),
        cycles_analyzed: f.cycles_analyzed,
        model_name: f.model_name,
        confidence: f.confidence,
    });

    let history = periods
        .iter()
        .map(|p| {
            let range = match p.end_date {
                Some(e) => format!("{} – {}", p.start_date.format("%-d %b %Y"), e.format("%-d %b")),
                None => format!("{} – Ongoing", p.start_date.format("%-d %b %Y")),
            };
            PeriodRow {
                id: p.id,
                range,
                days: p.duration_days(today),
                is_istihadah: p.is_istihadah(today),
                meta: format_meta(p),
            }
        })
        .collect();

    let year_num = month.year();
    let month_num = month.month();
    let month_options = MONTH_NAMES
        .iter()
        .enumerate()
        .map(|(i, &name)| OptionItem {
            value: (i + 1).to_string(),
            label: name.to_string(),
            selected: (i as u32 + 1) == month_num,
        })
        .collect();
    let min_y = (today.year() - 3).min(year_num - 1);
    let max_y = (today.year() + 2).max(year_num + 1);
    let year_options = (min_y..=max_y)
        .map(|y| OptionItem {
            value: y.to_string(),
            label: y.to_string(),
            selected: y == year_num,
        })
        .collect();

    Ok(PeriodPanel {
        today: today.to_string(),
        month: month.format("%Y-%m").to_string(),
        prev_month: (month - Months::new(1)).format("%Y-%m").to_string(),
        next_month: next.format("%Y-%m").to_string(),
        prev_year: (month - Months::new(12)).format("%Y-%m").to_string(),
        next_year: (month + Months::new(12)).format("%Y-%m").to_string(),
        month_options,
        year_options,
        cells,
        selected: selected.to_string(),
        selected_label: selected.format("%A, %-d %B %Y").to_string(),
        selected_period,
        ongoing_id_before_selected,
        active,
        forecast,
        history,
        error,
    })
}

/// GET /period
pub async fn page(
    State(state): State<AppState>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    let (month, selected) = resolve(&q);
    let panel = build_panel(&state, month, selected, None).await?;
    Ok(Html(PeriodPage { nav: "period", period_enabled, panel }.render()?))
}

/// GET /period/panel — htmx month/year/day navigation.
pub async fn panel(
    State(state): State<AppState>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    let (month, selected) = resolve(&q);
    Ok(Html(build_panel(&state, month, selected, None).await?.render()?))
}

/// POST /period/start — quick-start a period today.
pub async fn start_today(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let periods = db::all_periods(&state.pool).await?;
    if cycle::active_on(&periods, today, today).is_none() {
        db::add_period(&state.pool, today, None, None, None, None).await?;
    }
    Ok(Html(build_panel(&state, today.with_day(1).unwrap(), today, None).await?.render()?))
}

/// POST /period/start/{date} — start a period on a calendar-selected date.
pub async fn start_on_date(
    State(state): State<AppState>,
    Path(date_str): Path<String>,
) -> Result<Response, AppError> {
    let Ok(date) = date_str.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let today = Local::now().date_naive();
    let periods = db::all_periods(&state.pool).await?;
    if cycle::active_on(&periods, date, today).is_none() {
        // Past dates default to a 5-day period (editable); today starts as ongoing
        let end = if date < today { Some((date + Duration::days(4)).min(today)) } else { None };
        db::add_period(&state.pool, date, end, None, None, None).await?;
    }
    Ok(Html(build_panel(&state, date.with_day(1).unwrap(), date, None).await?.render()?).into_response())
}

/// POST /period/{id}/end — end an active period today.
pub async fn end_today(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    db::end_period(&state.pool, id, today).await?;
    Ok(Html(build_panel(&state, today.with_day(1).unwrap(), today, None).await?.render()?))
}

/// POST /period/{id}/end/{date} — end a period on a specific calendar date.
pub async fn end_on_date(
    State(state): State<AppState>,
    Path((id, date_str)): Path<(i64, String)>,
) -> Result<Response, AppError> {
    let Ok(date) = date_str.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    db::end_period(&state.pool, id, date).await?;
    Ok(Html(build_panel(&state, date.with_day(1).unwrap(), date, None).await?.render()?).into_response())
}

/// POST /period/{id}/notes — save flow, mood & symptoms for a period.
pub async fn save_notes(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Form(f): Form<NotesForm>,
) -> Result<Html<String>, AppError> {
    let flow = clean(f.flow);
    let mood = clean(f.mood);
    let symptoms = clean(f.symptoms);
    db::update_period_notes(
        &state.pool,
        id,
        flow.as_deref(),
        mood.as_deref(),
        symptoms.as_deref(),
    )
    .await?;
    let today = Local::now().date_naive();
    let day = f.day.as_deref().and_then(|d| d.parse().ok()).unwrap_or(today);
    Ok(Html(build_panel(&state, day.with_day(1).unwrap(), day, None).await?.render()?))
}

/// POST /period/add — add a past or custom period range.
pub async fn add_custom(
    State(state): State<AppState>,
    Form(f): Form<AddPeriodForm>,
) -> Result<Response, AppError> {
    let today = Local::now().date_naive();
    let Ok(start) = f.start_date.parse::<NaiveDate>() else {
        let panel = build_panel(&state, today.with_day(1).unwrap(), today, Some("Please enter a valid start date.".into())).await?;
        return Ok(Html(panel.render()?).into_response());
    };
    let end = match clean(f.end_date) {
        Some(raw) => match raw.parse::<NaiveDate>() {
            Ok(d) if d >= start => Some(d),
            _ => {
                let panel = build_panel(
                    &state,
                    start.with_day(1).unwrap(),
                    start,
                    Some("End date must be on or after the start date.".into()),
                )
                .await?;
                return Ok(Html(panel.render()?).into_response());
            }
        },
        None => None,
    };

    let flow = clean(f.flow);
    let mood = clean(f.mood);
    let symptoms = clean(f.symptoms);
    db::add_period(
        &state.pool,
        start,
        end,
        flow.as_deref(),
        mood.as_deref(),
        symptoms.as_deref(),
    )
    .await?;
    Ok(Html(build_panel(&state, start.with_day(1).unwrap(), start, None).await?.render()?).into_response())
}

/// POST /period/{id}/delete
pub async fn delete_entry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let today = Local::now().date_naive();
    db::delete_period(&state.pool, id).await?;
    Ok((StatusCode::OK, Html(build_panel(&state, today.with_day(1).unwrap(), today, None).await?.render()?)).into_response())
}
