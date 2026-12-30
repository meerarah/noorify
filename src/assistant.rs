//! AI Fiqh Assistant (RAG + Gemini) & Plain-Language Logging HTTP handlers.

use crate::{
    AppState,
    ai::{self, QuickAction},
    cycle, db,
    fasting::FastEntry,
    rag,
    routes::AppError,
};
use askama::Template;
use axum::{
    extract::{Form, State},
    response::Html,
};
use chrono::Local;
use serde::Deserialize;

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

async fn build_panel(state: &AppState) -> anyhow::Result<AiPanel> {
    let messages = db::all_chat(&state.pool).await?;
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
pub async fn page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let period_enabled = db::period_enabled(&state.pool).await?;
    let panel = build_panel(&state).await?;
    Ok(Html(AiPage { nav: "ai", period_enabled, panel }.render()?))
}

/// POST /ai/ask — handle either a plain-language log command or a RAG fiqh question.
pub async fn ask(
    State(state): State<AppState>,
    Form(f): Form<AskForm>,
) -> Result<Html<String>, AppError> {
    let input = f.message.trim();
    if input.is_empty() {
        return Ok(Html(build_panel(&state).await?.render()?));
    }

    db::add_chat(&state.pool, "user", input, &[]).await?;

    // Check if the user typed a plain-language log command first (SRS AI-04)
    if let Some(action) = ai::parse_quick_action(input) {
        let today = Local::now().date_naive();
        let reply = match action {
            QuickAction::StartPeriod { symptoms } => {
                let periods = db::all_periods(&state.pool).await?;
                if cycle::active_on(&periods, today, today).is_some() {
                    "🩸 You already have an active period logged today.".into()
                } else {
                    db::add_period(&state.pool, today, None, None, None, symptoms.as_deref())
                        .await?;
                    match symptoms {
                        Some(s) => format!(
                            "🩸 Logged period starting today ({today}) with symptoms: \"{s}\". Solat is now paused automatically."
                        ),
                        None => format!(
                            "🩸 Logged period starting today ({today}). Solat is now paused automatically."
                        ),
                    }
                }
            }
            QuickAction::EndPeriod => {
                let periods = db::all_periods(&state.pool).await?;
                if let Some(active) = cycle::active_on(&periods, today, today) {
                    db::end_period(&state.pool, active.id, today).await?;
                    format!("✅ Ended your active period today ({today}).")
                } else {
                    "No active period found to end today.".into()
                }
            }
            QuickAction::LogPrayer { prayer, status } => {
                db::set_status(&state.pool, today, prayer.slug(), Some(status)).await?;
                format!("🕌 Logged {} as '{}' for today.", prayer.label(), status)
            }
            QuickAction::LogFast { kind, status } => {
                db::set_fast(&state.pool, today, Some(FastEntry { kind, status })).await?;
                format!(
                    "🌙 Logged today's fast as {} ({}).",
                    kind.label(),
                    status.label()
                )
            }
        };
        db::add_chat(&state.pool, "action", &reply, &[]).await?;
    } else {
        // Otherwise answer with RAG + citations (Gemini if key is set, else local grounded RAG)
        let ans = ai::answer_question(&state.http, input).await;
        let mut text = ans.text;
        if !ans.used_gemini && ai::gemini_api_key().is_none() {
            text.push_str("\n(Tip: add GEMINI_API_KEY in .env to enable live Gemini synthesis.)");
        }
        db::add_chat(&state.pool, "assistant", &text, &ans.citations).await?;
    }

    Ok(Html(build_panel(&state).await?.render()?))
}

/// POST /ai/clear
pub async fn clear(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    db::clear_chat(&state.pool).await?;
    Ok(Html(build_panel(&state).await?.render()?))
}
