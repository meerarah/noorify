//! Puasa & Qada' page handlers with 3 focused sub-tabs:
//! Puasa (calendar) · Qada' Puasa · Qada' Solat.

use crate::{
    AppState, cycle, db,
    fasting::{FastEntry, FastStatus},
    hijri::{self, HijriDate},
    prayer::Prayer,
    routes::AppError,
    session::UserPool,
};
use askama::Template;
use axum::{
    Extension,
    extract::{Form, Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Datelike, Local, Months, NaiveDate};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::collections::HashMap;

pub struct Cell {
    day: u32,
    date: String,
    classes: String,
    dot: &'static str,
}

pub struct QadaPrayerRow {
    slug: &'static str,
    label: &'static str,
    count: i64,
}

pub struct MissedPrayerItem {
    date: String,
    slug: String,
    label: &'static str,
}

pub struct MonthFastRow {
    date: String,
    date_label: String,
    hijri_label: String,
    names: String,
    category: &'static str,
    logged: bool,
}

pub struct RamadanCell {
    date: String,
    greg_label: String, // e.g. "15/3"
    hijri_day: u8,
    selected: bool,
    replaced: bool,
}

pub struct QadaChecklistItem {
    index: usize,
    date: String,
    date_label: String,
    hijri_label: String,
    replaced: bool,
}

#[derive(Template)]
#[template(path = "puasa_panel.html")]
pub struct PuasaPanel {
    tab: String,
    remaining: usize,
    replaced: usize,
    owed: usize,
    qada_puasa_pct: i64,
    total_qada_solat: i64,
    month: String,
    month_label: String,
    prev_month: String,
    next_month: String,
    cells: Vec<Option<Cell>>,
    month_fasts: Vec<MonthFastRow>,
    ramadan_year: i32,
    prev_ramadan: i32,
    next_ramadan: i32,
    ramadan_span: String,
    ramadan_cells: Vec<Option<RamadanCell>>,
    qada_checklist: Vec<QadaChecklistItem>,
    qada_prayers: Vec<QadaPrayerRow>,
    missed_list: Vec<MissedPrayerItem>,
}

#[derive(Template)]
#[template(path = "puasa.html")]
pub struct PuasaPage {
    nav: &'static str,
    period_enabled: bool,
    panel: PuasaPanel,
}

#[derive(Deserialize, Default)]
pub struct ViewQuery {
    tab: Option<String>,   // "puasa" | "qada_puasa" | "qada_solat"
    month: Option<String>, // "YYYY-MM"
    day: Option<String>,   // "YYYY-MM-DD"
    ramadan: Option<i32>,  // Hijri year e.g. 1447
}

#[derive(Deserialize)]
pub struct DayForm {
    kind: Option<String>,
    status: Option<String>,
    clear: Option<String>,
}

#[derive(Deserialize)]
pub struct DeltaForm {
    delta: i64,
}

#[derive(Deserialize)]
pub struct BatchQadaForm {
    ramadan: i32,
    dates: String, // comma-separated YYYY-MM-DD
}

fn clean_tab(t: Option<&str>) -> String {
    match t {
        Some("qada_puasa") => "qada_puasa".into(),
        Some("qada_solat") => "qada_solat".into(),
        _ => "puasa".into(),
    }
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

async fn hijri_month(state: &AppState, year: i32, month: u32) -> HashMap<NaiveDate, HijriDate> {
    if let Some(cached) = state.hijri_cache.lock().unwrap().get(&(year, month)).cloned() {
        return cached;
    }
    if let Ok(fetched) = hijri::fetch_month(&state.http, year, month).await {
        if !fetched.is_empty() {
            state
                .hijri_cache
                .lock()
                .unwrap()
                .insert((year, month), fetched.clone());
            return fetched;
        }
    }
    // Offline fallback: compute via tabular Islamic calendar
    HashMap::new()
}

fn hijri_on(map: &HashMap<NaiveDate, HijriDate>, d: NaiveDate) -> HijriDate {
    map.get(&d).copied().unwrap_or_else(|| hijri::gregorian_to_hijri(d))
}

async fn build_panel(
    state: &AppState,
    pool: &SqlitePool,
    tab: &str,
    month: NaiveDate,
    selected: NaiveDate,
    ramadan_year: i32,
) -> anyhow::Result<PuasaPanel> {
    let today = Local::now().date_naive();
    let next = month + Months::new(1);
    let last = next.pred_opt().unwrap();

    let h_map = hijri_month(state, month.year(), month.month()).await;

    // Qada' Puasa checklist (Ramadan-specific missed days)
    let qada_days = db::all_qada_puasa_days(pool).await?;
    let qada_map: HashMap<NaiveDate, bool> = qada_days.iter().copied().collect();
    let owed = qada_days.len();
    let replaced = qada_days.iter().filter(|(_, r)| *r).count();
    let remaining = owed.saturating_sub(replaced);
    let qada_puasa_pct = if owed == 0 {
        0
    } else {
        ((replaced as f64 / owed as f64) * 100.0).round() as i64
    };

    // Build Ramadan-only calendar for `ramadan_year`
    let ram_days = hijri::ramadan_dates(ramadan_year);
    let ramadan_span = match (ram_days.first(), ram_days.last()) {
        (Some((s, _)), Some((e, _))) => format!("{} – {}", s.format("%-d %b"), e.format("%-d %b %Y")),
        _ => String::new(),
    };
    let ram_blanks = ram_days
        .first()
        .map_or(0, |(d, _)| d.weekday().num_days_from_monday() as usize);
    let mut ramadan_cells: Vec<Option<RamadanCell>> = (0..ram_blanks).map(|_| None).collect();
    for &(d, h) in &ram_days {
        let entry = qada_map.get(&d).copied();
        ramadan_cells.push(Some(RamadanCell {
            date: d.to_string(),
            greg_label: d.format("%-d/%-m").to_string(),
            hijri_day: h.day,
            selected: entry.is_some(),
            replaced: entry == Some(true),
        }));
    }

    let qada_checklist: Vec<QadaChecklistItem> = qada_days
        .iter()
        .enumerate()
        .map(|(i, &(d, rep))| {
            let h = hijri::gregorian_to_hijri(d);
            QadaChecklistItem {
                index: i + 1,
                date: d.to_string(),
                date_label: d.format("%-d %b %Y").to_string(),
                hijri_label: format!("{} {}", h.day, h.month_name()),
                replaced: rep,
            }
        })
        .collect();

    let entries = db::fasts_between(pool, month, last).await?;
    let period_enabled = db::period_enabled(pool).await?;
    let periods = if period_enabled {
        db::all_periods(pool).await?
    } else {
        vec![]
    };

    let blanks = month.weekday().num_days_from_monday() as usize;
    let mut cells: Vec<Option<Cell>> = (0..blanks).map(|_| None).collect();
    let mut month_fasts = Vec::new();

    for d in month.iter_days().take_while(|d| *d <= last) {
        let e = entries.get(&d);
        let h = hijri_on(&h_map, d);
        let day_fasts = hijri::fasts_on(d, h);
        let in_period = cycle::active_on(&periods, d, today).is_some();
        let has_sunat = day_fasts.iter().any(|f| f.category == "sunat");

        let mut classes = String::from("day");
        if d == selected {
            classes += " selected";
        }
        if d == today {
            classes += " today";
        }
        if in_period {
            classes += " period-day";
        }
        if e.is_none() && has_sunat {
            classes += " sunnah";
        }
        cells.push(Some(Cell {
            day: d.day(),
            date: d.to_string(),
            classes,
            dot: e.map_or("", |e| dot_class(e.status)),
        }));

        if !day_fasts.is_empty() {
            let names = day_fasts
                .iter()
                .map(|f| f.name)
                .collect::<Vec<_>>()
                .join(" · ");
            let category = day_fasts[0].category;
            month_fasts.push(MonthFastRow {
                date: d.to_string(),
                date_label: d.format("%-d %b (%a)").to_string(),
                hijri_label: format!("{} {}", h.day, h.month_name()),
                names,
                category,
                logged: e.is_some_and(|en| en.status == FastStatus::Fasted),
            });
        }
    }

    let qada_counts = db::qada_solat_counts(pool).await?;
    let qada_prayers = Prayer::ALL
        .into_iter()
        .map(|p| QadaPrayerRow {
            slug: p.slug(),
            label: p.label(),
            count: *qada_counts.get(p.slug()).unwrap_or(&0),
        })
        .collect();

    let missed_list = db::missed_prayers(pool)
        .await?
        .into_iter()
        .filter_map(|(date, slug)| {
            let p = slug.parse::<Prayer>().ok()?;
            Some(MissedPrayerItem {
                date,
                slug,
                label: p.label(),
            })
        })
        .collect();

    Ok(PuasaPanel {
        tab: tab.to_string(),
        remaining,
        replaced,
        owed,
        qada_puasa_pct,
        total_qada_solat: db::total_qada_solat(pool).await?,
        month: month.format("%Y-%m").to_string(),
        month_label: month.format("%B %Y").to_string(),
        prev_month: (month - Months::new(1)).format("%Y-%m").to_string(),
        next_month: next.format("%Y-%m").to_string(),
        cells,
        month_fasts,
        ramadan_year,
        prev_ramadan: ramadan_year - 1,
        next_ramadan: ramadan_year + 1,
        ramadan_span,
        ramadan_cells,
        qada_checklist,
        qada_prayers,
        missed_list,
    })
}

fn resolve(q: &ViewQuery) -> (String, NaiveDate, NaiveDate, i32) {
    let today = Local::now().date_naive();
    let tab = clean_tab(q.tab.as_deref());
    let selected = q.day.as_deref().and_then(|d| d.parse().ok());
    let month = parse_month(q.month.as_deref(), selected.unwrap_or(today));
    let selected = selected.unwrap_or(if today.with_day(1) == Some(month) {
        today
    } else {
        month
    });
    let ramadan_year = q.ramadan.unwrap_or_else(|| hijri::latest_ramadan_year(today));
    (tab, month, selected, ramadan_year)
}

/// Full page: GET /puasa
pub async fn page(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    let (tab, month, selected, ramadan_year) = resolve(&q);
    let period_enabled = db::period_enabled(&pool).await?;
    let panel = build_panel(&state, &pool, &tab, month, selected, ramadan_year).await?;
    Ok(Html(PuasaPage { nav: "puasa", period_enabled, panel }.render()?))
}

/// htmx partial: GET /puasa/panel
pub async fn panel(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<ViewQuery>,
) -> Result<Html<String>, AppError> {
    let (tab, month, selected, ramadan_year) = resolve(&q);
    Ok(Html(build_panel(&state, &pool, &tab, month, selected, ramadan_year).await?.render()?))
}

/// htmx: POST /puasa/day/{date}
pub async fn update_day(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(date): Path<String>,
    Form(f): Form<DayForm>,
) -> Result<Response, AppError> {
    let Ok(date) = date.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let current = db::fasts_between(&pool, date, date).await?.remove(&date);

    let new = if f.clear.is_some() {
        None
    } else {
        let kind = f
            .kind
            .as_deref()
            .and_then(|k| k.parse().ok())
            .or(current.map(|e| e.kind));
        let status = f
            .status
            .as_deref()
            .and_then(|s| s.parse().ok())
            .or(current.map(|e| e.status))
            .unwrap_or(FastStatus::Fasted);
        kind.map(|kind| FastEntry { kind, status }).or(current)
    };
    db::set_fast(&pool, date, new).await?;

    let today = Local::now().date_naive();
    let ramadan_year = hijri::latest_ramadan_year(today);
    let panel = build_panel(&state, &pool, "puasa", date.with_day(1).unwrap(), date, ramadan_year).await?;
    Ok(Html(panel.render()?).into_response())
}

/// htmx: POST /puasa/qada-puasa/day/{date} — tap a Ramadan day to add/remove it from Qada' checklist.
pub async fn toggle_qada_puasa_day(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(date_str): Path<String>,
    Query(q): Query<ViewQuery>,
) -> Result<Response, AppError> {
    let Ok(date) = date_str.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    db::toggle_qada_puasa_day(&pool, date).await?;
    let today = Local::now().date_naive();
    let ramadan_year = q.ramadan.unwrap_or_else(|| hijri::gregorian_to_hijri(date).year);
    Ok(Html(
        build_panel(&state, &pool, "qada_puasa", today.with_day(1).unwrap(), today, ramadan_year)
            .await?
            .render()?,
    )
    .into_response())
}

/// htmx: POST /puasa/qada-puasa/batch — save all selected Ramadan missed dates at once.
pub async fn save_qada_puasa_batch(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<BatchQadaForm>,
) -> Result<Html<String>, AppError> {
    let ram_dates: Vec<NaiveDate> = hijri::ramadan_dates(f.ramadan)
        .into_iter()
        .map(|(d, _)| d)
        .collect();
    let selected: Vec<NaiveDate> = f
        .dates
        .split(',')
        .filter_map(|s| s.trim().parse::<NaiveDate>().ok())
        .collect();
    db::sync_qada_puasa_ramadan(&pool, &ram_dates, &selected).await?;
    let today = Local::now().date_naive();
    Ok(Html(
        build_panel(&state, &pool, "qada_puasa", today.with_day(1).unwrap(), today, f.ramadan)
            .await?
            .render()?,
    ))
}

/// htmx: POST /puasa/qada-puasa/tick/{date} — tick/untick a checklist item as replaced (ganti).
pub async fn tick_qada_puasa(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(date_str): Path<String>,
    Query(q): Query<ViewQuery>,
) -> Result<Response, AppError> {
    let Ok(date) = date_str.parse::<NaiveDate>() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    db::toggle_qada_puasa_replaced(&pool, date).await?;
    let today = Local::now().date_naive();
    let ramadan_year = q.ramadan.unwrap_or_else(|| hijri::latest_ramadan_year(today));
    Ok(Html(
        build_panel(&state, &pool, "qada_puasa", today.with_day(1).unwrap(), today, ramadan_year)
            .await?
            .render()?,
    )
    .into_response())
}

/// htmx: POST /puasa/qada-solat/{prayer} — adjust past qada' solat counter (+1 / -1).
pub async fn adjust_qada_solat(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(slug): Path<String>,
    Form(f): Form<DeltaForm>,
) -> Result<Response, AppError> {
    let Ok(p) = slug.parse::<Prayer>() else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let delta = f.delta.clamp(-1, 1);
    db::adjust_qada_solat(&pool, p.slug(), delta).await?;
    let today = Local::now().date_naive();
    let ramadan_year = hijri::latest_ramadan_year(today);
    Ok(Html(
        build_panel(&state, &pool, "qada_solat", today.with_day(1).unwrap(), today, ramadan_year)
            .await?
            .render()?,
    )
    .into_response())
}

/// htmx: POST /puasa/qada-solat/replace/{date}/{prayer} — mark a missed prayer as replaced.
pub async fn replace_missed_prayer(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Path((date_str, slug)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let (Ok(date), Ok(p)) = (date_str.parse::<NaiveDate>(), slug.parse::<Prayer>()) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    db::set_status(&pool, date, p.slug(), Some("done")).await?;
    let today = Local::now().date_naive();
    let ramadan_year = hijri::latest_ramadan_year(today);
    Ok(Html(
        build_panel(&state, &pool, "qada_solat", today.with_day(1).unwrap(), today, ramadan_year)
            .await?
            .render()?,
    )
    .into_response())
}
