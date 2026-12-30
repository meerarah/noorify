//! Puasa page handlers.

use crate::{
    AppState, cycle, db,
    fasting::{self, FastEntry, FastStatus, FastType},
    routes::AppError,
};
use askama::Template;
use axum::{
    extract::{Form, Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Datelike, Local, Months, NaiveDate};
use serde::Deserialize;

pub struct Cell {
    day: u32,
    date: String,
    classes: String,
    dot: &'static str,
}

pub struct Choice {
    slug: &'static str,
    label: &'static str,
    class: String,
}

#[derive(Template)]
#[template(path = "puasa_panel.html")]
pub struct PuasaPanel {
    remaining: usize,
    replaced: usize,
    owed: usize,
    missed_solat: i64,
    month: String,
    month_label: String,
    prev_month: String,
    next_month: String,
    cells: Vec<Option<Cell>>,
    selected: String,
    selected_label: String,
    selected_in_period: bool,
    types: Vec<Choice>,
    statuses: Vec<Choice>,
    has_entry: bool,
}

#[derive(Template)]
#[template(path = "puasa.html")]
pub struct PuasaPage {
    nav: &'static str,
    period_enabled: bool,
    panel: PuasaPanel,
}

#[derive(Deserialize)]
pub struct ViewQuery {
    month: Option<String>, // "YYYY-MM"
    day: Option<String>,   // "YYYY-MM-DD"
}

#[derive(Deserialize)]
pub struct DayForm {
    kind: Option<String>,
    status: Option<String>,
    clear: Option<String>,
}

fn dot_class(s: FastStatus) -> &'static str {
    match s {
        FastStatus::Fasted => "dot fasted",
        FastStatus::Missed => "dot missed",
        FastStatus::Haid => "dot haid",
    }
}

fn parse_month(s: Option<&str>, fallback: NaiveDate) -> NaiveDate {
    s.and_then(|m| NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").ok())
        .unwrap_or_else(|| fallback.with_day(1).unwrap())
}

async fn build_panel(state: &AppState, month: NaiveDate, selected: NaiveDate) -> anyhow::Result<PuasaPanel> {
    let today = Local::now().date_naive();
    let next = month + Months::new(1);
    let last = next.pred_opt().unwrap();

    let summary = fasting::qada_puasa(&db::all_fasts(&state.pool).await?);
    let entries = db::fasts_between(&state.pool, month, last).await?;
    let entry = db::fasts_between(&state.pool, selected, selected).await?.remove(&selected);
    let period_enabled = db::period_enabled(&state.pool).await?;
    let periods = if period_enabled { db::all_periods(&state.pool).await? } else { vec![] };
    let selected_in_period = cycle::active_on(&periods, selected, today).is_some();

    // Monday-first calendar with leading blanks
    let blanks = month.weekday().num_days_from_monday() as usize;
    let mut cells: Vec<Option<Cell>> = (0..blanks).map(|_| None).collect();
    for d in month.iter_days().take_while(|d| *d <= last) {
        let e = entries.get(&d);
        let in_period = cycle::active_on(&periods, d, today).is_some();
        let mut classes = String::from("day");
        if d == selected { classes += " selected"; }
        if d == today { classes += " today"; }
        if in_period { classes += " period-day"; }
        if e.is_none() && fasting::is_mon_thu(d) { classes += " sunnah"; }
        cells.push(Some(Cell {
            day: d.day(),
            date: d.to_string(),
            classes,
            dot: e.map_or("", |e| dot_class(e.status)),
        }));
    }

    let types = FastType::ALL
        .into_iter()
        .map(|t| Choice {
            slug: t.slug(),
            label: t.label(),
            class: if entry.map(|e| e.kind) == Some(t) { "chip on".into() } else { "chip".into() },
        })
        .collect();
    let statuses = FastStatus::ALL
        .into_iter()
        .map(|s| Choice {
            slug: s.slug(),
            label: s.label(),
            class: if entry.map(|e| e.status) == Some(s) {
                format!("chip on {}", s.slug())
            } else {
                "chip".into()
            },
        })
        .collect();

    Ok(PuasaPanel {
        remaining: summary.remaining,
        replaced: summary.replaced,
        owed: summary.owed,
        missed_solat: db::count_missed_solat(&state.pool).await?,
        month: month.format("%Y-%m").to_string(),
        month_label: month.format("%B %Y").to_string(),
        prev_month: (month - Months::new(1)).format("%Y-%m").to_string(),
        next_month: next.format("%Y-%m").to_string(),
        cells,
        selected: selected.to_string(),
        selected_label: selected.format("%A, %-d %B").to_string(),
        selected_in_period,
        types,
        statuses,
        has_entry: entry.is_some(),
    })
}

fn resolve(q: &ViewQuery) -> (NaiveDate, NaiveDate) {
    let today = Local::now().date_naive();
    let selected = q.day.as_deref().and_then(|d| d.parse().ok());
    let month = parse_month(q.month.as_deref(), selected.unwrap_or(today));
    // Default selection: today if it's in this month, else the 1st
    let selected = selected.unwrap_or(if today.with_day(1) == Some(month) { today } else { month });
    (month, selected)
}

/// Full page: GET /puasa
pub async fn page(State(state): State<AppState>, Query(q): Query<ViewQuery>) -> Result<Html<String>, AppError> {
    let (month, selected) = resolve(&q);
    let period_enabled = db::period_enabled(&state.pool).await?;
    let panel = build_panel(&state, month, selected).await?;
    Ok(Html(PuasaPage { nav: "puasa", period_enabled, panel }.render()?))
}

/// htmx partial: GET /puasa/panel (month navigation, selecting a day)
pub async fn panel(State(state): State<AppState>, Query(q): Query<ViewQuery>) -> Result<Html<String>, AppError> {
    let (month, selected) = resolve(&q);
    Ok(Html(build_panel(&state, month, selected).await?.render()?))
}

/// htmx: POST /puasa/day/{date}. Set type/status or clear the day.
pub async fn update_day(
    State(state): State<AppState>,
    Path(date): Path<String>,
    Form(f): Form<DayForm>,
) -> Result<Response, AppError> {
    let Ok(date) = date.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let current = db::fasts_between(&state.pool, date, date).await?.remove(&date);

    let new = if f.clear.is_some() {
        None
    } else {
        let kind = f.kind.as_deref().and_then(|k| k.parse().ok()).or(current.map(|e| e.kind));
        let status = f
            .status
            .as_deref()
            .and_then(|s| s.parse().ok())
            .or(current.map(|e| e.status))
            .unwrap_or(FastStatus::Fasted);
        // A status without a type means nothing to save yet
        kind.map(|kind| FastEntry { kind, status }).or(current)
    };
    db::set_fast(&state.pool, date, new).await?;

    let panel = build_panel(&state, date.with_day(1).unwrap(), date).await?;
    Ok(Html(panel.render()?).into_response())
}
