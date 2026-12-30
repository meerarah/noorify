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
