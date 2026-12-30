mod db;
mod fasting;
mod prayer;
mod puasa;
mod routes;

use axum::{
    Router,
    routing::{get, post},
};
use chrono::NaiveDate;
use prayer::PrayerTimes;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{
    str::FromStr,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

/// Shared state available to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub http: reqwest::Client,
    /// Today's prayer times, cached so we don't call the API on every request.
    pub cache: Arc<Mutex<Option<(NaiveDate, PrayerTimes)>>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let opts = SqliteConnectOptions::from_str("sqlite:noorify.db")?.create_if_missing(true);
    let pool = SqlitePoolOptions::new().connect_with(opts).await?;
    db::migrate(&pool).await?;

    let state = AppState {
        pool,
        http: reqwest::Client::new(),
        cache: Arc::new(Mutex::new(None)),
    };

    let app = Router::new()
        .route("/", get(routes::index))
        .route("/solat/{prayer}", post(routes::toggle))
        .route("/puasa", get(puasa::page))
        .route("/puasa/panel", get(puasa::panel))
        .route("/puasa/day/{date}", post(puasa::update_day))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("✨ Noorify running at http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
