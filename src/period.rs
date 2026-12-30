//! Period tracker & ML cycle forecasting HTTP handlers.

use crate::{
    AppState,
    cycle::{self, ActivePeriod, PeriodRecord},
    db,
    routes::AppError,
};
use askama::Template;
use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use chrono::{Local, NaiveDate};
use serde::Deserialize;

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
    active: Option<ActivePeriod>,
    active_flow: String,
    active_mood: String,
    active_symptoms: String,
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

async fn build_panel(state: &AppState, error: Option<String>) -> anyhow::Result<PeriodPanel> {
    let today = Local::now().date_naive();
    let periods = db::all_periods(&state.pool).await?;
    let active = cycle::active_on(&periods, today, today);

    let (active_flow, active_mood, active_symptoms) = active
        .and_then(|a| periods.iter().find(|p| p.id == a.id))
        .map(|p| {
            (
                p.flow.clone().unwrap_or_default(),
                p.mood.clone().unwrap_or_default(),
                p.symptoms.clone().unwrap_or_default(),
            )
        })
        .unwrap_or_default();

    let forecast = cycle::forecast(&periods).map(|f| ForecastView {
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

    Ok(PeriodPanel {
        today: today.to_string(),
        active,
        active_flow,
        active_mood,
        active_symptoms,
        forecast,
        history,
        error,
    })
}

/// GET /period
pub async fn page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    let panel = build_panel(&state, None).await?;
    Ok(Html(PeriodPage { nav: "period", period_enabled, panel }.render()?))
}

/// POST /period/start — quick-start a period today.
pub async fn start_today(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let periods = db::all_periods(&state.pool).await?;
    if cycle::active_on(&periods, today, today).is_none() {
        db::add_period(&state.pool, today, None, None, None, None).await?;
    }
    Ok(Html(build_panel(&state, None).await?.render()?))
}

/// POST /period/{id}/end — end an active period today.
pub async fn end_today(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    db::end_period(&state.pool, id, today).await?;
    Ok(Html(build_panel(&state, None).await?.render()?))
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
    Ok(Html(build_panel(&state, None).await?.render()?))
}

/// POST /period/add — add a past or custom period range.
pub async fn add_custom(
    State(state): State<AppState>,
    Form(f): Form<AddPeriodForm>,
) -> Result<Response, AppError> {
    let Ok(start) = f.start_date.parse::<NaiveDate>() else {
        let panel = build_panel(&state, Some("Please enter a valid start date.".into())).await?;
        return Ok(Html(panel.render()?).into_response());
    };
    let end = match clean(f.end_date) {
        Some(raw) => match raw.parse::<NaiveDate>() {
            Ok(d) if d >= start => Some(d),
            _ => {
                let panel =
                    build_panel(&state, Some("End date must be on or after the start date.".into()))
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
    Ok(Html(build_panel(&state, None).await?.render()?).into_response())
}

/// POST /period/{id}/delete
pub async fn delete_entry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    db::delete_period(&state.pool, id).await?;
    Ok((StatusCode::OK, Html(build_panel(&state, None).await?.render()?)).into_response())
}
