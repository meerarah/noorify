//! Hijri calendar (Aladhan API + offline tabular fallback) and
//! Islamic fasting day rules (Puasa Sunat, Wajib, and Hari Haram Berpuasa).

use anyhow::Result;
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::HashMap;

pub const HIJRI_MONTHS: [&str; 12] = [
    "Muharram",
    "Safar",
    "Rabiulawal",
    "Rabiulakhir",
    "Jamadilawal",
    "Jamadilakhir",
    "Rejab",
    "Syaaban",
    "Ramadan",
    "Syawal",
    "Zulkaedah",
    "Zulhijjah",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HijriDate {
    pub day: u8,
    pub month: u8, // 1..=12
    pub year: i32,
}

impl HijriDate {
    pub fn month_name(self) -> &'static str {
        HIJRI_MONTHS
            .get((self.month.saturating_sub(1)) as usize)
            .copied()
            .unwrap_or("")
    }

    pub fn format_short(self) -> String {
        format!("{} {} {} H", self.day, self.month_name(), self.year)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayFast {
    pub name: &'static str,
    /// "wajib" | "sunat" | "haram"
    pub category: &'static str,
}

/// Determine all Islamic fasting observances (Wajib, Sunat, or Haram) on `date`.
pub fn fasts_on(date: NaiveDate, h: HijriDate) -> Vec<DayFast> {
    // 1. Forbidden fasting days (Hari Haram Berpuasa)
    if h.month == 10 && h.day == 1 {
        return vec![DayFast { name: "Hari Raya Aidilfitri (Haram berpuasa)", category: "haram" }];
    }
    if h.month == 12 && h.day == 10 {
        return vec![DayFast { name: "Hari Raya Aidiladha (Haram berpuasa)", category: "haram" }];
    }
    if h.month == 12 && (11..=13).contains(&h.day) {
        return vec![DayFast { name: "Hari Tasyrik (Haram berpuasa)", category: "haram" }];
    }

    // 2. Obligatory fasting (Ramadan)
    if h.month == 9 {
        return vec![DayFast { name: "Puasa Ramadan (Wajib)", category: "wajib" }];
    }

    // 3. Recommended Sunnah fasts (Puasa Sunat) — can overlap on the same day
    let mut out = Vec::new();
    match (h.month, h.day) {
        (1, 9) => out.push(DayFast { name: "Puasa Tasu'a", category: "sunat" }),
        (1, 10) => out.push(DayFast { name: "Puasa Asyura", category: "sunat" }),
        (8, 1..=15) => out.push(DayFast { name: "Puasa Sunat Sya'ban", category: "sunat" }),
        (10, 2..=30) => out.push(DayFast { name: "Puasa 6 Syawal", category: "sunat" }),
        (12, 1..=8) => out.push(DayFast { name: "Puasa Awal Zulhijjah", category: "sunat" }),
        (12, 9) => out.push(DayFast { name: "Puasa Hari Arafah", category: "sunat" }),
        _ => {}
    }

    if (13..=15).contains(&h.day) {
        out.push(DayFast { name: "Hari Putih (Ayyamul Bidh)", category: "sunat" });
    }

    match date.weekday() {
        Weekday::Mon => out.push(DayFast { name: "Puasa Sunat Isnin", category: "sunat" }),
        Weekday::Thu => out.push(DayFast { name: "Puasa Sunat Khamis", category: "sunat" }),
        _ => {}
    }

    out
}

/// Fetch a full Gregorian month's Hijri dates from Aladhan's free Hijri Calendar API.
pub async fn fetch_month(
    client: &reqwest::Client,
    year: i32,
    month: u32,
) -> Result<HashMap<NaiveDate, HijriDate>> {
    let url = format!("https://api.aladhan.com/v1/gToHCalendar/{month}/{year}");
    let json: serde_json::Value = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let arr = json["data"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing data array from Aladhan Hijri API"))?;

    let mut map = HashMap::new();
    for item in arr {
        let g_str = item["gregorian"]["date"].as_str(); // "DD-MM-YYYY"
        let h_day = item["hijri"]["day"].as_str().and_then(|s| s.parse::<u8>().ok());
        let h_month = item["hijri"]["month"]["number"].as_u64().map(|n| n as u8);
        let h_year = item["hijri"]["year"].as_str().and_then(|s| s.parse::<i32>().ok());

        if let (Some(gs), Some(d), Some(m), Some(y)) = (g_str, h_day, h_month, h_year) {
            if let Ok(gd) = NaiveDate::parse_from_str(gs, "%d-%m-%Y") {
                map.insert(gd, HijriDate { day: d, month: m, year: y });
            }
        }
    }
    Ok(map)
}

/// Offline tabular Islamic calendar conversion (Kuwaiti algorithm).
/// Used as an instant fallback if the Aladhan API is unreachable.
pub fn gregorian_to_hijri(date: NaiveDate) -> HijriDate {
    let y = date.year() as i64;
    let m = date.month() as i64;
    let d = date.day() as i64;

    // Julian Day Number (Fliegel-Van Flandern)
    let a = (14 - m) / 12;
    let y2 = y + 4800 - a;
    let m2 = m + 12 * a - 3;
    let jdn = d + (153 * m2 + 2) / 5 + 365 * y2 + y2 / 4 - y2 / 100 + y2 / 400 - 32045;

    // JDN -> Tabular Hijri
    let l = jdn - 1948440 + 10632;
    let n = (l - 1) / 10631;
    let l = l - 10631 * n + 354;
    let j = ((10985 - l) / 5316) * ((50 * l) / 17719) + (l / 5670) * ((43 * l) / 15238);
    let l = l - ((30 - j) / 15) * ((17719 * j) / 50) - (j / 16) * ((15238 * j) / 43) + 29;
    let h_month = (24 * l) / 709;
    let h_day = l - (709 * h_month) / 24;
    let h_year = 30 * n + j - 30;

    HijriDate {
        day: h_day.clamp(1, 30) as u8,
        month: h_month.clamp(1, 12) as u8,
        year: h_year as i32,
    }
}

/// Most recent Ramadan Hijri year that has already started on or before `today`.
pub fn latest_ramadan_year(today: NaiveDate) -> i32 {
    let h = gregorian_to_hijri(today);
    if h.month >= 9 { h.year } else { h.year - 1 }
}

/// All 29–30 Gregorian dates belonging to Ramadan of `hijri_year` (in chronological order).
pub fn ramadan_dates(hijri_year: i32) -> Vec<(NaiveDate, HijriDate)> {
    // Approximate Gregorian year: hijri_year * 0.97 + 622
    let approx_year = ((hijri_year as f64) * 0.970224 + 621.57).round() as i32;
    let start_scan = NaiveDate::from_ymd_opt(approx_year - 1, 1, 1).unwrap();
    let end_scan = NaiveDate::from_ymd_opt(approx_year + 1, 12, 31).unwrap();

    let mut out = Vec::new();
    let mut d = start_scan;
    while d <= end_scan {
        let h = gregorian_to_hijri(d);
        if h.year == hijri_year && h.month == 9 {
            out.push((d, h));
        } else if !out.is_empty() {
            break;
        }
        d = match d.succ_opt() {
            Some(next) => next,
            None => break,
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn haram_days_override_sunat() {
        // 13 Zulhijjah on a Monday -> Hari Tasyrik (Haram), NOT Ayyamul Bidh or Isnin
        let mon = g(2026, 12, 28);
        let fasts = fasts_on(mon, HijriDate { day: 13, month: 12, year: 1447 });
        assert_eq!(fasts.len(), 1);
        assert_eq!(fasts[0].category, "haram");
    }

    #[test]
    fn ayyamul_bidh_and_monday_overlap() {
        let mon = g(2026, 12, 28);
        let fasts = fasts_on(mon, HijriDate { day: 14, month: 7, year: 1448 });
        let names: Vec<_> = fasts.iter().map(|f| f.name).collect();
        assert!(names.contains(&"Hari Putih (Ayyamul Bidh)"));
        assert!(names.contains(&"Puasa Sunat Isnin"));
    }

    #[test]
    fn arafah_and_asyura_detected() {
        let wed = g(2026, 12, 30);
        let arafah = fasts_on(wed, HijriDate { day: 9, month: 12, year: 1447 });
        assert_eq!(arafah[0].name, "Puasa Hari Arafah");

        let asyura = fasts_on(wed, HijriDate { day: 10, month: 1, year: 1448 });
        assert_eq!(asyura[0].name, "Puasa Asyura");
    }

    #[test]
    fn offline_hijri_conversion_is_reasonable() {
        let h = gregorian_to_hijri(g(2026, 12, 30));
        assert_eq!(h.year, 1448);
        assert_eq!(h.month, 7); // Rejab
        assert!((18..=22).contains(&h.day));
    }

    #[test]
    fn ramadan_dates_returns_29_or_30_days() {
        let days = ramadan_dates(1447);
        assert!((29..=30).contains(&days.len()));
        assert!(days.iter().all(|(_, h)| h.year == 1447 && h.month == 9));
        assert_eq!(latest_ramadan_year(g(2026, 12, 30)), 1447);
    }
}
