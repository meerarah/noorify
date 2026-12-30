//! Retrieval-Augmented Generation (RAG) knowledge base and BM25 retriever.
//!
//! Contains curated Syafi'i / JAKIM fiqh references for menstruation (haid),
//! istihadah, solat, puasa, and qada'. Includes an automated retrieval
//! evaluation test suite (SRS AI-07).

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub struct Doc {
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: &'static str,
    pub title: &'static str,
    pub source: &'static str,
    pub keywords: &'static str,
    pub content: &'static str,
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub doc: &'static Doc,
    pub score: f64,
}

pub const DISCLAIMER: &str =
    "Guidance based on Syafi'i fiqh references. Noorify does not issue fatwas — please consult an ustaz/ustazah for your specific situation.";

/// Curated Syafi'i & Malaysian (JAKIM / Pejabat Mufti WP) fiqh knowledge base.
pub const KB: &[Doc] = &[
    Doc {
        id: "haid-duration",
        title: "Duration of Haid (Menstruation)",
        source: "Al-Majmu' (Imam al-Nawawi) · Garis Panduan Haid JAKIM",
        keywords: "haid period duration minimum maximum days 15 24 hours normal",
        content: "In the Syafi'i madhhab, the minimum duration of haid is 1 day and 1 night (24 hours), the typical duration is 6 or 7 days, and the maximum duration is 15 days and 15 nights. The minimum period of purity (tuhr) between two haid cycles is 15 days.",
    },
    Doc {
        id: "istihadah-15-days",
        title: "Istihadah (Bleeding Beyond 15 Days)",
        source: "Pejabat Mufti Wilayah Persekutuan (Al-Kafi li al-Fatawi)",
        keywords: "istihadah bleeding more than 15 days prolonged non-menstrual wudhu solat",
        content: "Bleeding that exceeds the 15-day maximum of haid (or lasts less than 24 hours) is classified as istihadah (non-menstrual bleeding). A woman in istihadah is still obligated to perform solat and puasa. She cleans herself, uses protection, takes a fresh wudhu after each prayer time enters, and prays as normal.",
    },
    Doc {
        id: "qada-solat-haid",
        title: "Qada' Solat Missed During Haid",
        source: "Sahih al-Bukhari (321) & Muslim (335) · Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "qada replace solat prayer missed during haid period excused wajib",
        content: "Solat missed during haid does NOT need to be replaced (qada'). Aishah (RA) reported: 'We were ordered to make up the fasts (puasa), and we were not ordered to make up the prayers (solat).' Performing solat is prohibited during haid.",
    },
    Doc {
        id: "qada-puasa-haid",
        title: "Qada' Puasa Missed During Ramadan",
        source: "Sahih Muslim (335) · Pejabat Mufti Wilayah Persekutuan",
        keywords: "qada replace puasa fast fasting ramadan haid period wajib before next ramadan",
        content: "Ramadan fasts missed due to haid MUST be replaced (qada') after Ramadan, before the arrival of the next Ramadan. The replacement fasts do not have to be done on consecutive days, though doing them sooner is encouraged.",
    },
    Doc {
        id: "haid-after-waktu-enters",
        title: "Period Starts After a Prayer Time Enters",
        source: "Al-Majmu' (Imam al-Nawawi) · Pejabat Mufti WP (Al-Kafi)",
        keywords: "period haid starts after zohor asar maghrib isyak subuh waktu entered qada solat",
        content: "In the Syafi'i madhhab, if a prayer time enters (for example, Zohor begins) and enough time passes to perform that prayer (plus wudhu) before haid starts, and the woman had not yet prayed it, she must make up (qada') that single prayer after her haid ends. If haid starts immediately as the time enters before she could pray, no qada' is needed.",
    },
    Doc {
        id: "haid-ends-before-waktu-ends",
        title: "Period Ends Before a Prayer Time Ends",
        source: "Al-Fiqh al-Manhaji (Syafi'i) · Pejabat Mufti WP",
        keywords: "period haid ends stops suci before asar isyak subuh maghrib mandi wajib jamak",
        content: "If haid ends while enough time remains in a prayer waktu to say Takbiratul Ihram, that prayer becomes obligatory (perform mandi wajib and pray). In the Syafi'i madhhab, if haid ends during Asar time, both Zohor and Asar are prayed; if it ends during Isyak time, both Maghrib and Isyak are prayed.",
    },
    Doc {
        id: "haid-ends-after-subuh",
        title: "Period Ends After Subuh During Ramadan",
        source: "Pejabat Mufti Wilayah Persekutuan (Irsyad Al-Fatwa)",
        keywords: "period haid ends after subuh fajr ramadan fast puasa imsak qada",
        content: "If haid ends after Subuh (Fajr) has already entered during Ramadan, the woman cannot fast that day because she was not in a state of purity before dawn. That day still counts as a missed Ramadan fast and must be replaced (qada') later. If haid ends before Subuh, she makes the intention (niat) and fasts even if she performs mandi wajib after Subuh.",
    },
    Doc {
        id: "sunnah-fasting-qada",
        title: "Sunnah Fasts & Combining with Qada' Puasa",
        source: "Pejabat Mufti Wilayah Persekutuan (Irsyad Al-Fatwa Siri ke-232)",
        keywords: "sunnah fast puasa monday thursday isnin khamis ayyamul bidh syawal combine qada niat",
        content: "Recommended sunnah fasts include Mondays and Thursdays (Isnin & Khamis), Ayyamul Bidh (13th, 14th, 15th of each Hijri month), and 6 days of Syawal. According to Pejabat Mufti WP (Syafi'i scholars such as Imam al-Ramli), fasting qada' on a Monday/Thursday or in Syawal still earns the reward of the sunnah day, though separating qada' and Syawal fasts is more complete.",
    },
    Doc {
        id: "fidyah-delayed-qada",
        title: "Fidyah for Delaying Qada' Puasa",
        source: "Lembaga Zakat Selangor · Garis Panduan Fidyah JAKIM",
        keywords: "fidyah late delay next ramadan qada puasa fine pay cupak",
        content: "In the Syafi'i madhhab, if someone delays replacing missed Ramadan fasts until the next Ramadan arrives without a valid Syarie excuse, they must still qada' the missed days AND pay fidyah (one mudd / ~600g of staple food or its cash equivalent set by the state zakat authority) for each missed day.",
    },
    Doc {
        id: "qada-solat-missed",
        title: "Qada' Solat Missed Without Valid Excuse",
        source: "Sahih al-Bukhari (597) · Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "qada solat missed overslept forgot sengaja replace prayer immediately",
        content: "Any fardhu prayer missed due to oversleeping, forgetfulness, or negligence must be replaced (qada'). The Prophet (SAW) said: 'Whoever forgets a prayer, let him pray it when he remembers it.' Prayers missed without a valid excuse should be made up as soon as possible.",
    },
];

