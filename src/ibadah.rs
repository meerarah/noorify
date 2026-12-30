//! Ibadah Extras: tabbed Zikir, Quran (Surah Sunat + daily diary + progress) & Sedekah.

use crate::{AppState, db, routes::AppError};
use askama::Template;
use axum::{
    extract::{Form, Path, Query, State},
    response::Html,
};
use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};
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
    active: bool,
}

pub struct SedekahRow {
    id: i64,
    date: String,
    amount: String,
    recipient: String,
}

pub struct SunatSurah {
    name: &'static str,
    when: &'static str,
}

#[derive(Template)]
#[template(path = "ibadah_panel.html")]
pub struct IbadahPanel {
    tab: String,
    solat_7d: i64,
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
    diary_date: String,
    diary_label: String,
    diary_prev: String,
    diary_next: String,
    diary_is_today: bool,
    diary_pages: i64,
    diary_surah: String,
    diary_notes: String,
    diary_saved: bool,
    sunat_surahs: Vec<SunatSurah>,
    sedekah_list: Vec<SedekahRow>,
}

#[derive(Template)]
#[template(path = "ibadah.html")]
pub struct IbadahPage {
    nav: &'static str,
    period_enabled: bool,
    panel: IbadahPanel,
}

#[derive(Deserialize, Default)]
pub struct PanelQuery {
    tab: Option<String>,
    phrase: Option<String>,
    day: Option<String>, // "YYYY-MM-DD" for Quran diary
}

#[derive(Deserialize)]
pub struct ZikirForm {
    phrase: String,
    delta: i64,
}

#[derive(Deserialize)]
pub struct QuranForm {
    page: i64,
}

#[derive(Deserialize)]
pub struct DiaryForm {
    date: String,
    pages_read: Option<i64>,
    surah: Option<String>,
    notes: Option<String>,
}

#[derive(Deserialize)]
pub struct SedekahForm {
    amount: f64,
    recipient: String,
}

fn clean_tab(t: Option<&str>) -> String {
    match t {
        Some("quran") => "quran".into(),
        Some("sedekah") => "sedekah".into(),
        _ => "zikir".into(),
    }
}

fn find_preset(slug: &str) -> (&'static str, &'static str, i64) {
    ZIKIR_PRESETS
        .iter()
        .copied()
        .find(|(s, _, _)| *s == slug)
        .unwrap_or(ZIKIR_PRESETS[0])
}

/// Recommended Surah Sunat based on the day of the week (authentic Sunnah + common Malaysian practice).
fn surah_sunat_for(date: NaiveDate) -> Vec<SunatSurah> {
    let mut list = Vec::new();
    match date.weekday() {
        Weekday::Fri => {
            list.push(SunatSurah { name: "Surah Al-Kahfi", when: "Friday sunnah (day & night)" });
            list.push(SunatSurah { name: "Surah As-Sajdah & Al-Insan", when: "Subuh Jumaat" });
        }
        Weekday::Thu => {
            list.push(SunatSurah { name: "Surah Al-Kahfi", when: "Starts after Maghrib (Malam Jumaat)" });
            list.push(SunatSurah { name: "Surah Yasin", when: "Malam Jumaat" });
        }
        _ => {}
    }
    list.push(SunatSurah { name: "Surah Al-Mulk", when: "Every night before sleep" });
    list.push(SunatSurah { name: "Ayat Kursi & 3 Qul", when: "Morning, evening & before sleep" });
    list.push(SunatSurah { name: "Surah Al-Waqi'ah", when: "Evening recitation" });
    list
}

