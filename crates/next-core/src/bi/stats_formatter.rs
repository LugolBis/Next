//! Text formatting of the results, so the UI only has to display these strings.

use chrono::TimeZone;
use chrono_tz::Tz;

use super::models::Stats;
use crate::time::PARIS;

/// Formats durations, numbers and instants the French way.
pub struct StatsFormatter;

impl StatsFormatter {
    /// `31/12/2026 23:59:01`, or `—` when there is no instant.
    pub fn instant(epoch_millis: Option<i64>) -> String {
        match epoch_millis {
            None => "—".into(),
            Some(millis) => Self::instant_in(millis, PARIS),
        }
    }

    /// The same, in a chosen time zone.
    pub fn instant_in(epoch_millis: i64, zone: Tz) -> String {
        match zone.timestamp_millis_opt(epoch_millis).single() {
            Some(local) => local.format("%d/%m/%Y %H:%M:%S").to_string(),
            None => "—".into(),
        }
    }

    /// `842 ms`, `1,24 s`, `2 min 03 s`, `1 h 05 min`.
    pub fn duration(millis: f64) -> String {
        let sign = if millis < 0.0 { "−" } else { "" };
        let ms = millis.abs();
        let body = if ms < 1_000.0 {
            format!("{} ms", Self::decimals(ms, 0))
        } else if ms < 60_000.0 {
            format!("{} s", Self::decimals(ms / 1_000.0, 2))
        } else if ms < 3_600_000.0 {
            format!(
                "{} min {:02} s",
                (ms / 60_000.0) as i64,
                ((ms % 60_000.0) / 1_000.0) as i64
            )
        } else {
            format!(
                "{} h {:02} min",
                (ms / 3_600_000.0) as i64,
                ((ms % 3_600_000.0) / 60_000.0) as i64
            )
        };
        format!("{sign}{body}")
    }

    /// A plain number with two decimals, French style (`12,34`).
    pub fn number(value: f64) -> String {
        Self::decimals(value, 2)
    }

    /// Rounds to `scale` decimals and writes the decimal separator as a comma, as French locales do.
    fn decimals(value: f64, scale: usize) -> String {
        let text = format!("{value:.scale$}");
        text.replace('.', ",")
    }

    /// A one-line summary, readable aloud (the `dashboard` service's output).
    pub fn one_line(stats: &Stats) -> String {
        let mut parts = vec![format!("{} run(s)", stats.run_count)];
        if let Some(summary) = stats.intervals.summary {
            parts.push(format!("intervalle moyen {}", Self::duration(summary.avg)));
        }
        for delta in &stats.deltas {
            if let Some(summary) = delta.series.summary {
                parts.push(format!("{} moyen {}", delta.spec.label(), Self::duration(summary.avg)));
            }
        }
        parts.join(", ")
    }
}