/// Synonym map so English and Bahasa Melayu queries match the same documents.
fn expand_token(tok: &str) -> &'static [&'static str] {
    match tok {
        "period" | "menstruation" | "menstrual" | "menses" | "datang" | "bulan" => &["haid"],
        "prayer" | "prayers" | "salah" | "sembahyang" => &["solat"],
        "fast" | "fasting" | "fasts" => &["puasa"],
        "replace" | "ganti" | "makeup" | "qadha" => &["qada"],
        "subuh" | "fajr" | "dawn" => &["subuh", "fajr"],
        "zohor" | "zuhur" | "dhuhr" => &["zohor"],
        "asar" | "asr" => &["asar"],
        "isyak" | "isha" => &["isyak"],
        "monday" | "thursday" | "isnin" | "khamis" => &["sunnah", "monday", "thursday"],
        "bleeding" | "darah" => &["bleeding", "istihadah"],
        "ramadhan" => &["ramadan"],
        _ => &[],
    }
}

fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
    {
        out.push(raw.to_string());
        for &syn in expand_token(raw) {
            out.push(syn.to_string());
        }
    }
    out
}

/// Retrieve up to `top_k` most relevant fiqh documents using BM25 scoring.
pub fn retrieve(query: &str, top_k: usize) -> Vec<Hit> {
    let q_tokens: HashSet<String> = tokenize(query).into_iter().collect();
    if q_tokens.is_empty() {
        return vec![];
    }

    let doc_tokens: Vec<Vec<String>> = KB
        .iter()
        .map(|d| tokenize(&format!("{} {} {} {}", d.title, d.title, d.keywords, d.content)))
        .collect();

    let n = KB.len() as f64;
    let avg_dl = doc_tokens.iter().map(|t| t.len() as f64).sum::<f64>() / n;

    // Document frequency per query term
    let mut df: HashMap<&str, usize> = HashMap::new();
    for q in &q_tokens {
        let count = doc_tokens
            .iter()
            .filter(|dt| dt.iter().any(|w| w == q))
            .count();
        df.insert(q.as_str(), count);
    }

    let k1 = 1.5;
    let b = 0.75;
    let mut hits: Vec<Hit> = KB
        .iter()
        .zip(doc_tokens.iter())
        .map(|(doc, dt)| {
            let dl = dt.len() as f64;
            let mut tf_map: HashMap<&str, usize> = HashMap::new();
            for w in dt {
                *tf_map.entry(w.as_str()).or_insert(0) += 1;
            }
            let mut score = 0.0;
            for q in &q_tokens {
                let tf = *tf_map.get(q.as_str()).unwrap_or(&0) as f64;
                if tf == 0.0 {
                    continue;
                }
                let df_q = *df.get(q.as_str()).unwrap_or(&0) as f64;
                let idf = ((n - df_q + 0.5) / (df_q + 0.5) + 1.0).ln();
                score += idf * (tf * (k1 + 1.0)) / (tf + k1 * (1.0 - b + b * dl / avg_dl));
            }
            Hit { doc, score }
        })
        .filter(|h| h.score > 0.0)
        .collect();

    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(top_k);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Automated RAG retrieval evaluation suite (SRS AI-07).
    /// Measures Recall@2 across representative English & BM fiqh questions.
    #[test]
    fn rag_eval_recall_at_2() {
        let eval_set = [
            ("Do I need to replace solat missed during my period?", "qada-solat-haid"),
            ("Perlu ganti puasa Ramadan kalau datang bulan?", "qada-puasa-haid"),
            ("My bleeding has lasted 17 days, what should I do?", "istihadah-15-days"),
            ("My period started after Zohor entered before I prayed", "haid-after-waktu-enters"),
            ("Period ended after Subuh in Ramadan, can I fast today?", "haid-ends-after-subuh"),
            ("Do I have to pay fidyah if I delayed qada puasa past next Ramadan?", "fidyah-delayed-qada"),
            ("Can I combine qada puasa with Monday Thursday sunnah fast?", "sunnah-fasting-qada"),
        ];

        let mut passed = 0;
        for (q, expected_id) in eval_set {
            let hits = retrieve(q, 2);
            if hits.iter().any(|h| h.doc.id == expected_id) {
                passed += 1;
            } else {
                panic!("RAG eval failed for `{q}`: expected `{expected_id}`, got {:?}", hits.iter().map(|h| h.doc.id).collect::<Vec<_>>());
            }
        }
        assert_eq!(passed, eval_set.len());
    }
}
