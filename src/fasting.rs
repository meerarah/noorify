//! Puasa (fasting) + qada' rules. Pure logic, no I/O, so it's easy to unit test.
//!
//! Fiqh notes (Syafi'i, default):
//! - Ramadan fasts missed for any reason (incl. haid) must be replaced (qada').
//! - Solat missed during haid is NOT replaced; only prayers marked "missed"
//!   (without a valid excuse) count towards solat qada'.

use anyhow::anyhow;
use chrono::{Datelike, NaiveDate, Weekday};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastType {
    Ramadan,
    Sunnah,
    Qada,
    Nazar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastStatus {
    Fasted,
    Missed,
    Haid,
}

impl FastType {
    pub const ALL: [FastType; 4] = [Self::Ramadan, Self::Sunnah, Self::Qada, Self::Nazar];
    pub fn slug(self) -> &'static str {
        match self {
            Self::Ramadan => "ramadan",
            Self::Sunnah => "sunnah",
            Self::Qada => "qada",
            Self::Nazar => "nazar",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ramadan => "Ramadan",
            Self::Sunnah => "Sunnah",
            Self::Qada => "Qada'",
            Self::Nazar => "Nazar",
        }
    }
}

impl FastStatus {
    pub const ALL: [FastStatus; 3] = [Self::Fasted, Self::Missed, Self::Haid];
    pub fn slug(self) -> &'static str {
        match self {
            Self::Fasted => "fasted",
            Self::Missed => "missed",
            Self::Haid => "haid",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fasted => "Fasted",
            Self::Missed => "Missed",
            Self::Haid => "Haid / excused",
        }
    }
}

impl FromStr for FastType {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> anyhow::Result<Self> {
        Self::ALL.into_iter().find(|t| t.slug() == s).ok_or_else(|| anyhow!("bad fast type: {s}"))
    }
}

impl FromStr for FastStatus {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> anyhow::Result<Self> {
        Self::ALL.into_iter().find(|t| t.slug() == s).ok_or_else(|| anyhow!("bad fast status: {s}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastEntry {
    pub kind: FastType,
    pub status: FastStatus,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct QadaSummary {
    /// Ramadan days missed or excused
    pub owed: usize,
    /// Qada' fasts completed
    pub replaced: usize,
    pub remaining: usize,
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn qada_puasa<'a>(entries: impl IntoIterator<Item = &'a FastEntry>) -> QadaSummary {
    let (mut owed, mut replaced) = (0, 0);
    for e in entries {
        match (e.kind, e.status) {
            (FastType::Ramadan, FastStatus::Missed | FastStatus::Haid) => owed += 1,
            (FastType::Qada, FastStatus::Fasted) => replaced += 1,
            _ => {}
        }
    }
    QadaSummary { owed, replaced, remaining: owed.saturating_sub(replaced) }
}

/// Monday & Thursday are sunnah fasting days.
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_mon_thu(d: NaiveDate) -> bool {
    matches!(d.weekday(), Weekday::Mon | Weekday::Thu)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(kind: FastType, status: FastStatus) -> FastEntry {
        FastEntry { kind, status }
    }

    #[test]
    fn haid_and_missed_ramadan_days_are_owed() {
        let log = [
            e(FastType::Ramadan, FastStatus::Fasted),
            e(FastType::Ramadan, FastStatus::Haid),
            e(FastType::Ramadan, FastStatus::Haid),
            e(FastType::Ramadan, FastStatus::Missed),
        ];
        assert_eq!(qada_puasa(&log), QadaSummary { owed: 3, replaced: 0, remaining: 3 });
    }

    #[test]
    fn qada_fasts_reduce_remaining() {
        let log = [
            e(FastType::Ramadan, FastStatus::Haid),
            e(FastType::Ramadan, FastStatus::Haid),
            e(FastType::Qada, FastStatus::Fasted),
            e(FastType::Qada, FastStatus::Missed), // doesn't count
            e(FastType::Sunnah, FastStatus::Fasted), // doesn't count
        ];
        assert_eq!(qada_puasa(&log), QadaSummary { owed: 2, replaced: 1, remaining: 1 });
    }

    #[test]
    fn remaining_never_negative() {
        let log = [e(FastType::Qada, FastStatus::Fasted)];
        assert_eq!(qada_puasa(&log).remaining, 0);
    }

    #[test]
    fn monday_thursday() {
        let mon = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        assert!(is_mon_thu(mon));
        assert!(!is_mon_thu(mon.succ_opt().unwrap()));
    }
}