async fn build_panel(
    state: &AppState,
    tab: &str,
    phrase_slug: &str,
    diary_day: NaiveDate,
    diary_saved: bool,
) -> anyhow::Result<IbadahPanel> {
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
            active: slug == sel_slug,
        })
        .collect();

    let quran = db::get_quran(&state.pool).await?;
    let quran_pct = ((quran.page as f64 / 604.0) * 100.0).round() as i64;
    let diary = db::get_quran_diary(&state.pool, diary_day).await?;

    let sedekah = db::all_sedekah(&state.pool).await?;
    let sedekah_sum: f64 = sedekah.iter().map(|s| s.amount).sum();
    let sedekah_list = sedekah
        .into_iter()
        .take(8)
        .map(|s| SedekahRow {
            id: s.id,
            date: s.date,
            amount: format!("RM {:.0}", s.amount),
            recipient: s.recipient,
        })
        .collect();

    let solat_7d = db::solat_last_7_days(&state.pool, today).await?;

    Ok(IbadahPanel {
        tab: tab.to_string(),
        solat_7d,
        zikir_total_today,
        sedekah_total: format!("RM {:.0}", sedekah_sum),
        selected_phrase: sel_slug.to_string(),
        selected_label: sel_label,
        selected_count,
        selected_target: sel_target,
        presets,
        quran_juz: quran.juz,
        quran_page: quran.page,
        quran_pct,
        diary_date: diary_day.to_string(),
        diary_label: diary_day.format("%A, %-d %b %Y").to_string(),
        diary_prev: (diary_day - Duration::days(1)).to_string(),
        diary_next: (diary_day + Duration::days(1)).min(today).to_string(),
        diary_is_today: diary_day >= today,
        diary_pages: diary.pages_read,
        diary_surah: diary.surah,
        diary_notes: diary.notes,
        diary_saved,
        sunat_surahs: surah_sunat_for(diary_day),
        sedekah_list,
    })
}

fn resolve_day(raw: Option<&str>) -> NaiveDate {
    let today = Local::now().date_naive();
    raw.and_then(|s| s.parse::<NaiveDate>().ok())
        .map(|d| d.min(today))
        .unwrap_or(today)
}

pub async fn page(
    State(state): State<AppState>,
    Query(q): Query<PanelQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    let tab = clean_tab(q.tab.as_deref());
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    let day = resolve_day(q.day.as_deref());
    let panel = build_panel(&state, &tab, phrase, day, false).await?;
    Ok(Html(IbadahPage { nav: "ibadah", period_enabled, panel }.render()?))
}

pub async fn panel(
    State(state): State<AppState>,
    Query(q): Query<PanelQuery>,
) -> Result<Html<String>, AppError> {
    let tab = clean_tab(q.tab.as_deref());
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    let day = resolve_day(q.day.as_deref());
    Ok(Html(build_panel(&state, &tab, phrase, day, false).await?.render()?))
}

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
    Ok(Html(build_panel(&state, "zikir", slug, today, false).await?.render()?))
}

pub async fn quran_update(
    State(state): State<AppState>,
    Form(f): Form<QuranForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let page = f.page.clamp(1, 604);
    // Standard 604-page Madinah Mushaf: ~20 pages per Juz
    let juz = ((page - 1) / 20 + 1).clamp(1, 30);
    db::set_quran(&state.pool, juz, page, today).await?;
    Ok(Html(build_panel(&state, "quran", "subhanallah", today, false).await?.render()?))
}

pub async fn quran_diary_save(
    State(state): State<AppState>,
    Form(f): Form<DiaryForm>,
) -> Result<Html<String>, AppError> {
    let day = resolve_day(Some(&f.date));
    let pages = f.pages_read.unwrap_or(0).max(0);
    let surah = f.surah.as_deref().unwrap_or("").trim();
    let notes = f.notes.as_deref().unwrap_or("").trim();
    db::save_quran_diary(&state.pool, day, pages, surah, notes).await?;
    Ok(Html(build_panel(&state, "quran", "subhanallah", day, true).await?.render()?))
}

pub async fn sedekah_add(
    State(state): State<AppState>,
    Form(f): Form<SedekahForm>,
) -> Result<Html<String>, AppError> {
    let recipient = f.recipient.trim();
    let today = Local::now().date_naive();
    if f.amount > 0.0 && !recipient.is_empty() {
        db::add_sedekah(&state.pool, today, f.amount, recipient, "").await?;
    }
    Ok(Html(build_panel(&state, "sedekah", "subhanallah", today, false).await?.render()?))
}

pub async fn sedekah_delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    db::delete_sedekah(&state.pool, id).await?;
    Ok(Html(build_panel(&state, "sedekah", "subhanallah", today, false).await?.render()?))
}
