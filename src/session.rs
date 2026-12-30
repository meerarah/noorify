//! Anonymous cookie-based multi-user session isolation.
//!
//! Each visitor automatically receives a 1-year `HttpOnly` cookie (`noorify_uid`)
//! backed by their own isolated SQLite database (`data/<uid>.db`), so Noorify
//! can be shared publicly without login/signup while keeping every user's data private.

use crate::{AppState, db};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    path::PathBuf,
    str::FromStr,
    sync::atomic::{AtomicU64, Ordering},
};

const COOKIE_NAME: &str = "noorify_uid";
static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Request extension holding the current visitor's isolated SQLite pool.
#[derive(Clone)]
pub struct UserPool(pub SqlitePool);

fn is_valid_uid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn parse_uid(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some(val) = part.strip_prefix("noorify_uid=") {
            let val = val.trim();
            if is_valid_uid(val) {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn new_uid() -> String {
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u64(c);
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(c.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    format!("{:016x}{:016x}", h1.finish(), h2.finish())
}

async fn pool_for(state: &AppState, uid: &str) -> anyhow::Result<SqlitePool> {
    if let Some(pool) = state.pools.lock().unwrap().get(uid).cloned() {
        return Ok(pool);
    }

    let data_dir = PathBuf::from(&state.data_dir);
    std::fs::create_dir_all(&data_dir)?;
    let db_path = data_dir.join(format!("{uid}.db"));

    // One-time migration for local dev: if `noorify.db` exists and `data/` is empty, copy it
    let is_first_db = std::fs::read_dir(&data_dir)?
        .filter_map(Result::ok)
        .next()
        .is_none();
    if is_first_db && std::path::Path::new("noorify.db").exists() {
        let _ = std::fs::copy("noorify.db", &db_path);
    }

    let url = format!("sqlite:{}", db_path.to_string_lossy());
    let opts = SqliteConnectOptions::from_str(&url)?.create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await?;
    db::migrate(&pool).await?;

    let mut map = state.pools.lock().unwrap();
    if map.len() > 64 {
        map.clear();
    }
    map.insert(uid.to_string(), pool.clone());
    Ok(pool)
}

/// Axum middleware that resolves (or creates) the visitor's cookie and attaches `UserPool`.
pub async fn middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    // Skip DB lookup for static assets
    if req.uri().path().starts_with("/static/") {
        return next.run(req).await;
    }

    let (uid, is_new) = match parse_uid(req.headers()) {
        Some(existing) => (existing, false),
        None => (new_uid(), true),
    };

    let pool = match pool_for(&state, &uid).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("session db error: {e:#}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response();
        }
    };

    req.extensions_mut().insert(UserPool(pool));
    let mut res = next.run(req).await;

    if is_new {
        // 1-year persistent cookie; SameSite=Lax works cleanly with Add-to-Home-Screen PWA
        let cookie = format!("{COOKIE_NAME}={uid}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax");
        if let Ok(val) = HeaderValue::from_str(&cookie) {
            res.headers_mut().append(header::SET_COOKIE, val);
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_uid_is_valid_32_hex() {
        let a = new_uid();
        let b = new_uid();
        assert!(is_valid_uid(&a));
        assert!(is_valid_uid(&b));
        assert_ne!(a, b);
    }

    #[test]
    fn rejects_path_traversal_uids() {
        assert!(!is_valid_uid("../etc/passwd"));
        assert!(!is_valid_uid("short"));
        assert!(!is_valid_uid("ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ"));
    }
}
