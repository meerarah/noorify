//! SQLite database access.

use crate::{cycle::PeriodRecord, fasting::FastEntry};
use anyhow::Result;
use chrono::NaiveDate;
use sqlx::SqlitePool;
use std::collections::HashMap;

pub async fn migrate(pool: &SqlitePool) -> Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS prayer_log (
            date   TEXT NOT NULL,
            prayer TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('done', 'late', 'missed')),
            PRIMARY KEY (date, prayer)
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS fast_log (
            date   TEXT PRIMARY KEY,
            kind   TEXT NOT NULL CHECK (kind IN ('ramadan', 'sunnah', 'qada', 'nazar')),
            status TEXT NOT NULL CHECK (status IN ('fasted', 'missed', 'haid'))
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS period_log (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            start_date TEXT NOT NULL,
            end_date   TEXT,
            flow       TEXT,
            mood       TEXT,
            symptoms   TEXT
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS chat_log (
            id        INTEGER PRIMARY KEY AUTOINCREMENT,
            role      TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'action')),
            message   TEXT NOT NULL,
            citations TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS zikir_log (
            date   TEXT NOT NULL,
            phrase TEXT NOT NULL,
            count  INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (date, phrase)
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS quran_progress (
            id         INTEGER PRIMARY KEY CHECK (id = 1),
            juz        INTEGER NOT NULL DEFAULT 1,
            page       INTEGER NOT NULL DEFAULT 1,
            updated_at TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS sedekah_log (
            id        INTEGER PRIMARY KEY AUTOINCREMENT,
            date      TEXT NOT NULL,
            amount    REAL NOT NULL,
            recipient TEXT NOT NULL,
            note      TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(pool)
    .await?;
    Ok(())
}

// ---------- Ibadah Extras (Zikir, Quran, Sedekah, Weekly Stats) ----------

pub async fn zikir_today(pool: &SqlitePool, date: NaiveDate) -> Result<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT phrase, count FROM zikir_log WHERE date = ?")
            .bind(date.to_string())
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

pub async fn add_zikir(pool: &SqlitePool, date: NaiveDate, phrase: &str, delta: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO zikir_log (date, phrase, count) VALUES (?, ?, ?)
         ON CONFLICT(date, phrase) DO UPDATE SET count = MAX(0, zikir_log.count + excluded.count)",
    )
    .bind(date.to_string())
    .bind(phrase)
    .bind(delta.max(0))
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn reset_zikir(pool: &SqlitePool, date: NaiveDate, phrase: &str) -> Result<()> {
    sqlx::query("DELETE FROM zikir_log WHERE date = ? AND phrase = ?")
        .bind(date.to_string())
        .bind(phrase)
        .execute(pool)
        .await?;
    Ok(())
}

pub struct QuranProgress {
    pub juz: i64,
    pub page: i64,
}

pub async fn get_quran(pool: &SqlitePool) -> Result<QuranProgress> {
    let row: Option<(i64, i64)> =
        sqlx::query_as("SELECT juz, page FROM quran_progress WHERE id = 1")
            .fetch_optional(pool)
            .await?;
    Ok(row.map_or(QuranProgress { juz: 1, page: 1 }, |(juz, page)| QuranProgress { juz, page }))
}

pub async fn set_quran(pool: &SqlitePool, juz: i64, page: i64, updated_at: NaiveDate) -> Result<()> {
    let juz = juz.clamp(1, 30);
    let page = page.clamp(1, 604);
    sqlx::query(
        "INSERT INTO quran_progress (id, juz, page, updated_at) VALUES (1, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET juz = excluded.juz, page = excluded.page, updated_at = excluded.updated_at",
    )
    .bind(juz)
    .bind(page)
    .bind(updated_at.to_string())
    .execute(pool)
    .await?;
    Ok(())
}

pub struct SedekahEntry {
    pub id: i64,
    pub date: String,
    pub amount: f64,
    pub recipient: String,
    pub note: String,
}

pub async fn all_sedekah(pool: &SqlitePool) -> Result<Vec<SedekahEntry>> {
    let rows: Vec<(i64, String, f64, String, String)> = sqlx::query_as(
        "SELECT id, date, amount, recipient, note FROM sedekah_log ORDER BY date DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, date, amount, recipient, note)| SedekahEntry {
            id,
            date,
            amount,
            recipient,
            note,
        })
        .collect())
}

pub async fn add_sedekah(
    pool: &SqlitePool,
    date: NaiveDate,
    amount: f64,
    recipient: &str,
    note: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO sedekah_log (date, amount, recipient, note) VALUES (?, ?, ?, ?)")
        .bind(date.to_string())
        .bind(amount)
        .bind(recipient)
        .bind(note)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_sedekah(pool: &SqlitePool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM sedekah_log WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Count prayers marked "done" or "late" in the last 7 days (inclusive of `today`).
pub async fn solat_last_7_days(pool: &SqlitePool, today: NaiveDate) -> Result<i64> {
    let from = today - chrono::Duration::days(6);
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM prayer_log WHERE date BETWEEN ? AND ? AND status IN ('done', 'late')",
    )
    .bind(from.to_string())
    .bind(today.to_string())
    .fetch_one(pool)
    .await?;
    Ok(n)
}

// ---------- Privacy: Data Export & Wipe (SRS AUTH-05, AUTH-06) ----------

pub async fn export_all_json(pool: &SqlitePool) -> Result<serde_json::Value> {
    let prayers: Vec<(String, String, String)> =
        sqlx::query_as("SELECT date, prayer, status FROM prayer_log ORDER BY date DESC")
            .fetch_all(pool)
            .await?;
    let fasts: Vec<(String, String, String)> =
        sqlx::query_as("SELECT date, kind, status FROM fast_log ORDER BY date DESC")
            .fetch_all(pool)
            .await?;
    let periods = all_periods(pool).await?;
    let zikir: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT date, phrase, count FROM zikir_log ORDER BY date DESC")
            .fetch_all(pool)
            .await?;
    let quran = get_quran(pool).await?;
    let sedekah = all_sedekah(pool).await?;

    Ok(serde_json::json!({
        "app": "Noorify",
        "exported_at": chrono::Local::now().to_rfc3339(),
        "prayer_log": prayers.into_iter().map(|(d, p, s)| serde_json::json!({"date": d, "prayer": p, "status": s})).collect::<Vec<_>>(),
        "fast_log": fasts.into_iter().map(|(d, k, s)| serde_json::json!({"date": d, "kind": k, "status": s})).collect::<Vec<_>>(),
        "period_log": periods.into_iter().map(|p| serde_json::json!({
            "start_date": p.start_date.to_string(),
            "end_date": p.end_date.map(|e| e.to_string()),
            "flow": p.flow,
            "mood": p.mood,
            "symptoms": p.symptoms,
        })).collect::<Vec<_>>(),
        "zikir_log": zikir.into_iter().map(|(d, ph, c)| serde_json::json!({"date": d, "phrase": ph, "count": c})).collect::<Vec<_>>(),
        "quran_progress": { "juz": quran.juz, "page": quran.page },
        "sedekah_log": sedekah.into_iter().map(|s| serde_json::json!({
            "date": s.date, "amount_rm": s.amount, "recipient": s.recipient, "note": s.note
        })).collect::<Vec<_>>(),
    }))
}

pub async fn delete_all_data(pool: &SqlitePool) -> Result<()> {
    for table in ["prayer_log", "fast_log", "period_log", "chat_log", "zikir_log", "quran_progress", "sedekah_log"] {
        sqlx::query(&format!("DELETE FROM {table}")).execute(pool).await?;
    }
    Ok(())
}

// ---------- AI Chat ----------

pub struct ChatMessage {
    pub role: String,
    pub message: String,
    pub citations: Vec<String>,
}

pub async fn all_chat(pool: &SqlitePool) -> Result<Vec<ChatMessage>> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT role, message, citations FROM chat_log ORDER BY id ASC")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(role, message, cit)| ChatMessage {
            role,
            message,
            citations: cit
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
        })
        .collect())
}

