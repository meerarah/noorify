//! Settings page handler (toggle optional Period Tracker, etc.).

use crate::{AppState, db, routes::AppError};
use askama::Template;
use axum::{
    extract::State,
    response::{Html, Redirect},
};

#[derive(Template)]
#[template(path = "settings.html")]
pub struct SettingsPage {
    nav: &'static str,
    period_enabled: bool,
}

pub async fn page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    Ok(Html(SettingsPage { nav: "settings", period_enabled }.render()?))
}

pub async fn toggle_period(State(state): State<AppState>) -> Result<Redirect, AppError> {
    let current = db::period_enabled(&state.pool).await?;
    db::set_period_enabled(&state.pool, !current).await?;
    Ok(Redirect::to("/settings"))
}
