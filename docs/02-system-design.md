# Noorify: System Design Document (SDD)

| | |
|---|---|
| **Version** | 1.0 |
| **Date** | 30 Dec 2026 |
| **Stack** | 100% Rust (Axum · Tokio · Askama · sqlx/SQLite · htmx · Gemini API) |

---

## 1. High-Level Architecture

Noorify is a server-rendered hypermedia web application built in **Rust** with zero Node.js runtime dependencies. HTML fragments are swapped dynamically via **htmx**, keeping client-side JavaScript minimal while providing app-like responsiveness.

```mermaid
flowchart LR
  Browser["Mobile / Desktop Browser (htmx)"]
  Axum["Axum HTTP Server (Rust / Tokio)"]
  Askama["Askama Templates (Compile-time HTML)"]
  Domain["Domain & ML Engine (prayer.rs, fasting.rs, cycle.rs, rag.rs)"]
  SQLite[("SQLite (noorify.db via sqlx)")]
  Aladhan["Aladhan API (JAKIM method=17)"]
  Gemini["Google Gemini API (gemini-2.5-flash)"]

  Browser <-->|"HTML / htmx fragments"| Axum
  Axum --> Askama
  Axum --> Domain
  Axum <--> SQLite
  Axum -->|"Cached daily"| Aladhan
  Domain -->|"Grounded RAG prompt"| Gemini
```

### Why this architecture?
- **Type & memory safety:** Rust + compile-time checked Askama templates prevent whole classes of runtime bugs and XSS issues.
- **Fast & low-footprint:** Single native binary with an embedded SQLite database (`noorify.db`), easy to self-host or deploy on free/low-cost tiers.
- **Clean separation of concerns:** Pure domain modules (`prayer.rs`, `fasting.rs`, `cycle.rs`, `rag.rs`, `ai.rs`) have zero I/O so they are fast and easy to unit-test.

---

## 2. Database Schema (ERD)

```mermaid
erDiagram
  PRAYER_LOG {
    text date PK
    text prayer PK
    text status
  }
  FAST_LOG {
    text date PK
    text kind
    text status
  }
  PERIOD_LOG {
    int id PK
    text start_date
    text end_date
    text flow
    text mood
    text symptoms
  }
  ZIKIR_LOG {
    text date PK
    text phrase PK
    int count
  }
  QURAN_PROGRESS {
    int id PK
    int juz
    int page
    text updated_at
  }
  SEDEKAH_LOG {
    int id PK
    text date
    real amount
    text recipient
    text note
  }
  CHAT_LOG {
    int id PK
    text role
    text message
    text citations
  }
  SETTINGS {
    text key PK
    text value
  }
```

---

## 3. HTTP / htmx Routes

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/` | Solat dashboard (auto-pauses when haid is active) |
| `POST` | `/solat/{prayer}` | Cycle prayer status (`done → late → missed → none`) |
| `GET` | `/puasa` | Puasa & Qada' calendar page |
| `GET` | `/puasa/panel` | htmx partial for month/day navigation |
| `POST` | `/puasa/day/{date}` | Log or clear a fast entry |
| `GET` | `/ibadah` | Weekly summary, Zikir counter, Quran progress, Sedekah log |
| `POST` | `/ibadah/zikir` | Increment or reset daily zikir count |
| `POST` | `/ibadah/quran` | Update current Juz & Page |
| `POST` | `/ibadah/sedekah` | Add a personal sedekah record |
| `GET` | `/period` | Period tracker & ML cycle forecast |
| `POST` | `/period/start` | Quick-start period today |
| `POST` | `/period/{id}/end` | End active period today |
| `POST` | `/period/add` | Log a historical period range |
| `GET` | `/ai` | AI Fiqh Assistant & plain-language logger |
| `POST` | `/ai/ask` | Parse quick-log command or run RAG + Gemini |
| `GET` | `/settings` | Optional module toggle & privacy controls |
| `GET` | `/settings/export` | Download all user data as `noorify-export.json` |
| `POST` | `/settings/delete-all` | Permanently erase all user tables |

---

## 4. AI & ML Design

### 4.1 Cycle Forecasting (`src/cycle.rs`)
1. **0–1 periods:** 28-day baseline with ±3 day window.
2. **2–4 cycles:** **Weighted Moving Average (WMA)** giving higher weight to recent cycles, with standard-deviation confidence bounds.
3. **5+ cycles:** **Ordinary Least Squares (OLS) linear regression** blended (60/40) with WMA to track gradual cycle shifts while staying resilient to noise.
4. **Fiqh guardrails:** Automatically detects **istihadah** when bleeding exceeds 15 days (Syafi'i madhhab).

### 4.2 RAG Fiqh Assistant (`src/rag.rs` & `src/ai.rs`)
1. **Knowledge base:** Curated Syafi'i / Pejabat Mufti WP / JAKIM references.
2. **Retrieval:** Pure-Rust **BM25** ranker with English ↔ Bahasa Melayu synonym expansion (`period ↔ haid`, `replace ↔ qada`, `fasting ↔ puasa`).
3. **Generation:** Top-3 retrieved passages are injected into a grounded prompt for `gemini-2.5-flash` (temperature `0.2`) with inline `[1]`/`[2]` citations and a no-fatwa disclaimer. Falls back to local grounded RAG if no API key is configured.
4. **Evaluation:** Automated `rag_eval_recall_at_2` unit test verifies retrieval accuracy across bilingual benchmark questions.

---

## 5. Privacy & Security
- **Local-first storage:** Sensitive cycle and ibadah logs stay in `noorify.db` on the user's machine; no third-party analytics or ad trackers.
- **Data ownership:** One-click JSON export (`GET /settings/export`) and full erasure (`POST /settings/delete-all`).
- **Secrets management:** `GEMINI_API_KEY` is loaded from `.env` (git-ignored) and never committed to source control.
- **Safe templating:** Askama HTML-escapes all dynamic values by default, preventing XSS.
