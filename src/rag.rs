//! Retrieval-Augmented Generation (RAG) knowledge base and BM25 retriever.
//!
//! Contains 20 curated Syafi'i / JAKIM / Pejabat Mufti WP fiqh references
//! covering haid, istihadah, solat, puasa, qada', mandi wajib, musafir,
//! Quran etiquette, and daily worship. Includes an automated 12-question
//! Recall@2 evaluation suite (SRS AI-07).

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

/// Curated Syafi'i & Malaysian (JAKIM / Pejabat Mufti WP) fiqh knowledge base (20 topics).
pub const KB: &[Doc] = &[
    Doc {
        id: "haid-duration",
        title: "Duration of Haid (Menstruation)",
        source: "Al-Majmu' (Imam al-Nawawi) · Garis Panduan Haid JAKIM",
        keywords: "haid period duration minimum maximum days 15 24 hours normal tempoh",
        content: "In the Syafi'i madhhab, the minimum duration of haid is 1 day and 1 night (24 hours), the typical duration is 6 or 7 days, and the maximum duration is 15 days and 15 nights. The minimum period of purity (tuhr) between two haid cycles is 15 days.",
    },
    Doc {
        id: "istihadah-15-days",
        title: "Istihadah (Bleeding Beyond 15 Days)",
        source: "Pejabat Mufti Wilayah Persekutuan (Al-Kafi li al-Fatawi)",
        keywords: "istihadah bleeding more than 15 days prolonged non-menstrual wudhu solat lebih",
        content: "Bleeding that exceeds the 15-day maximum of haid (or lasts less than 24 hours) is classified as istihadah (non-menstrual bleeding). A woman in istihadah is still obligated to perform solat and puasa. She cleans herself, uses protection, takes a fresh wudhu after each prayer time enters, and prays as normal.",
    },
    Doc {
        id: "qada-solat-haid",
        title: "Qada' Solat Missed During Haid",
        source: "Sahih al-Bukhari (321) & Muslim (335) · Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "qada replace solat prayer missed during haid period excused wajib ganti",
        content: "Solat missed during haid does NOT need to be replaced (qada'). Aishah (RA) reported: 'We were ordered to make up the fasts (puasa), and we were not ordered to make up the prayers (solat).' Performing solat is prohibited during haid.",
    },
    Doc {
        id: "qada-puasa-haid",
        title: "Qada' Puasa Missed During Ramadan",
        source: "Sahih Muslim (335) · Pejabat Mufti Wilayah Persekutuan",
        keywords: "qada replace puasa fast fasting ramadan haid period wajib before next ramadan ganti",
        content: "Ramadan fasts missed due to haid MUST be replaced (qada') after Ramadan, before the arrival of the next Ramadan. The replacement fasts do not have to be done on consecutive days, though doing them sooner is encouraged.",
    },
    Doc {
        id: "haid-after-waktu-enters",
        title: "Period Starts After a Prayer Time Enters",
        source: "Al-Majmu' (Imam al-Nawawi) · Pejabat Mufti WP (Al-Kafi)",
        keywords: "period haid starts after zohor asar maghrib isyak subuh waktu entered qada solat masuk",
        content: "In the Syafi'i madhhab, if a prayer time enters (for example, Zohor begins) and enough time passes to perform that prayer (plus wudhu) before haid starts, and the woman had not yet prayed it, she must make up (qada') that single prayer after her haid ends. If haid starts immediately as the time enters before she could pray, no qada' is needed.",
    },
    Doc {
        id: "haid-ends-before-waktu-ends",
        title: "Period Ends Before a Prayer Time Ends",
        source: "Al-Fiqh al-Manhaji (Syafi'i) · Pejabat Mufti WP",
        keywords: "period haid ends stops suci before asar isyak subuh maghrib mandi wajib jamak habis",
        content: "If haid ends while enough time remains in a prayer waktu to say Takbiratul Ihram, that prayer becomes obligatory (perform mandi wajib and pray). In the Syafi'i madhhab, if haid ends during Asar time, both Zohor and Asar are prayed; if it ends during Isyak time, both Maghrib and Isyak are prayed.",
    },
    Doc {
        id: "haid-ends-after-subuh",
        title: "Period Ends After Subuh During Ramadan",
        source: "Pejabat Mufti Wilayah Persekutuan (Irsyad Al-Fatwa)",
        keywords: "period haid ends after subuh fajr ramadan fast puasa imsak qada habis",
        content: "If haid ends after Subuh (Fajr) has already entered during Ramadan, the woman cannot fast that day because she was not in a state of purity before dawn. That day still counts as a missed Ramadan fast and must be replaced (qada') later. If haid ends before Subuh, she makes the intention (niat) and fasts even if she performs mandi wajib after Subuh.",
    },
    Doc {
        id: "sunnah-fasting-qada",
        title: "Sunnah Fasts & Combining with Qada' Puasa",
        source: "Pejabat Mufti Wilayah Persekutuan (Irsyad Al-Fatwa Siri ke-232)",
        keywords: "sunnah sunat fast puasa monday thursday isnin khamis ayyamul bidh syawal combine qada niat",
        content: "Recommended sunnah fasts include Mondays and Thursdays (Isnin & Khamis), Ayyamul Bidh (13th, 14th, 15th of each Hijri month), and 6 days of Syawal. According to Pejabat Mufti WP (Syafi'i scholars such as Imam al-Ramli), fasting qada' on a Monday/Thursday or in Syawal still earns the reward of the sunnah day, though separating qada' and Syawal fasts is more complete.",
    },
    Doc {
        id: "fidyah-delayed-qada",
        title: "Fidyah for Delaying Qada' Puasa",
        source: "Lembaga Zakat Selangor · Garis Panduan Fidyah JAKIM",
        keywords: "fidyah late delay next ramadan qada puasa fine pay cupak tangguh",
        content: "In the Syafi'i madhhab, if someone delays replacing missed Ramadan fasts until the next Ramadan arrives without a valid Syarie excuse, they must still qada' the missed days AND pay fidyah (one mudd / ~600g of staple food or its cash equivalent set by the state zakat authority) for each missed day.",
    },
    Doc {
        id: "qada-solat-missed",
        title: "Qada' Solat Missed Without Valid Excuse",
        source: "Sahih al-Bukhari (597) · Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "qada solat missed overslept forgot sengaja replace prayer immediately terlajak lupa",
        content: "Any fardhu prayer missed due to oversleeping, forgetfulness, or negligence must be replaced (qada'). The Prophet (SAW) said: 'Whoever forgets a prayer, let him pray it when he remembers it.' Prayers missed without a valid excuse should be made up as soon as possible.",
    },
    Doc {
        id: "spotting-brown-discharge",
        title: "Brown or Yellow Discharge (Darah Coklat / Keruh)",
        source: "Al-Majmu' (Imam al-Nawawi) · Pejabat Mufti WP (Al-Kafi)",
        keywords: "spotting brown yellow discharge darah coklat keruh kekuningan before after haid period",
        content: "In the Syafi'i madhhab, brown (kudrah) or yellowish (sufrah) discharge that appears during the possible window of haid (within 15 days) is counted as haid. Once clear white discharge (al-qassah al-baida') or complete dryness appears and the period ends, any unrelated brownish spotting after tuhr is not haid.",
    },
    Doc {
        id: "mandi-wajib-steps",
        title: "Mandi Wajib (Ghusl) After Haid",
        source: "Al-Fiqh al-Manhaji (Syafi'i) · JAKIM",
        keywords: "mandi wajib ghusl bath steps rukun niat hair head after haid period suci",
        content: "Mandi wajib (ghusl) has two pillars (rukun) in the Syafi'i madhhab: (1) making the intention (niat) in the heart when water first touches the body ('Sahaja aku mandi wajib kerana Allah Ta'ala'), and (2) ensuring pure water reaches all external parts of the body, including the scalp, roots of the hair, and skin folds.",
    },
    Doc {
        id: "niat-puasa",
        title: "Intention (Niat) for Wajib, Qada' & Sunnah Fasts",
        source: "Al-Fiqh al-Manhaji (Syafi'i) · Pejabat Mufti WP",
        keywords: "niat intention puasa ramadan qada sunat sunnah before subuh zohor malam",
        content: "In the Syafi'i madhhab, obligatory fasts (Ramadan, Qada', and Nazar) require making the intention (niat) at night — anytime between Maghrib and Subuh. For voluntary sunnah fasts (like Isnin/Khamis or Syawal), you may still make the intention during the morning before Zohor as long as you have not eaten, drunk, or broken the fast since Subuh.",
    },
    Doc {
        id: "pregnant-breastfeeding-fast",
        title: "Fasting for Pregnant & Breastfeeding Mothers",
        source: "Pejabat Mufti Wilayah Persekutuan (Al-Kafi li al-Fatawi)",
        keywords: "pregnant breastfeeding ibu hamil mengandung menyusu puasa qada fidyah baby",
        content: "In the Syafi'i madhhab, if a pregnant or breastfeeding mother breaks her Ramadan fast out of fear for her own health (or both herself and the baby), she only needs to qada' the missed days. If she breaks it solely out of fear for the baby (e.g. milk supply dropping), she must both qada' the missed days and pay fidyah.",
    },
    Doc {
        id: "solat-jamak-qasar",
        title: "Solat Jamak & Qasar While Travelling (Musafir)",
        source: "Garis Panduan Solat Musafir JAKIM · Al-Fiqh al-Manhaji",
        keywords: "solat jamak qasar musafir travel distance km marhalah taqdim takhir balik kampung",
        content: "A traveller (musafir) going on a permissible journey of at least 2 marhalah (~81–82 km one way) may shorten (qasar) 4-rakaat prayers (Zohor, Asar, Isyak) to 2 rakaat and combine (jamak) Zohor+Asar or Maghrib+Isyak either in the earlier time (Jamak Taqdim) or later time (Jamak Ta'khir), for up to 3 full days (excluding arrival and departure days).",
    },
    Doc {
        id: "quran-during-haid",
        title: "Reading Quran & Zikir During Haid",
        source: "Pejabat Mufti Wilayah Persekutuan (Irsyad Al-Fatwa)",
        keywords: "quran mengaji mushaf read touch phone app zikir doa during haid period",
        content: "In the Syafi'i madhhab, a woman during haid is prohibited from touching a physical Mushaf or reciting the Quran with the intention of tilawah. However, she IS allowed to make zikir, selawat, istighfar, doa (including Quranic verses recited with the intention of doa/zikir, like Ayat Kursi or Bismillah), listen to Quran recitations, and read tafsir/translations.",
    },
    Doc {
        id: "sunat-dhuha-tahajjud",
        title: "Solat Sunat Dhuha & Tahajjud",
        source: "Sahih Muslim · Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "solat sunat dhuha tahajjud night prayer rakaat time waktu morning",
        content: "Solat Dhuha is performed from ~15–20 minutes after sunrise (Syuruk) until just before Zohor, with a minimum of 2 rakaat (commonly 2, 4, or 8). Solat Tahajjud is performed at night after Isyak and after waking from sleep, best in the last third of the night, starting from 2 rakaat followed by Witir.",
    },
    Doc {
        id: "wudhu-breakers",
        title: "Things That Break Wudhu (Perkara Membatalkan Wudhu)",
        source: "Al-Fiqh al-Manhaji (Syafi'i)",
        keywords: "wudhu wuduk ablution break batal sleep touch non-mahram skin fart",
        content: "In the Syafi'i madhhab, wudhu is broken by: (1) anything exiting the front or back passages, (2) losing consciousness or sleeping without sitting firmly upright, (3) direct skin-to-skin contact between adult non-mahram men and women without a barrier, and (4) touching private parts directly with the palm or inner fingers.",
    },
    Doc {
        id: "puasa-breakers",
        title: "Things That Break Puasa (Perkara Membatalkan Puasa)",
        source: "Pejabat Mufti Wilayah Persekutuan (Al-Kafi)",
        keywords: "puasa fast break batal eat drink forgot lupa vomit injection inhaler medicine",
        content: "Puasa is broken by intentionally eating, drinking, or inserting substances into an open body cavity, intentional vomiting, or the onset of haid/nifas. Eating or drinking purely out of forgetfulness (lupa) does NOT break your fast — simply stop as soon as you remember and continue fasting.",
    },
    Doc {
        id: "qada-puasa-planner",
        title: "Planning Qada' Puasa Around Your Cycle",
        source: "Pejabat Mufti Wilayah Persekutuan · Noorify Qada' Guide",
        keywords: "plan planner schedule rancang qada puasa cycle period days left how many",
        content: "To finish Qada' Puasa comfortably before the next Ramadan, spread your remaining days across Mondays and Thursdays (2 days/week) during your clean (tuhr) weeks, avoiding your predicted period window. Fasting qada' on Mondays and Thursdays is encouraged and does not need to be consecutive.",
    },
    Doc {
        id: "fardhu-rakaat",
        title: "Number of Rakaat for the 5 Daily Fardhu Prayers",
        source: "Al-Fiqh al-Manhaji (Syafi'i) · JAKIM",
        keywords: "rakaat berapa how many subuh fajr zohor zuhur dhuhr asar asr maghrib isyak isha jumaat fardhu solat",
        content: "The 5 daily obligatory (fardhu) prayers have 17 rakaat in total: Subuh (Fajr) = 2 rakaat, Zohor (Dhuhr) = 4 rakaat, Asar (Asr) = 4 rakaat, Maghrib = 3 rakaat, and Isyak (Isha) = 4 rakaat. On Fridays, Solat Jumaat (for men) is 2 rakaat replacing Zohor.",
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
        "bleeding" | "darah" => &["bleeding", "istihadah", "spotting"],
        "ramadhan" => &["ramadan"],
        "coklat" | "keruh" | "brown" | "spotting" => &["spotting", "brown", "coklat"],
        "mandi" | "ghusl" | "bath" => &["mandi", "wajib", "ghusl"],
        "niat" | "intention" => &["niat", "intention"],
        "hamil" | "mengandung" | "pregnant" | "menyusu" | "breastfeeding" => &["pregnant", "breastfeeding", "hamil"],
        "musafir" | "travel" | "travelling" | "jamak" | "qasar" => &["musafir", "jamak", "qasar"],
        "mengaji" | "mushaf" | "quran" => &["quran", "mushaf", "mengaji"],
        "wuduk" | "wudhu" | "ablution" => &["wudhu", "ablution"],
        "batal" | "break" | "breaks" | "broken" => &["break", "batal"],
        "plan" | "schedule" | "rancang" => &["plan", "planner", "schedule"],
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
    /// Measures Recall@2 across 12 representative English & BM fiqh questions.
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
            ("Is brown discharge or spotting counted as haid?", "spotting-brown-discharge"),
            ("Macam mana cara mandi wajib selepas habis haid?", "mandi-wajib-steps"),
            ("Boleh tak baca Quran masa period?", "quran-during-haid"),
            ("How far do I have to travel for solat jamak qasar?", "solat-jamak-qasar"),
            ("Help me plan my qada puasa around my cycle", "qada-puasa-planner"),
        ];

        for (q, expected_id) in eval_set {
            let hits = retrieve(q, 2);
            assert!(
                hits.iter().any(|h| h.doc.id == expected_id),
                "RAG eval failed for `{q}`: expected `{expected_id}`, got {:?}",
                hits.iter().map(|h| h.doc.id).collect::<Vec<_>>()
            );
        }
    }
}
