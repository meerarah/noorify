//! Prayer times: fetching from the Aladhan API and time calculations.

use anyhow::{Context, Result, anyhow};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prayer {
    Fajr,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    pub const ALL: [Prayer; 5] = [
        Prayer::Fajr,
        Prayer::Dhuhr,
        Prayer::Asr,
        Prayer::Maghrib,
        Prayer::Isha,
    ];

    /// Malay label shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Prayer::Fajr => "Subuh",
            Prayer::Dhuhr => "Zohor",
            Prayer::Asr => "Asar",
            Prayer::Maghrib => "Maghrib",
            Prayer::Isha => "Isyak",
        }
    }

    /// Key used in URLs and the database, e.g. "fajr".
    pub fn slug(self) -> &'static str {
        match self {
            Prayer::Fajr => "fajr",
            Prayer::Dhuhr => "dhuhr",
            Prayer::Asr => "asr",
            Prayer::Maghrib => "maghrib",
            Prayer::Isha => "isha",
        }
    }

    /// Key used in the Aladhan API response.
    fn api_key(self) -> &'static str {
        match self {
            Prayer::Fajr => "Fajr",
            Prayer::Dhuhr => "Dhuhr",
            Prayer::Asr => "Asr",
            Prayer::Maghrib => "Maghrib",
            Prayer::Isha => "Isha",
        }
    }
}

impl FromStr for Prayer {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        Prayer::ALL
            .into_iter()
            .find(|p| p.slug() == s)
            .ok_or_else(|| anyhow!("unknown prayer: {s}"))
    }
}

/// Today's five prayer times, in order.
#[derive(Debug, Clone)]
pub struct PrayerTimes(pub [(Prayer, NaiveTime); 5]);

impl PrayerTimes {
    pub fn get(&self, p: Prayer) -> NaiveTime {
        self.0.iter().find(|(q, _)| *q == p).map(|(_, t)| *t).unwrap()
    }
}

/// Fetch prayer times from Aladhan. `method=17` = JAKIM (Malaysia).
pub async fn fetch(
    client: &reqwest::Client,
    lat: f64,
    lng: f64,
    date: NaiveDate,
) -> Result<PrayerTimes> {
    let url = format!(
        "https://api.aladhan.com/v1/timings/{}?latitude={lat}&longitude={lng}&method=17",
        date.format("%d-%m-%Y")
    );
    let json: serde_json::Value = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let timings = &json["data"]["timings"];

    let mut out = [(Prayer::Fajr, NaiveTime::MIN); 5];
    for (i, p) in Prayer::ALL.into_iter().enumerate() {
        let raw = timings[p.api_key()]
            .as_str()
            .with_context(|| format!("missing time for {}", p.api_key()))?;
        // Values look like "05:43" or "05:43 (+08)"; keep "HH:MM".
        let t = NaiveTime::parse_from_str(raw.get(..5).unwrap_or(raw), "%H:%M")?;
        out[i] = (p, t);
    }
    Ok(PrayerTimes(out))
}

/// Next upcoming prayer. After Isyak, it's tomorrow's Subuh
/// (approximated with today's Subuh time).
pub fn next_prayer(times: &PrayerTimes, now: NaiveDateTime) -> (Prayer, NaiveDateTime) {
    for (p, t) in times.0 {
        let at = now.date().and_time(t);
        if at > now {
            return (p, at);
        }
    }
    let at = (now.date() + Duration::days(1)).and_time(times.get(Prayer::Fajr));
    (Prayer::Fajr, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PrayerTimes {
        let t = |s| NaiveTime::parse_from_str(s, "%H:%M").unwrap();
        PrayerTimes([
            (Prayer::Fajr, t("05:50")),
            (Prayer::Dhuhr, t("13:10")),
            (Prayer::Asr, t("16:30")),
            (Prayer::Maghrib, t("19:15")),
            (Prayer::Isha, t("20:30")),
        ])
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn next_is_asr_in_afternoon() {
        let (p, _) = next_prayer(&sample(), at("2026-12-30 14:00"));
        assert_eq!(p, Prayer::Asr);
    }

    #[test]
    fn after_isha_next_is_tomorrow_fajr() {
        let (p, when) = next_prayer(&sample(), at("2026-12-30 22:00"));
        assert_eq!(p, Prayer::Fajr);
        assert_eq!(when, at("2026-12-31 05:50"));
    }

    #[test]
    fn slug_round_trip() {
        for p in Prayer::ALL {
            assert_eq!(p.slug().parse::<Prayer>().unwrap(), p);
        }
    }
}
