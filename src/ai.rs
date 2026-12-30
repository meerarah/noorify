//! Gemini API client (with local RAG fallback) and plain-language logger.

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

pub struct Answer {
    pub text: String,
    pub citations: Vec<String>,
    pub used_gemini: bool,
}

/// Answer a user's fiqh question using RAG (BM25 retrieval + Gemini, with local fallback).
pub async fn answer_question(http: &reqwest::Client, question: &str) -> Answer {
    let hits = rag::retrieve(question, 3);
    if hits.is_empty() {
        return Answer {
            text: "I couldn't find a verified Syafi'i fiqh reference in my knowledge base for that question. Try asking about haid, istihadah, qada' solat, qada' puasa, fidyah, or sunnah fasting — or consult an ustaz/ustazah directly.".into(),
            citations: vec![],
            used_gemini: false,
        };
    }

    let citations: Vec<String> = hits
        .iter()
        .enumerate()
        .map(|(i, h)| format!("[{}] {} — {}", i + 1, h.doc.title, h.doc.source))
        .collect();

    if let Some(key) = gemini_api_key() {
        if let Ok(reply) = call_gemini(http, &key, question, &hits).await {
            return Answer { text: reply, citations, used_gemini: true };
        }
    }

    // Local grounded RAG fallback (works offline or without an API key)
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
) -> anyhow::Result<String> {
    let context: String = hits
        .iter()
        .enumerate()
        .map(|(i, h)| {
            format!(
                "[{}] {} ({})\n{}",
                i + 1,
                h.doc.title,
                h.doc.source,
                h.doc.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    let prompt = format!(
        "You are Noorify's fiqh assistant. Follow these rules strictly:\n\
         1. Answer ONLY using the verified Syafi'i / JAKIM sources below.\n\
         2. Cite sources inline like [1], [2].\n\
         3. Reply in the same language as the user (English or Bahasa Melayu).\n\
         4. Keep the answer concise (2-4 sentences). Never issue a fatwa.\n\
         5. If the sources do not cover the question, say so clearly.\n\n\
         SOURCES:\n{context}\n\n\
         USER QUESTION: {question}"
    );

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key={api_key}"
    );
    let body = json!({
        "contents": [{ "parts": [{ "text": prompt }] }],
        "generationConfig": { "temperature": 0.2, "maxOutputTokens": 300 }
    });

    let res: serde_json::Value = http
        .post(&url)
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let text = res["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("empty Gemini response"))?;
    Ok(text.trim().to_string())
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
    // Questions are routed to the RAG assistant, not the logger
    if lower.ends_with('?') || lower.starts_with("do i") || lower.starts_with("can i")
        || lower.starts_with("what") || lower.starts_with("how") || lower.starts_with("perlu")
        || lower.starts_with("boleh") || lower.starts_with("adakah")
    {
        return None;
    }

    // 1. Period start / end
    let mentions_period = lower.contains("period") || lower.contains("haid");
    if mentions_period {
        if lower.contains("end") || lower.contains("stop") || lower.contains("habis") || lower.contains("suci") {
            return Some(QuickAction::EndPeriod);
        }
        if lower.contains("start") || lower.contains("began") || lower.contains("mula") || lower.contains("datang") {
            // Anything after a comma or "with" becomes symptoms
            let symptoms = input
                .split_once(',')
                .or_else(|| input.split_once(" with "))
                .map(|(_, s)| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some(QuickAction::StartPeriod { symptoms });
        }
    }

    // 2. Solat logging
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

    // 3. Puasa logging
    if lower.contains("fast") || lower.contains("puasa") {
        let kind = if lower.contains("qada") || lower.contains("ganti") {
            FastType::Qada
        } else if lower.contains("sunnah") {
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
    }
}
