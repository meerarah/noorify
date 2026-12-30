//! Settings, Privacy Data Export (SRS AUTH-05) & Delete All Data (SRS AUTH-06).

use crate::{AppState, db, routes::AppError};
use askama::Template;
use axum::{
    extract::{Query, State},
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

#[derive(Template)]
#[template(path = "settings.html")]
pub struct SettingsPage {
    nav: &'static str,
    period_enabled: bool,
    cleared: bool,
}

#[derive(Deserialize)]
pub struct SettingsQuery {
    cleared: Option<String>,
}

pub async fn page(
    State(state): State<AppState>,
    Query(q): Query<SettingsQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    Ok(Html(
        SettingsPage {
            nav: "settings",
            period_enabled,
            cleared: q.cleared.is_some(),
        }
        .render()?,
    ))
}

pub async fn toggle_period(State(state): State<AppState>) -> Result<Redirect, AppError> {
    let current = db::period_enabled(&state.pool).await?;
    db::set_period_enabled(&state.pool, !current).await?;
    Ok(Redirect::to("/settings"))
}

/// GET /settings/export — download all user data as JSON (SRS AUTH-05).
pub async fn export_json(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = db::export_all_json(&state.pool).await?;
    let body = serde_json::to_string_pretty(&data)?;
    let mut res = body.into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"noorify-export.json\""),
    );
    Ok(res)
}

/// POST /settings/delete-all — permanently wipe all user logs (SRS AUTH-06).
pub async fn delete_all(State(state): State<AppState>) -> Result<Redirect, AppError> {
    db::delete_all_data(&state.pool).await?;
    Ok(Redirect::to("/settings?cleared=1"))
}
