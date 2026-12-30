mod ai;
mod assistant;
mod cycle;
mod db;
mod fasting;
mod hijri;
mod ibadah;
mod period;
mod prayer;
mod puasa;
mod rag;
mod routes;
mod session;
mod settings;

use axum::{
    Router, middleware,
    routing::{get, post},
};
use chrono::NaiveDate;
use prayer::PrayerTimes;
use sqlx::SqlitePool;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

/// Shared state available to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub data_dir: String,
    pub pools: Arc<Mutex<HashMap<String, SqlitePool>>>,
    pub http: reqwest::Client,
    /// Today's prayer times, cached by (date, location_slug) so we don't call the API on every request.
    pub cache: Arc<Mutex<Option<(NaiveDate, String, PrayerTimes)>>>,
    /// Hijri calendar cache keyed by (year, month).
    pub hijri_cache: Arc<Mutex<HashMap<(i32, u32), HashMap<NaiveDate, hijri::HijriDate>>>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let data_dir = std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into());

    let state = AppState {
        data_dir,
        pools: Arc::new(Mutex::new(HashMap::new())),
        http: reqwest::Client::new(),
        cache: Arc::new(Mutex::new(None)),
        hijri_cache: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/", get(routes::index))
        .route("/solat/{prayer}", post(routes::toggle))
        .route("/puasa", get(puasa::page))
        .route("/puasa/panel", get(puasa::panel))
        .route("/puasa/day/{date}", post(puasa::update_day))
        .route("/puasa/qada-puasa/day/{date}", post(puasa::toggle_qada_puasa_day))
        .route("/puasa/qada-puasa/batch", post(puasa::save_qada_puasa_batch))
        .route("/puasa/qada-puasa/tick/{date}", post(puasa::tick_qada_puasa))
        .route("/puasa/qada-solat/{prayer}", post(puasa::adjust_qada_solat))
        .route("/puasa/qada-solat/replace/{date}/{prayer}", post(puasa::replace_missed_prayer))
        .route("/period", get(period::page))
        .route("/period/panel", get(period::panel))
        .route("/period/toggle/{date}", post(period::toggle_day))
        .route("/period/batch", post(period::save_batch))
        .route("/ai", get(assistant::page))
        .route("/ai/ask", post(assistant::ask))
        .route("/ai/clear", post(assistant::clear))
        .route("/ibadah", get(ibadah::page))
        .route("/ibadah/panel", get(ibadah::panel))
        .route("/ibadah/zikir", post(ibadah::zikir_tap))
        .route("/ibadah/quran", post(ibadah::quran_update))
        .route("/ibadah/quran/diary", post(ibadah::quran_diary_save))
        .route("/ibadah/sedekah", post(ibadah::sedekah_add))
        .route("/ibadah/sedekah/{id}/delete", post(ibadah::sedekah_delete))
        .route("/settings", get(settings::page))
        .route("/settings/location", post(settings::set_location))
        .route("/settings/period", post(settings::toggle_period))
        .route("/settings/export", get(settings::export_json))
        .route("/settings/delete-all", post(settings::delete_all))
        .nest_service("/static", ServeDir::new("static"))
        .layer(middleware::from_fn_with_state(state.clone(), session::middleware))
        .with_state(state);

    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("Noorify running at http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
