//! Menstrual cycle tracking, Syafi'i fiqh rules (haid / istihadah),
//! and ML cycle forecasting (weighted moving average + OLS linear regression).
//!
//! Pure logic with no I/O so every rule and model can be unit-tested.

use chrono::{Duration, NaiveDate};

/// Under Syafi'i fiqh, maximum duration of haid is 15 days.
/// Bleeding beyond 15 days is considered istihadah.
pub const MAX_HAID_DAYS: i64 = 15;

/// Default cycle length when the user has fewer than 2 cycles logged.
pub const DEFAULT_CYCLE_DAYS: f64 = 28.0;
pub const DEFAULT_PERIOD_DAYS: f64 = 6.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodRecord {
    pub id: i64,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub flow: Option<String>,
    pub mood: Option<String>,
    pub symptoms: Option<String>,
}

impl PeriodRecord {
    /// Inclusive duration in days. If still ongoing, measured up to `today`.
    pub fn duration_days(&self, today: NaiveDate) -> i64 {
        let end = self.end_date.unwrap_or(today);
        (end - self.start_date).num_days().max(0) + 1
    }

    /// True if bleeding has exceeded the 15-day Syafi'i maximum for haid.
    pub fn is_istihadah(&self, today: NaiveDate) -> bool {
        self.duration_days(today) > MAX_HAID_DAYS
    }

    /// True if `date` falls inside this period.
    pub fn covers(&self, date: NaiveDate, today: NaiveDate) -> bool {
        if date < self.start_date {
            return false;
        }
        match self.end_date {
            Some(end) => date <= end,
            None => date <= today,
        }
    }
}

/// Active period status on a given day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivePeriod {
    pub id: i64,
    pub day_number: i64,
    pub is_istihadah: bool,
}

/// Group individual marked dates into consecutive `PeriodRecord` ranges.
/// Consecutive calendar days (gap of 1 day) are merged into a single period.
pub fn group_days(days: &[NaiveDate]) -> Vec<PeriodRecord> {
    if days.is_empty() {
        return vec![];
    }
    let mut sorted = days.to_vec();
    sorted.sort();
    sorted.dedup();

    let mut out = Vec::new();
    let mut start = sorted[0];
    let mut end = sorted[0];

    for &d in &sorted[1..] {
        if d == end + Duration::days(1) {
            end = d;
        } else {
            out.push(PeriodRecord {
                id: out.len() as i64 + 1,
                start_date: start,
                end_date: Some(end),
                flow: None,
                mood: None,
                symptoms: None,
            });
            start = d;
            end = d;
        }
    }
    out.push(PeriodRecord {
        id: out.len() as i64 + 1,
        start_date: start,
        end_date: Some(end),
        flow: None,
        mood: None,
        symptoms: None,
    });
    out.reverse(); // newest first
    out
}

/// Check if there is an active period on `date`.
pub fn active_on(periods: &[PeriodRecord], date: NaiveDate, today: NaiveDate) -> Option<ActivePeriod> {
    periods.iter().find(|p| p.covers(date, today)).map(|p| {
        let day_number = (date - p.start_date).num_days() + 1;
        ActivePeriod {
            id: p.id,
            day_number,
            is_istihadah: day_number > MAX_HAID_DAYS,
        }
    })
}

/// Forecast for the next menstrual cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    pub predicted_start: NaiveDate,
    pub window_start: NaiveDate,
    pub window_end: NaiveDate,
    pub avg_cycle_days: f64,
    pub avg_period_days: f64,
    pub cycles_analyzed: usize,
    pub model_name: &'static str,
    pub confidence: &'static str,
}

