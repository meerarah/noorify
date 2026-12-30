//! Settings: Prayer Location, optional Cycle Tracker, and tucked-away Privacy & Data.

use crate::{db, prayer, routes::AppError, session::UserPool};
use askama::Template;
use axum::{
    Extension,
    extract::{Form, Query},
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

pub struct LocationOption {
    slug: &'static str,
    label: &'static str,
    selected: bool,
}

#[derive(Template)]
#[template(path = "settings.html")]
pub struct SettingsPage {
    nav: &'static str,
    period_enabled: bool,
    locations: Vec<LocationOption>,
    cleared: bool,
}

#[derive(Deserialize)]
pub struct SettingsQuery {
    cleared: Option<String>,
}

#[derive(Deserialize)]
pub struct LocationForm {
    location: String,
}

pub async fn page(
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<SettingsQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&pool).await?;
    let current_loc = db::prayer_location(&pool).await?;
    let locations = prayer::LOCATIONS
        .iter()
        .map(|l| LocationOption {
            slug: l.slug,
            label: l.label,
            selected: l.slug == current_loc,
        })
        .collect();
    Ok(Html(
        SettingsPage {
            nav: "settings",
            period_enabled,
            locations,
            cleared: q.cleared.is_some(),
        }
        .render()?,
    ))
}

pub async fn set_location(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<LocationForm>,
) -> Result<Redirect, AppError> {
    let loc = prayer::find_location(&f.location);
    db::set_prayer_location(&pool, loc.slug).await?;
    Ok(Redirect::to("/settings"))
}

pub async fn toggle_period(Extension(UserPool(pool)): Extension<UserPool>) -> Result<Redirect, AppError> {
    let current = db::period_enabled(&pool).await?;
    db::set_period_enabled(&pool, !current).await?;
    Ok(Redirect::to("/settings"))
}

/// GET /settings/export — download all user data as JSON (SRS AUTH-05).
pub async fn export_json(Extension(UserPool(pool)): Extension<UserPool>) -> Result<Response, AppError> {
    let data = db::export_all_json(&pool).await?;
    let body = serde_json::to_string_pretty(&data)?;
    let mut res = body.into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"noorify-backup.json\""),
    );
    Ok(res)
}

/// POST /settings/delete-all — permanently wipe all user logs (SRS AUTH-06).
pub async fn delete_all(Extension(UserPool(pool)): Extension<UserPool>) -> Result<Redirect, AppError> {
    db::delete_all_data(&pool).await?;
    Ok(Redirect::to("/settings?cleared=1"))
}
