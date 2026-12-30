//! AI Fiqh Assistant (RAG + Gemini) & Plain-Language Logging HTTP handlers.

use crate::{
    AppState,
    ai::{self, QuickAction},
    cycle, db,
    fasting::FastEntry,
    rag,
    routes::AppError,
    session::UserPool,
};
use askama::Template;
use axum::{
    Extension,
    extract::{Form, State},
    response::Html,
};
use chrono::Local;
use serde::Deserialize;
use sqlx::SqlitePool;

#[derive(Template)]
#[template(path = "ai_panel.html")]
pub struct AiPanel {
    messages: Vec<db::ChatMessage>,
    mode_label: &'static str,
    disclaimer: &'static str,
}

#[derive(Template)]
#[template(path = "ai.html")]
pub struct AiPage {
    nav: &'static str,
    period_enabled: bool,
    panel: AiPanel,
}

#[derive(Deserialize)]
pub struct AskForm {
    message: String,
}

async fn build_panel(pool: &SqlitePool) -> anyhow::Result<AiPanel> {
    let messages = db::all_chat(pool).await?;
    let mode_label = if ai::gemini_api_key().is_some() {
        "Gemini + RAG"
    } else {
        "Local RAG"
    };
    Ok(AiPanel {
        messages,
        mode_label,
        disclaimer: rag::DISCLAIMER,
    })
}

/// GET /ai
pub async fn page(Extension(UserPool(pool)): Extension<UserPool>) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&pool).await?;
    let panel = build_panel(&pool).await?;
    Ok(Html(AiPage { nav: "ai", period_enabled, panel }.render()?))
}

/// POST /ai/ask — handle either a plain-language log command or a RAG fiqh question.
pub async fn ask(
    State(state): State<AppState>,
    Extension(UserPool(pool)): Extension<UserPool>,
    Form(f): Form<AskForm>,
) -> Result<Html<String>, AppError> {
    let input = f.message.trim();
    if input.is_empty() {
        return Ok(Html(build_panel(&pool).await?.render()?));
    }

    // Fetch recent history BEFORE appending the current user message
    let prev_history: Vec<(String, String)> = db::all_chat(&pool)
        .await?
        .into_iter()
        .map(|m| (m.role, m.message))
        .collect();

    db::add_chat(&pool, "user", input, &[]).await?;

    // Check if the user typed a plain-language log command first (SRS AI-04)
    if let Some(action) = ai::parse_quick_action(input) {
        let today = Local::now().date_naive();
        let reply = match action {
            QuickAction::StartPeriod { symptoms } => {
                db::mark_period_day(&pool, today).await?;
                match symptoms {
                    Some(s) => format!(
                        "Logged period for today ({today}) with note: \"{s}\". Solat is paused automatically."
                    ),
                    None => format!(
                        "Logged period for today ({today}). Solat is paused automatically."
                    ),
                }
            }
            QuickAction::EndPeriod => {
                let periods = db::all_periods(&pool).await?;
                if cycle::active_on(&periods, today, today).is_some() {
                    db::toggle_period_day(&pool, today).await?;
                    format!("Unmarked today ({today}) as a period day.")
                } else {
                    "Today is not marked as a period day.".into()
                }
            }
            QuickAction::LogPrayer { prayer, status } => {
                db::set_status(&pool, today, prayer.slug(), Some(status)).await?;
                format!("Logged {} as '{}' for today.", prayer.label(), status)
            }
            QuickAction::LogFast { kind, status } => {
                db::set_fast(&pool, today, Some(FastEntry { kind, status })).await?;
                format!(
                    "Logged today's fast as {} ({}).",
                    kind.label(),
                    status.label()
                )
            }
        };
        db::add_chat(&pool, "action", &reply, &[]).await?;
    } else {
        // Build personalized Noorify context for Qada' planning & cycle-aware answers
        let today = Local::now().date_naive();
        let qada_days = db::all_qada_puasa_days(&pool).await?;
        let qada_puasa_remaining = qada_days.iter().filter(|(_, rep)| !*rep).count();
        let qada_solat_total = db::total_qada_solat(&pool).await?;
        let periods = db::all_periods(&pool).await?;
        let active_period_day = cycle::active_on(&periods, today, today).map(|a| a.day_number);
        let next_period_label = cycle::forecast(&periods)
            .map(|f| f.predicted_start.format("%-d %b %Y").to_string());

        let ctx = ai::UserContext {
            qada_puasa_remaining,
            qada_solat_total,
            next_period_label,
            active_period_day,
        };

        let ans = ai::answer_question(&state.http, input, &prev_history, &ctx).await;
        let mut text = ans.text;
        if !ans.used_gemini && ai::gemini_api_key().is_none() {
            text.push_str("\n(Tip: add GEMINI_API_KEY in .env to enable live Gemini responses.)");
        }
        db::add_chat(&pool, "assistant", &text, &ans.citations).await?;
    }

    Ok(Html(build_panel(&pool).await?.render()?))
}

/// POST /ai/clear
pub async fn clear(Extension(UserPool(pool)): Extension<UserPool>) -> Result<Html<String>, AppError> {
    db::clear_chat(&pool).await?;
    Ok(Html(build_panel(&pool).await?.render()?))
}
