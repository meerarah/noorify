//! Period tracker & ML cycle forecasting — simple tap-to-log calendar.

use crate::{
    cycle::{self, ActivePeriod},
    db,
    routes::AppError,
    session::UserPool,
};
use askama::Template;
use axum::{
    Extension,
    extract::{Form, Path, Query},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Datelike, Duration, Local, Months, NaiveDate};
use serde::Deserialize;
use sqlx::SqlitePool;

const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

pub struct CalCell {
    day: u32,
    date: String,
    classes: String,
    dot: &'static str,
    logged: bool,
}

pub struct OptionItem {
    value: String,
    label: String,
    selected: bool,
}

pub struct PeriodRow {
    range: String,
    days: i64,
    is_istihadah: bool,
}

pub struct CycleBar {
    label: String,
    days: i64,
    height_pct: i64,
    is_predicted: bool,
}

pub struct ForecastView {
    predicted_date: String,
    days_until: i64,
    window: String,
    avg_cycle: String,
    avg_period: String,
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
    active: Option<ActivePeriod>,
    forecast: Option<ForecastView>,
    cycle_bars: Vec<CycleBar>,
    history: Vec<PeriodRow>,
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
    m: Option<u32>, // 1..=12
}

#[derive(Deserialize)]
pub struct BatchPeriodForm {
    month: String, // "YYYY-MM"
    dates: String, // comma-separated YYYY-MM-DD
}

fn resolve_month(q: &ViewQuery) -> NaiveDate {
    let today = Local::now().date_naive();
    if let (Some(y), Some(m)) = (q.year, q.m) {
        NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_else(|| today.with_day(1).unwrap())
    } else if let Some(raw) = q.month.as_deref() {
        NaiveDate::parse_from_str(&format!("{raw}-01"), "%Y-%m-%d")
            .unwrap_or_else(|_| today.with_day(1).unwrap())
    } else {
        today.with_day(1).unwrap()
    }
}

async fn build_panel(pool: &SqlitePool, month: NaiveDate) -> anyhow::Result<PeriodPanel> {
    let today = Local::now().date_naive();
    let periods = db::all_periods(pool).await?;
    let active = cycle::active_on(&periods, today, today);
    let raw_forecast = cycle::forecast(&periods);

    let pred_range = raw_forecast.as_ref().map(|f| {
        let dur = (f.avg_period_days.round() as i64).clamp(1, 15) - 1;
        (f.window_start, f.predicted_start + Duration::days(dur))
    });

    let next = month + Months::new(1);
    let last = next.pred_opt().unwrap();
    let blanks = month.weekday().num_days_from_monday() as usize;
    let mut cells: Vec<Option<CalCell>> = (0..blanks).map(|_| None).collect();
    for d in month.iter_days().take_while(|d| *d <= last) {
        let logged = cycle::active_on(&periods, d, today);
        let predicted = logged.is_none() && pred_range.is_some_and(|(s, e)| d >= s && d <= e);

        let mut classes = String::from("day");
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
            logged: logged.is_some(),
        }));
    }

    // Build cycle length trend bars (chronological, up to last 5 cycles + ML prediction)
    let mut chrono_periods = periods.clone();
    chrono_periods.sort_by_key(|p| p.start_date);
    let mut cycle_bars: Vec<CycleBar> = chrono_periods
        .windows(2)
        .filter_map(|w| {
            let len = (w[1].start_date - w[0].start_date).num_days();
            if (15..=60).contains(&len) {
                Some(CycleBar {
                    label: w[0].start_date.format("%b").to_string(),
                    days: len,
                    height_pct: ((len as f64 / 40.0) * 100.0).round().clamp(15.0, 100.0) as i64,
                    is_predicted: false,
                })
            } else {
                None
            }
        })
        .collect();
    if cycle_bars.len() > 5 {
        cycle_bars = cycle_bars.split_off(cycle_bars.len() - 5);
    }
    if let Some(f) = &raw_forecast {
        if !cycle_bars.is_empty() {
            let d = f.avg_cycle_days.round() as i64;
            cycle_bars.push(CycleBar {
                label: "Next".into(),
                days: d,
                height_pct: ((d as f64 / 40.0) * 100.0).round().clamp(15.0, 100.0) as i64,
                is_predicted: true,
            });
        }
    }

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
        model_name: f.model_name,
        confidence: f.confidence,
    });

    let history = periods
        .iter()
        .map(|p| {
            let end = p.end_date.unwrap_or(p.start_date);
            let range = if end == p.start_date {
                p.start_date.format("%-d %b %Y").to_string()
            } else {
                format!("{} – {}", p.start_date.format("%-d %b %Y"), end.format("%-d %b"))
            };
            PeriodRow {
                range,
                days: p.duration_days(today),
                is_istihadah: p.is_istihadah(today),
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
        active,
        forecast,
        cycle_bars,
        history,
    })
}

/// GET /period
pub async fn page(
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&pool).await?;
    let panel = build_panel(&pool, resolve_month(&q)).await?;
    Ok(Html(PeriodPage { nav: "period", period_enabled, panel }.render()?))
}

/// GET /period/panel — htmx month/year navigation.
pub async fn panel(
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    Ok(Html(build_panel(&pool, resolve_month(&q)).await?.render()?))
}

/// POST /period/toggle/{date} — tap any calendar date to mark/unmark it instantly.
pub async fn toggle_day(
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(date_str): Path<String>,
    Query(q): Query<ViewQuery>,
) -> Result<Response, AppError> {
    let Ok(date) = date_str.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    db::toggle_period_day(&pool, date).await?;
    let month = if q.month.is_some() || q.year.is_some() {
        resolve_month(&q)
    } else {
        date.with_day(1).unwrap()
    };
    Ok(Html(build_panel(&pool, month).await?.render()?).into_response())
}

/// POST /period/batch — save all selected period dates for a month at once.
pub async fn save_batch(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<BatchPeriodForm>,
) -> Result<Html<String>, AppError> {
    let month = resolve_month(&ViewQuery { month: Some(f.month), ..Default::default() });
    let last = (month + Months::new(1)).pred_opt().unwrap();
    let selected: Vec<NaiveDate> = f
        .dates
        .split(',')
        .filter_map(|s| s.trim().parse::<NaiveDate>().ok())
        .collect();
    db::sync_period_month(&pool, month, last, &selected).await?;
    Ok(Html(build_panel(&pool, month).await?.render()?))
}
