//! Ibadah Extras: Digital Zikir counter, Quran progress, personal Sedekah log,
//! and a weekly ibadah summary dashboard (SRS EXT-01 to EXT-04).

use crate::{AppState, db, routes::AppError};
use askama::Template;
use axum::{
    extract::{Form, Path, Query, State},
    response::Html,
};
use chrono::Local;
use serde::Deserialize;

const ZIKIR_PRESETS: &[(&str, &str, i64)] = &[
    ("subhanallah", "Subhanallah", 33),
    ("alhamdulillah", "Alhamdulillah", 33),
    ("allahuakbar", "Allahu Akbar", 33),
    ("astaghfirullah", "Astaghfirullah", 100),
];

pub struct ZikirOption {
    slug: &'static str,
    label: &'static str,
    count: i64,
    active: bool,
}

pub struct SedekahRow {
    id: i64,
    date: String,
    amount: String,
    recipient: String,
    note: String,
}

#[derive(Template)]
#[template(path = "ibadah_panel.html")]
pub struct IbadahPanel {
    solat_7d: i64,
    solat_pct: i64,
    zikir_total_today: i64,
    sedekah_total: String,
    selected_phrase: String,
    selected_label: &'static str,
    selected_count: i64,
    selected_target: i64,
    presets: Vec<ZikirOption>,
    quran_juz: i64,
    quran_page: i64,
    quran_pct: i64,
    sedekah_list: Vec<SedekahRow>,
}

#[derive(Template)]
#[template(path = "ibadah.html")]
pub struct IbadahPage {
    nav: &'static str,
    period_enabled: bool,
    panel: IbadahPanel,
}

#[derive(Deserialize)]
pub struct PhraseQuery {
    phrase: Option<String>,
}

#[derive(Deserialize)]
pub struct ZikirForm {
    phrase: String,
    delta: i64,
}

#[derive(Deserialize)]
pub struct QuranForm {
    juz: i64,
    page: i64,
}

#[derive(Deserialize)]
pub struct SedekahForm {
    amount: f64,
    recipient: String,
    note: Option<String>,
}

fn find_preset(slug: &str) -> (&'static str, &'static str, i64) {
    ZIKIR_PRESETS
        .iter()
        .copied()
        .find(|(s, _, _)| *s == slug)
        .unwrap_or(ZIKIR_PRESETS[0])
}

async fn build_panel(state: &AppState, phrase_slug: &str) -> anyhow::Result<IbadahPanel> {
    let today = Local::now().date_naive();
    let counts = db::zikir_today(&state.pool, today).await?;
    let zikir_total_today: i64 = counts.values().sum();

    let (sel_slug, sel_label, sel_target) = find_preset(phrase_slug);
    let selected_count = *counts.get(sel_slug).unwrap_or(&0);
    let presets = ZIKIR_PRESETS
        .iter()
        .map(|&(slug, label, _)| ZikirOption {
            slug,
            label,
            count: *counts.get(slug).unwrap_or(&0),
            active: slug == sel_slug,
        })
        .collect();

    let quran = db::get_quran(&state.pool).await?;
    let quran_pct = ((quran.page as f64 / 604.0) * 100.0).round() as i64;

    let sedekah = db::all_sedekah(&state.pool).await?;
    let sedekah_sum: f64 = sedekah.iter().map(|s| s.amount).sum();
    let sedekah_list = sedekah
        .into_iter()
        .take(10)
        .map(|s| SedekahRow {
            id: s.id,
            date: s.date,
            amount: format!("RM {:.2}", s.amount),
            recipient: s.recipient,
            note: s.note,
        })
        .collect();

    let solat_7d = db::solat_last_7_days(&state.pool, today).await?;
    let solat_pct = ((solat_7d as f64 / 35.0) * 100.0).round() as i64;

    Ok(IbadahPanel {
        solat_7d,
        solat_pct,
        zikir_total_today,
        sedekah_total: format!("RM {:.2}", sedekah_sum),
        selected_phrase: sel_slug.to_string(),
        selected_label: sel_label,
        selected_count,
        selected_target: sel_target,
        presets,
        quran_juz: quran.juz,
        quran_page: quran.page,
        quran_pct,
        sedekah_list,
    })
}

/// GET /ibadah
pub async fn page(
    State(state): State<AppState>,
    Query(q): Query<PhraseQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    let panel = build_panel(&state, phrase).await?;
    Ok(Html(IbadahPage { nav: "ibadah", period_enabled, panel }.render()?))
}

/// GET /ibadah/panel?phrase=...
pub async fn panel(
    State(state): State<AppState>,
    Query(q): Query<PhraseQuery>,
) -> Result<Html<String>, AppError> {
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    Ok(Html(build_panel(&state, phrase).await?.render()?))
}

/// POST /ibadah/zikir
pub async fn zikir_tap(
    State(state): State<AppState>,
    Form(f): Form<ZikirForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let (slug, _, _) = find_preset(&f.phrase);
    if f.delta == 0 {
        db::reset_zikir(&state.pool, today, slug).await?;
    } else {
        db::add_zikir(&state.pool, today, slug, f.delta).await?;
    }
    Ok(Html(build_panel(&state, slug).await?.render()?))
}

/// POST /ibadah/quran
pub async fn quran_update(
    State(state): State<AppState>,
    Form(f): Form<QuranForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    db::set_quran(&state.pool, f.juz, f.page, today).await?;
    Ok(Html(build_panel(&state, "subhanallah").await?.render()?))
}

/// POST /ibadah/sedekah
pub async fn sedekah_add(
    State(state): State<AppState>,
    Form(f): Form<SedekahForm>,
) -> Result<Html<String>, AppError> {
    let recipient = f.recipient.trim();
    if f.amount > 0.0 && !recipient.is_empty() {
        let today = Local::now().date_naive();
        let note = f.note.as_deref().unwrap_or("").trim();
        db::add_sedekah(&state.pool, today, f.amount, recipient, note).await?;
    }
    Ok(Html(build_panel(&state, "subhanallah").await?.render()?))
}

/// POST /ibadah/sedekah/{id}/delete
pub async fn sedekah_delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    db::delete_sedekah(&state.pool, id).await?;
    Ok(Html(build_panel(&state, "subhanallah").await?.render()?))
}
