# ✨ Noorify

> Your ibadah and your cycle, in one place. Qada' tracked automatically, questions answered with sources.

An AI-powered companion app for tracking solat, puasa, qada' and (optionally) the menstrual cycle. Built **100% in Rust**.

## Tech stack
| Layer | Tech |
|---|---|
| Web server | [Axum](https://github.com/tokio-rs/axum) + Tokio |
| HTML templates | [Askama](https://github.com/askama-rs/askama), checked at compile time |
| Interactivity | [htmx](https://htmx.org): no JavaScript framework, no Node.js |
| Database | SQLite via [sqlx](https://github.com/launchbadge/sqlx) |
| Prayer times | Aladhan API (JAKIM method) |
| AI | BM25 RAG + Gemini API (`gemini-2.5-flash`) with source citations & local fallback |
| ML Forecasting | Weighted Moving Average + OLS Linear Regression (pure Rust) |

## Docs
- [Market & competitor analysis](docs/00-market-analysis.md)
- [Software requirements (SRS)](docs/01-requirements.md)
- [System design & architecture (SDD)](docs/02-system-design.md)

## Getting started
```bash
cargo run
```
Open http://127.0.0.1:3000

```bash
cargo test   # run unit tests
```

## Project structure
```
src/
  main.rs      # server setup, routes, shared state
  routes.rs    # Solat HTTP handlers (auto-pauses during haid)
  puasa.rs     # Puasa & qada' HTTP handlers (linked with cycle)
  period.rs    # Period tracker & ML forecast HTTP handlers
  assistant.rs # AI Fiqh Assistant & plain-language logger handlers
  settings.rs  # Optional module toggles
  prayer.rs    # prayer times + next-prayer logic (unit tested)
  fasting.rs   # puasa & qada' rules (unit tested)
  cycle.rs     # haid/istihadah rules + WMA & OLS ML forecasting (unit tested)
  rag.rs       # Syafi'i/JAKIM knowledge base + BM25 retriever + eval suite
  ai.rs        # Gemini API client + plain-language action parser (unit tested)
  db.rs        # SQLite queries
templates/     # Askama HTML templates
static/        # CSS + small JS (countdown)
```

## Roadmap
- [x] Solat dashboard: prayer times, countdown, daily tracking (htmx)
- [x] Puasa & qada' tracker: calendar, auto qada' from missed/haid Ramadan days
- [x] Period tracker + ML cycle forecasting (WMA + OLS regression), istihadah alert & auto-link to solat/puasa
- [x] AI assistant with citations (BM25 RAG + Gemini API + eval suite) & plain-language logging
- [x] Ibadah extras: digital zikir counter, Quran progress, personal sedekah log & weekly stats
- [x] Privacy & data ownership: JSON export, delete-all data, system design doc
- [ ] Deploy (Docker / Fly.io / Render)
