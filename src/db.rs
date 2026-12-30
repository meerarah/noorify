//! SQLite database access.

use crate::fasting::FastEntry;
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
