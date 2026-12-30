//! Gemini API client (with conversation memory, personalized Qada' planner context,
//! local RAG fallback) and plain-language logger.

use crate::{
    fasting::{FastStatus, FastType},
    prayer::Prayer,
    rag::{self, Hit},
};
use serde_json::json;

/// Read `GEMINI_API_KEY` from the environment or a local `.env` file.
pub fn gemini_api_key() -> Option<String> {
    if let Ok(v) = std::env::var("GEMINI_API_KEY") {
        if !v.trim().is_empty() {
            return Some(v.trim().to_string());
        }
    }
    let content = std::fs::read_to_string(".env").ok()?;
    for line in content.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("GEMINI_API_KEY=") {
            let v = rest.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Non-identifying summary of the user's current Noorify state (for personalized planning).
pub struct UserContext {
    pub qada_puasa_remaining: usize,
    pub qada_solat_total: i64,
    pub next_period_label: Option<String>,
    pub active_period_day: Option<i64>,
}

impl UserContext {
    pub fn summary(&self) -> String {
        let mut parts = vec![
            format!("Qada' puasa remaining: {} days", self.qada_puasa_remaining),
            format!("Qada' solat remaining: {}", self.qada_solat_total),
        ];
        if let Some(day) = self.active_period_day {
            parts.push(format!("Currently on period Day {day}"));
        } else if let Some(next) = &self.next_period_label {
            parts.push(format!("Next predicted period: {next}"));
        }
        parts.join(" | ")
    }
}

pub struct Answer {
    pub text: String,
    pub citations: Vec<String>,
    pub used_gemini: bool,
}

/// Answer a user's fiqh question using BM25 RAG + Gemini (with conversation history & user context).
pub async fn answer_question(
    http: &reqwest::Client,
    question: &str,
    history: &[(String, String)], // recent (role, message) turns
    ctx: &UserContext,
) -> Answer {
    // Combine recent user turn with current question so follow-ups retrieve relevant docs too
    let retrieval_query = match history.iter().rev().find(|(r, _)| r == "user") {
        Some((_, prev)) if question.split_whitespace().count() <= 6 => format!("{prev} {question}"),
        _ => question.to_string(),
    };

    let hits = rag::retrieve(&retrieval_query, 3);
    let citations: Vec<String> = hits
        .iter()
        .enumerate()
        .map(|(i, h)| format!("[{}] {} — {}", i + 1, h.doc.title, h.doc.source))
        .collect();

    if let Some(key) = gemini_api_key() {
        match call_gemini(http, &key, question, &hits, history, ctx).await {
            Ok(reply) => return Answer { text: reply, citations, used_gemini: true },
            Err(e) => eprintln!("[Noorify AI] Gemini API call failed, falling back to Local RAG: {e:#}"),
        }
    }

    // Local grounded RAG fallback (when GEMINI_API_KEY is not configured or offline)
    let lower = question.to_lowercase();
    if lower.contains("plan") || lower.contains("rancang") || lower.contains("schedule") {
        let mut plan = if ctx.qada_puasa_remaining == 0 {
            "You have 0 qada' puasa days remaining right now. If you'd like to plan qada', mark your missed Ramadan days in Puasa -> Qada' Puasa first!".into()
        } else {
            let weeks = (ctx.qada_puasa_remaining + 1) / 2;
            let mut s = format!(
                "You have {} qada' puasa day(s) remaining. Fasting Mondays & Thursdays (2 days/week), you can complete them in about {} week(s) [1].",
                ctx.qada_puasa_remaining, weeks
            );
            if let Some(next) = &ctx.next_period_label {
                s.push_str(&format!(
                    "\nNote: your next predicted period is around {next} — pause fasting during those days and resume right after."
                ));
            }
            s
        };
        if !hits.is_empty() {
            plan.push_str(&format!("\n\n{}", hits[0].doc.content));
        }
        return Answer { text: plan, citations, used_gemini: false };
    }

    if hits.is_empty() {
        return Answer {
            text: "I couldn't find a verified Syafi'i fiqh reference for that in my local knowledge base. Try asking about haid, istihadah, spotting, mandi wajib, qada' solat/puasa, fidyah, jamak/qasar, or add a free GEMINI_API_KEY in .env for full conversational answers.".into(),
            citations: vec![],
            used_gemini: false,
        };
    }

    let mut text = String::new();
    for (i, h) in hits.iter().take(2).enumerate() {
        if i > 0 {
            text.push_str("\n\n");
        }
        text.push_str(&format!("{} [{}]", h.doc.content, i + 1));
    }
    Answer { text, citations, used_gemini: false }
}

async fn call_gemini(
    http: &reqwest::Client,
    api_key: &str,
    question: &str,
    hits: &[Hit],
    history: &[(String, String)],
    ctx: &UserContext,
) -> anyhow::Result<String> {
    let context = if hits.is_empty() {
        "(No specific document matched in the local KB; answer gently with standard Syafi'i guidance and remind the user to verify with an ustaz/ustazah.)".into()
    } else {
        hits.iter()
            .enumerate()
            .map(|(i, h)| format!("[{}] {} ({})\n{}", i + 1, h.doc.title, h.doc.source, h.doc.content))
            .collect::<Vec<_>>()
            .join("\n\n")
    };

    let recent_chat = history
        .iter()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|(r, m)| format!("{}: {}", if r == "user" { "User" } else { "Noorify" }, m))
        .collect::<Vec<_>>()
        .join("\n");

    let prompt = format!(
        "You are Noorify, a warm, knowledgeable Muslim lifestyle & Syafi'i fiqh assistant for Malaysian users.\n\
         Rules:\n\
         1. Use the verified Syafi'i / JAKIM sources below when relevant and cite them inline like [1], [2]. For basic, well-known Islamic facts not in the sources (e.g. number of rakaat, basic doa), answer accurately using standard Syafi'i knowledge.\n\
         2. Reply naturally and warmly in the same language the user used (English or Bahasa Melayu).\n\
         3. Keep answers clear, practical, and concise (2–5 sentences, or short bullet points if planning a schedule).\n\
         4. If the user asks to plan their qada' puasa, use their Noorify state below (remaining days & predicted period) to suggest a realistic schedule.\n\
         5. Never issue a formal fatwa; for complex personal cases, advise consulting an ustaz/ustazah.\n\n\
         USER NOORIFY STATE:\n{}\n\n\
         VERIFIED SOURCES:\n{}\n\n\
         RECENT CONVERSATION:\n{}\n\n\
         CURRENT MESSAGE: {}",
        ctx.summary(),
        context,
        if recent_chat.is_empty() { "(new conversation)" } else { &recent_chat },
        question
    );

    let body = json!({
        "contents": [{ "parts": [{ "text": prompt }] }],
        "generationConfig": { "temperature": 0.35, "maxOutputTokens": 1024 }
    });

    let mut endpoints: Vec<(String, &'static str)> = Vec::new();
    for model in ["gemini-2.5-flash", "gemini-2.0-flash", "gemini-flash-latest"] {
        endpoints.push((
            format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"),
            model,
        ));
    }
    // `AQ.` keys may be Vertex AI Express Mode keys — include that endpoint as fallback too
    if api_key.starts_with("AQ.") {
        for model in ["gemini-2.5-flash", "gemini-2.0-flash"] {
            endpoints.push((
                format!("https://aiplatform.googleapis.com/v1/publishers/google/models/{model}:generateContent"),
                model,
            ));
        }
    }

    let mut last_err = anyhow::anyhow!("no Gemini endpoints tried");
    for (url, model) in endpoints {
        let resp = match http
            .post(&url)
            .header("x-goog-api-key", api_key)
            .json(&body)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = anyhow::anyhow!("{model} network error: {e}");
                continue;
            }
        };
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            last_err = anyhow::anyhow!("{model} ({url}) HTTP {status}: {raw}");
            continue;
        }
        let json: serde_json::Value = serde_json::from_str(&raw)?;
        let text = json["candidates"][0]["content"]["parts"]
            .as_array()
            .map(|parts| {
                parts
                    .iter()
                    .filter(|p| !p["thought"].as_bool().unwrap_or(false))
                    .filter_map(|p| p["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let text = text.trim();
        if !text.is_empty() {
            return Ok(text.to_string());
        }
        last_err = anyhow::anyhow!("{model} returned empty text");
    }
    Err(last_err)
}

/// Structured action extracted from plain-language input (SRS AI-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickAction {
    StartPeriod { symptoms: Option<String> },
    EndPeriod,
    LogPrayer { prayer: Prayer, status: &'static str },
    LogFast { kind: FastType, status: FastStatus },
}

/// Parse natural-language logging phrases like:
/// - "period started today, cramps"
/// - "period ended"
/// - "done subuh" / "missed asar" / "late zohor"
/// - "fasted sunnah" / "qada puasa done"
pub fn parse_quick_action(input: &str) -> Option<QuickAction> {
    let lower = input.trim().to_lowercase();
    if lower.ends_with('?')
        || lower.starts_with("do i")
        || lower.starts_with("can i")
        || lower.starts_with("what")
        || lower.starts_with("how")
        || lower.starts_with("help")
        || lower.starts_with("plan")
        || lower.starts_with("perlu")
        || lower.starts_with("boleh")
        || lower.starts_with("adakah")
        || lower.starts_with("macam mana")
    {
        return None;
    }

    let mentions_period = lower.contains("period") || lower.contains("haid");
    if mentions_period {
        if lower.contains("end") || lower.contains("stop") || lower.contains("habis") || lower.contains("suci") {
            return Some(QuickAction::EndPeriod);
        }
        if lower.contains("start") || lower.contains("began") || lower.contains("mula") || lower.contains("datang") {
            let symptoms = input
                .split_once(',')
                .or_else(|| input.split_once(" with "))
                .map(|(_, s)| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some(QuickAction::StartPeriod { symptoms });
        }
    }

    let prayer = [
        ("subuh", Prayer::Fajr),
        ("fajr", Prayer::Fajr),
        ("zohor", Prayer::Dhuhr),
        ("zuhur", Prayer::Dhuhr),
        ("dhuhr", Prayer::Dhuhr),
        ("asar", Prayer::Asr),
        ("asr", Prayer::Asr),
        ("maghrib", Prayer::Maghrib),
        ("isyak", Prayer::Isha),
        ("isha", Prayer::Isha),
    ]
    .into_iter()
    .find(|(kw, _)| lower.contains(kw))
    .map(|(_, p)| p);

    if let Some(p) = prayer {
        let status = if lower.contains("miss") || lower.contains("tinggal") {
            Some("missed")
        } else if lower.contains("late") || lower.contains("lewat") {
            Some("late")
        } else if lower.contains("done") || lower.contains("prayed") || lower.contains("dah") || lower.contains("selesai") {
            Some("done")
        } else {
            None
        };
        if let Some(status) = status {
            return Some(QuickAction::LogPrayer { prayer: p, status });
        }
    }

    if lower.contains("fast") || lower.contains("puasa") {
        let kind = if lower.contains("qada") || lower.contains("ganti") {
            FastType::Qada
        } else if lower.contains("sunnah") || lower.contains("sunat") {
            FastType::Sunnah
        } else if lower.contains("nazar") {
            FastType::Nazar
        } else if lower.contains("ramadan") || lower.contains("ramadhan") {
            FastType::Ramadan
        } else {
            FastType::Sunnah
        };
        let status = if lower.contains("miss") || lower.contains("batal") {
            Some(FastStatus::Missed)
        } else if lower.contains("done") || lower.contains("fasted") || lower.contains("selesai") || lower.contains("dah") {
            Some(FastStatus::Fasted)
        } else {
            None
        };
        if let Some(status) = status {
            return Some(QuickAction::LogFast { kind, status });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_period_start_with_symptoms() {
        assert_eq!(
            parse_quick_action("period started today, cramps and tired"),
            Some(QuickAction::StartPeriod { symptoms: Some("cramps and tired".into()) })
        );
    }

    #[test]
    fn parses_prayer_and_fast_logs() {
        assert_eq!(
            parse_quick_action("missed asar"),
            Some(QuickAction::LogPrayer { prayer: Prayer::Asr, status: "missed" })
        );
        assert_eq!(
            parse_quick_action("qada puasa done"),
            Some(QuickAction::LogFast { kind: FastType::Qada, status: FastStatus::Fasted })
        );
    }

    #[test]
    fn questions_are_not_parsed_as_actions() {
        assert_eq!(parse_quick_action("Do I need to qada missed asar during period?"), None);
        assert_eq!(parse_quick_action("Help me plan my qada puasa"), None);
    }
}