pub async fn add_chat(
    pool: &SqlitePool,
    role: &str,
    message: &str,
    citations: &[String],
) -> Result<()> {
    sqlx::query("INSERT INTO chat_log (role, message, citations) VALUES (?, ?, ?)")
        .bind(role)
        .bind(message)
        .bind(citations.join("\n"))
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn clear_chat(pool: &SqlitePool) -> Result<()> {
    sqlx::query("DELETE FROM chat_log").execute(pool).await?;
    Ok(())
}

// ---------- Settings ----------

pub async fn period_enabled(pool: &SqlitePool) -> Result<bool> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'period_enabled'")
            .fetch_optional(pool)
            .await?;
    // Default ON so users can try it right away; can be turned off in Settings
    Ok(row.map_or(true, |(v,)| v == "1"))
}

pub async fn set_period_enabled(pool: &SqlitePool, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ('period_enabled', ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(if enabled { "1" } else { "0" })
    .execute(pool)
    .await?;
    Ok(())
}

// ---------- Period ----------

pub async fn all_periods(pool: &SqlitePool) -> Result<Vec<PeriodRecord>> {
    let rows: Vec<(i64, String, Option<String>, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT id, start_date, end_date, flow, mood, symptoms
             FROM period_log ORDER BY start_date DESC",
        )
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, start, end, flow, mood, symptoms)| {
            Some(PeriodRecord {
                id,
                start_date: start.parse().ok()?,
                end_date: end.and_then(|e| e.parse().ok()),
                flow,
                mood,
                symptoms,
            })
        })
        .collect())
}