/// Predict the next period start date from historical `periods`.
///
/// - 0 periods: returns `None`
/// - 1 period: baseline 28-day cycle
/// - 2–4 cycles: linearly weighted moving average (recent cycles weigh more)
/// - 5+ cycles: OLS linear regression trend blended with weighted moving average
pub fn forecast(periods: &[PeriodRecord]) -> Option<Forecast> {
    if periods.is_empty() {
        return None;
    }

    let mut sorted: Vec<&PeriodRecord> = periods.iter().collect();
    sorted.sort_by_key(|p| p.start_date);
    let latest_start = sorted.last()?.start_date;

    // Average period duration from completed periods (clamped 1..=15 days)
    let durations: Vec<f64> = sorted
        .iter()
        .filter_map(|p| p.end_date.map(|e| ((e - p.start_date).num_days() + 1) as f64))
        .filter(|&d| (1.0..=15.0).contains(&d))
        .collect();
    let avg_period_days = if durations.is_empty() {
        DEFAULT_PERIOD_DAYS
    } else {
        durations.iter().sum::<f64>() / durations.len() as f64
    };

    // Cycle lengths between consecutive start dates (filter extreme outliers <15 or >60 days)
    let lengths: Vec<f64> = sorted
        .windows(2)
        .map(|w| (w[1].start_date - w[0].start_date).num_days() as f64)
        .filter(|&d| (15.0..=60.0).contains(&d))
        .collect();

    if lengths.is_empty() {
        let predicted_start = latest_start + Duration::days(DEFAULT_CYCLE_DAYS as i64);
        return Some(Forecast {
            predicted_start,
            window_start: predicted_start - Duration::days(3),
            window_end: predicted_start + Duration::days(3),
            avg_cycle_days: DEFAULT_CYCLE_DAYS,
            avg_period_days,
            cycles_analyzed: 0,
            model_name: "Baseline (28-day default)",
            confidence: "Low — log 2+ cycles to personalize",
        });
    }

    let (predicted_len, spread, model_name) = if lengths.len() < 4 {
        let wma = weighted_moving_average(&lengths);
        let sd = std_dev(&lengths, wma);
        (wma, sd, "Weighted Moving Average")
    } else {
        let wma = weighted_moving_average(&lengths);
        let (reg_pred, resid_se) = ols_next(&lengths);
        // Blend 60% OLS trend + 40% WMA to stay stable against noisy cycles
        let blended = (0.6 * reg_pred + 0.4 * wma).clamp(20.0, 45.0);
        (blended, resid_se, "OLS Linear Regression + WMA")
    };

    let margin = spread.ceil().clamp(1.0, 5.0) as i64;
    let predicted_start = latest_start + Duration::days(predicted_len.round() as i64);
    let confidence = if lengths.len() >= 4 && margin <= 2 {
        "High"
    } else if lengths.len() >= 2 && margin <= 3 {
        "Medium"
    } else {
        "Low — irregular or few cycles"
    };

    Some(Forecast {
        predicted_start,
        window_start: predicted_start - Duration::days(margin),
        window_end: predicted_start + Duration::days(margin),
        avg_cycle_days: predicted_len,
        avg_period_days,
        cycles_analyzed: lengths.len(),
        model_name,
        confidence,
    })
}

/// Linearly weighted moving average: weights 1, 2, ..., n (most recent counts most).
fn weighted_moving_average(xs: &[f64]) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for (i, &x) in xs.iter().enumerate() {
        let w = (i + 1) as f64;
        num += w * x;
        den += w;
    }
    num / den
}

fn std_dev(xs: &[f64], mean: f64) -> f64 {
    if xs.len() < 2 {
        return 2.0;
    }
    let var = xs.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / (xs.len() - 1) as f64;
    var.sqrt()
}

