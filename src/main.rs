mod ai;
mod assistant;
mod cycle;
mod db;
mod fasting;
mod ibadah;
mod period;
mod prayer;
mod puasa;
mod rag;
mod routes;
mod settings;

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
        .route("/period", get(period::page))
        .route("/period/panel", get(period::panel))
        .route("/period/start", post(period::start_today))
        .route("/period/start/{date}", post(period::start_on_date))
        .route("/period/{id}/end", post(period::end_today))
        .route("/period/{id}/end/{date}", post(period::end_on_date))
        .route("/period/{id}/notes", post(period::save_notes))
        .route("/period/add", post(period::add_custom))
        .route("/period/{id}/delete", post(period::delete_entry))
        .route("/ai", get(assistant::page))
        .route("/ai/ask", post(assistant::ask))
        .route("/ai/clear", post(assistant::clear))
        .route("/ibadah", get(ibadah::page))
        .route("/ibadah/panel", get(ibadah::panel))
        .route("/ibadah/zikir", post(ibadah::zikir_tap))
        .route("/ibadah/quran", post(ibadah::quran_update))
        .route("/ibadah/sedekah", post(ibadah::sedekah_add))
        .route("/ibadah/sedekah/{id}/delete", post(ibadah::sedekah_delete))
        .route("/settings", get(settings::page))
        .route("/settings/period", post(settings::toggle_period))
        .route("/settings/export", get(settings::export_json))
        .route("/settings/delete-all", post(settings::delete_all))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("✨ Noorify running at http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