pub async fn add_period(
    pool: &SqlitePool,
    start: NaiveDate,
    end: Option<NaiveDate>,
    flow: Option<&str>,
    mood: Option<&str>,
    symptoms: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO period_log (start_date, end_date, flow, mood, symptoms)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(start.to_string())
    .bind(end.map(|d| d.to_string()))
    .bind(flow)
    .bind(mood)
    .bind(symptoms)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn end_period(pool: &SqlitePool, id: i64, end: NaiveDate) -> Result<()> {
    sqlx::query("UPDATE period_log SET end_date = ? WHERE id = ?")
        .bind(end.to_string())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_period_notes(
    pool: &SqlitePool,
    id: i64,
    flow: Option<&str>,
    mood: Option<&str>,
    symptoms: Option<&str>,
) -> Result<()> {
    sqlx::query("UPDATE period_log SET flow = ?, mood = ?, symptoms = ? WHERE id = ?")
        .bind(flow)
        .bind(mood)
        .bind(symptoms)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_period(pool: &SqlitePool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM period_log WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Puasa ----------

fn to_entry(kind: &str, status: &str) -> Option<FastEntry> {
    Some(FastEntry { kind: kind.parse().ok()?, status: status.parse().ok()? })
}

/// All fast entries (used for the qada' summary).
pub async fn all_fasts(pool: &SqlitePool) -> Result<Vec<FastEntry>> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT kind, status FROM fast_log")
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().filter_map(|(k, s)| to_entry(k, s)).collect())
}

/// Entries between two dates (inclusive), keyed by date.
pub async fn fasts_between(
    pool: &SqlitePool,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<HashMap<NaiveDate, FastEntry>> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT date, kind, status FROM fast_log WHERE date BETWEEN ? AND ?")
            .bind(from.to_string())
            .bind(to.to_string())
            .fetch_all(pool)
            .await?;
    Ok(rows
        .iter()
        .filter_map(|(d, k, s)| Some((d.parse().ok()?, to_entry(k, s)?)))
        .collect())
}

pub async fn set_fast(pool: &SqlitePool, date: NaiveDate, entry: Option<FastEntry>) -> Result<()> {
    match entry {
        Some(e) => {
            sqlx::query(
                "INSERT INTO fast_log (date, kind, status) VALUES (?, ?, ?)
                 ON CONFLICT(date) DO UPDATE SET kind = excluded.kind, status = excluded.status",
            )
            .bind(date.to_string())
            .bind(e.kind.slug())
            .bind(e.status.slug())
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM fast_log WHERE date = ?")
                .bind(date.to_string())
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// Prayers marked "missed" (these count towards solat qada').
pub async fn count_missed_solat(pool: &SqlitePool) -> Result<i64> {
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM prayer_log WHERE status = 'missed'")
        .fetch_one(pool)
        .await?;
    Ok(n)
}

/// Prayer slug -> status for one day.
pub async fn day_log(pool: &SqlitePool, date: NaiveDate) -> Result<HashMap<String, String>> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT prayer, status FROM prayer_log WHERE date = ?")
            .bind(date.to_string())
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

/// Set a prayer's status, or clear it with `None`.
pub async fn set_status(
    pool: &SqlitePool,
    date: NaiveDate,
    prayer: &str,
    status: Option<&str>,
) -> Result<()> {
    match status {
        Some(s) => {
            sqlx::query(
                "INSERT INTO prayer_log (date, prayer, status) VALUES (?, ?, ?)
                 ON CONFLICT(date, prayer) DO UPDATE SET status = excluded.status",
            )
            .bind(date.to_string())
            .bind(prayer)
            .bind(s)
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM prayer_log WHERE date = ? AND prayer = ?")
                .bind(date.to_string())
                .bind(prayer)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}
