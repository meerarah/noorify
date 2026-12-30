//! Prayer times: fetching from the Aladhan API and time calculations.

use anyhow::{Context, Result, anyhow};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};
use std::str::FromStr;

/// Malaysian prayer locations (used with Aladhan JAKIM method=17).
#[derive(Debug, Clone, Copy)]
pub struct Location {
    pub slug: &'static str,
    pub label: &'static str,
    pub lat: f64,
    pub lng: f64,
}

pub const LOCATIONS: &[Location] = &[
    Location { slug: "kl", label: "Kuala Lumpur", lat: 3.1390, lng: 101.6869 },
    Location { slug: "selangor", label: "Selangor (Shah Alam)", lat: 3.0733, lng: 101.5185 },
    Location { slug: "putrajaya", label: "Putrajaya", lat: 2.9264, lng: 101.6964 },
    Location { slug: "johor", label: "Johor (Johor Bahru)", lat: 1.4927, lng: 103.7414 },
    Location { slug: "penang", label: "Pulau Pinang", lat: 5.4141, lng: 100.3288 },
    Location { slug: "perak", label: "Perak (Ipoh)", lat: 4.5975, lng: 101.0901 },
    Location { slug: "melaka", label: "Melaka", lat: 2.1896, lng: 102.2501 },
    Location { slug: "n9", label: "Negeri Sembilan (Seremban)", lat: 2.7297, lng: 101.9381 },
    Location { slug: "kedah", label: "Kedah (Alor Setar)", lat: 6.1248, lng: 100.3678 },
    Location { slug: "perlis", label: "Perlis (Kangar)", lat: 6.4414, lng: 100.1986 },
    Location { slug: "pahang", label: "Pahang (Kuantan)", lat: 3.8077, lng: 103.3260 },
    Location { slug: "terengganu", label: "Terengganu (Kuala Terengganu)", lat: 5.3117, lng: 103.1324 },
    Location { slug: "kelantan", label: "Kelantan (Kota Bharu)", lat: 6.1254, lng: 102.2381 },
    Location { slug: "sabah", label: "Sabah (Kota Kinabalu)", lat: 5.9804, lng: 116.0735 },
    Location { slug: "sarawak", label: "Sarawak (Kuching)", lat: 1.5533, lng: 110.3592 },
];

pub fn find_location(slug: &str) -> &'static Location {
    LOCATIONS
        .iter()
        .find(|l| l.slug == slug)
        .unwrap_or(&LOCATIONS[0])
}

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
