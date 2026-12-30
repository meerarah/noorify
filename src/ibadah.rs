//! Ibadah Extras: tabbed Zikir, Quran (Surah Sunat + daily diary + progress) & Sedekah.

use crate::{db, routes::AppError, session::UserPool};
use askama::Template;
use axum::{
    Extension,
    extract::{Form, Path, Query},
    response::Html,
};
use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};
use serde::Deserialize;
use sqlx::SqlitePool;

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
}

pub struct SedekahWeekBar {
    label: &'static str,
    amount_label: String,
    count: usize,
    height_pct: i64,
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
    zikir_ring_offset: String,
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
    sedekah_month_label: String,
    sedekah_month_rm: String,
    sedekah_month_count: usize,
    sedekah_bars: Vec<SedekahWeekBar>,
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
    pool: &SqlitePool,
    tab: &str,
    phrase_slug: &str,
    diary_day: NaiveDate,
    diary_saved: bool,
) -> anyhow::Result<IbadahPanel> {
    let today = Local::now().date_naive();
    let counts = db::zikir_today(pool, today).await?;
    let zikir_total_today: i64 = counts.values().sum();

    let (sel_slug, sel_label, sel_target) = find_preset(phrase_slug);
    let selected_count = *counts.get(sel_slug).unwrap_or(&0);
    // SVG ring circumference = 2 * pi * 54 ≈ 339.29
    let ring_pct = ((selected_count % sel_target) as f64 / sel_target as f64)
        .max(if selected_count > 0 && selected_count % sel_target == 0 { 1.0 } else { 0.0 });
    let zikir_ring_offset = format!("{:.1}", 339.29 * (1.0 - ring_pct));
    let presets = ZIKIR_PRESETS
        .iter()
        .map(|&(slug, label, _)| ZikirOption {
            slug,
            label,
            active: slug == sel_slug,
        })
        .collect();

    let quran = db::get_quran(pool).await?;
    let quran_pct = ((quran.page as f64 / 604.0) * 100.0).round() as i64;
    let diary = db::get_quran_diary(pool, diary_day).await?;

    let sedekah = db::all_sedekah(pool).await?;
    let month_prefix = today.format("%Y-%m").to_string();
    let mut week_rm = [0.0_f64; 4];
    let mut week_cnt = [0_usize; 4];
    let mut month_sum = 0.0_f64;
    let mut month_cnt = 0_usize;

    for s in &sedekah {
        if s.date.starts_with(&month_prefix) {
            month_sum += s.amount;
            month_cnt += 1;
            if let Ok(d) = s.date.parse::<NaiveDate>() {
                let idx = ((d.day().saturating_sub(1)) / 7).min(3) as usize;
                week_rm[idx] += s.amount;
                week_cnt[idx] += 1;
            }
        }
    }
    let max_week = week_rm.iter().copied().fold(0.0_f64, f64::max);
    let week_labels = ["W1 (1–7)", "W2 (8–14)", "W3 (15–21)", "W4 (22–31)"];
    let sedekah_bars: Vec<SedekahWeekBar> = (0..4)
        .map(|i| {
            let pct = if max_week > 0.0 {
                ((week_rm[i] / max_week) * 100.0).round() as i64
            } else {
                0
            };
            SedekahWeekBar {
                label: week_labels[i],
                amount_label: format!("RM {:.0}", week_rm[i]),
                count: week_cnt[i],
                height_pct: pct,
            }
        })
        .collect();

    let sedekah_sum: f64 = sedekah.iter().map(|s| s.amount).sum();
    let sedekah_list = sedekah
        .into_iter()
        .take(8)
        .map(|s| SedekahRow {
            id: s.id,
            date: s.date,
            amount: format!("RM {:.2}", s.amount),
        })
        .collect();

    let solat_7d = db::solat_last_7_days(pool, today).await?;

    Ok(IbadahPanel {
        tab: tab.to_string(),
        solat_7d,
        zikir_total_today,
        sedekah_total: format!("RM {:.0}", sedekah_sum),
        selected_phrase: sel_slug.to_string(),
        selected_label: sel_label,
        selected_count,
        selected_target: sel_target,
        zikir_ring_offset,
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
        sedekah_month_label: today.format("%B %Y").to_string(),
        sedekah_month_rm: format!("RM {:.2}", month_sum),
        sedekah_month_count: month_cnt,
        sedekah_bars,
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
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<PanelQuery>,
) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&pool).await?;
    let tab = clean_tab(q.tab.as_deref());
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    let day = resolve_day(q.day.as_deref());
    let panel = build_panel(&pool, &tab, phrase, day, false).await?;
    Ok(Html(IbadahPage { nav: "ibadah", period_enabled, panel }.render()?))
}

pub async fn panel(
    Extension(UserPool(pool)): Extension<UserPool>,
    Query(q): Query<PanelQuery>,
) -> Result<Html<String>, AppError> {
    let tab = clean_tab(q.tab.as_deref());
    let phrase = q.phrase.as_deref().unwrap_or("subhanallah");
    let day = resolve_day(q.day.as_deref());
    Ok(Html(build_panel(&pool, &tab, phrase, day, false).await?.render()?))
}

pub async fn zikir_tap(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<ZikirForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let (slug, _, _) = find_preset(&f.phrase);
    if f.delta == 0 {
        db::reset_zikir(&pool, today, slug).await?;
    } else {
        db::add_zikir(&pool, today, slug, f.delta).await?;
    }
    Ok(Html(build_panel(&pool, "zikir", slug, today, false).await?.render()?))
}

pub async fn quran_update(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<QuranForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    let page = f.page.clamp(1, 604);
    // Standard 604-page Madinah Mushaf: ~20 pages per Juz
    let juz = ((page - 1) / 20 + 1).clamp(1, 30);
    db::set_quran(&pool, juz, page, today).await?;
    Ok(Html(build_panel(&pool, "quran", "subhanallah", today, false).await?.render()?))
}

pub async fn quran_diary_save(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<DiaryForm>,
) -> Result<Html<String>, AppError> {
    let day = resolve_day(Some(&f.date));
    let pages = f.pages_read.unwrap_or(0).max(0);
    let surah = f.surah.as_deref().unwrap_or("").trim();
    let notes = f.notes.as_deref().unwrap_or("").trim();
    db::save_quran_diary(&pool, day, pages, surah, notes).await?;
    Ok(Html(build_panel(&pool, "quran", "subhanallah", day, true).await?.render()?))
}

pub async fn sedekah_add(
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<SedekahForm>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    if f.amount > 0.0 {
        db::add_sedekah(&pool, today, f.amount, "Sedekah", "").await?;
    }
    Ok(Html(build_panel(&pool, "sedekah", "subhanallah", today, false).await?.render()?))
}

pub async fn sedekah_delete(
    Extension(UserPool(pool)): Extension<UserPool>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let today = Local::now().date_naive();
    db::delete_sedekah(&pool, id).await?;
    Ok(Html(build_panel(&pool, "sedekah", "subhanallah", today, false).await?.render()?))
}