/// Ordinary Least Squares linear regression on index 0..n -> predict at index n.
/// Returns (prediction, residual standard error).
fn ols_next(ys: &[f64]) -> (f64, f64) {
    let n = ys.len() as f64;
    let mean_x = (n - 1.0) / 2.0;
    let mean_y = ys.iter().sum::<f64>() / n;

    let mut num = 0.0;
    let mut den = 0.0;
    for (i, &y) in ys.iter().enumerate() {
        let dx = i as f64 - mean_x;
        num += dx * (y - mean_y);
        den += dx * dx;
    }
    let slope = if den > 0.0 { num / den } else { 0.0 };
    let intercept = mean_y - slope * mean_x;

    let pred = intercept + slope * n;
    let rss: f64 = ys
        .iter()
        .enumerate()
        .map(|(i, &y)| (y - (intercept + slope * i as f64)).powi(2))
        .sum();
    let se = if ys.len() > 2 {
        (rss / (ys.len() - 2) as f64).sqrt()
    } else {
        2.0
    };
    (pred, se)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn rec(id: i64, start: NaiveDate, end: Option<NaiveDate>) -> PeriodRecord {
        PeriodRecord { id, start_date: start, end_date: end, flow: None, mood: None, symptoms: None }
    }

    #[test]
    fn empty_returns_none() {
        assert!(forecast(&[]).is_none());
    }

    #[test]
    fn single_period_uses_28_day_baseline() {
        let f = forecast(&[rec(1, d(2026, 11, 1), Some(d(2026, 11, 6)))]).unwrap();
        assert_eq!(f.predicted_start, d(2026, 11, 29));
        assert_eq!(f.avg_period_days, 6.0);
        assert_eq!(f.cycles_analyzed, 0);
    }

    #[test]
    fn weighted_moving_average_favors_recent_cycles() {
        // Cycles of 26, 30, 32 days -> WMA = (1*26 + 2*30 + 3*32)/6 = 30.33 -> rounds to 30
        let periods = [
            rec(1, d(2026, 8, 1), Some(d(2026, 8, 5))),
            rec(2, d(2026, 8, 27), Some(d(2026, 8, 31))),
            rec(3, d(2026, 9, 26), Some(d(2026, 9, 30))),
            rec(4, d(2026, 10, 28), Some(d(2026, 11, 1))),
        ];
        let f = forecast(&periods).unwrap();
        assert_eq!(f.model_name, "Weighted Moving Average");
        assert_eq!(f.cycles_analyzed, 3);
        assert_eq!(f.predicted_start, d(2026, 10, 28) + Duration::days(30));
    }

    #[test]
    fn five_periods_uses_ols_regression() {
        // Regular 29-day cycles
        let starts = [
            d(2026, 6, 1),
            d(2026, 6, 30),
            d(2026, 7, 29),
            d(2026, 8, 27),
            d(2026, 9, 25),
        ];
        let periods: Vec<_> = starts
            .iter()
            .enumerate()
            .map(|(i, &s)| rec(i as i64 + 1, s, Some(s + Duration::days(5))))
            .collect();
        let f = forecast(&periods).unwrap();
        assert_eq!(f.model_name, "OLS Linear Regression + WMA");
        assert_eq!(f.predicted_start, d(2026, 10, 24));
        assert_eq!(f.confidence, "High");
    }

    #[test]
    fn istihadah_detected_after_15_days() {
        let p = rec(1, d(2026, 12, 1), None);
        assert!(!p.is_istihadah(d(2026, 12, 15))); // day 15 = still haid
        assert!(p.is_istihadah(d(2026, 12, 16)));  // day 16 = istihadah
    }

    #[test]
    fn active_period_detection() {
        let periods = [rec(1, d(2026, 12, 25), None)];
        let a = active_on(&periods, d(2026, 12, 30), d(2026, 12, 30)).unwrap();
        assert_eq!(a.day_number, 6);
        assert!(!a.is_istihadah);
    }

    #[test]
    fn group_days_merges_consecutive_dates() {
        let days = [
            d(2026, 11, 1),
            d(2026, 11, 2),
            d(2026, 11, 3),
            d(2026, 12, 1),
            d(2026, 12, 2),
        ];
        let grouped = group_days(&days);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].start_date, d(2026, 12, 1));
        assert_eq!(grouped[0].end_date, Some(d(2026, 12, 2)));
        assert_eq!(grouped[1].start_date, d(2026, 11, 1));
        assert_eq!(grouped[1].end_date, Some(d(2026, 11, 3)));
    }
}
