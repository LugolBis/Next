//! Formatting and reading of the timestamps services exchange (`clock`, `listener`, `bi`...).
//!
//! Every instant is truncated to the millisecond so values compare across formats.

use chrono::{DateTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::service::{NextError, NextResult, ParamSpec, ParamType, ServiceParams};

/// The default "European time" zone (CET/CEST; the summer/winter switch comes from the bundled tzdata).
pub const PARIS: Tz = chrono_tz::Europe::Paris;

/// The smallest digit count for an integer to read as epoch millis (which means 2001 or later).
const EPOCH_MILLIS_MIN_DIGITS: usize = 12;

/// The output format of a timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimestampFormat {
    /// `2026-11-28T14:03:12.345+01:00` (ISO-8601, milliseconds, explicit offset).
    #[default]
    Iso,
    /// Milliseconds since 1970-01-01T00:00:00Z, e.g. `1795957392345`.
    EpochMillis,
}

impl TimestampFormat {
    /// The name stored in the JSON and shown in the editor.
    pub fn name(self) -> &'static str {
        match self {
            TimestampFormat::Iso => "ISO",
            TimestampFormat::EpochMillis => "EPOCH_MILLIS",
        }
    }

    pub const ALL: [TimestampFormat; 2] = [TimestampFormat::Iso, TimestampFormat::EpochMillis];
}

/// Formats and reads the timestamps services exchange.
pub struct Timestamps;

impl Timestamps {
    /// The parameters shared by every service that produces a timestamp (`clock`, `listener`).
    pub fn output_params() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new(
                "format",
                "Format du timestamp : ISO (2026-11-28T14:03:12.345+01:00) ou EPOCH_MILLIS",
            )
            .defaulting("ISO"),
            ParamSpec::new(
                "zone",
                "Fuseau horaire (Europe/Paris, UTC, …) ; sans effet pour EPOCH_MILLIS",
            )
            .defaulting("Europe/Paris"),
        ]
        .into_iter()
        .map(|spec| spec.of_type(ParamType::String))
        .collect()
    }

    /// Formats `instant` as ISO-8601 in Europe/Paris, the default everywhere in Next.
    pub fn format_default(instant: DateTime<Utc>) -> String {
        Self::format(instant, TimestampFormat::Iso, PARIS)
    }

    /// Formats `instant` in the requested format and zone.
    pub fn format(instant: DateTime<Utc>, format: TimestampFormat, zone: Tz) -> String {
        let millis = instant.timestamp_millis();
        match format {
            TimestampFormat::Iso => {
                let local = instant.with_timezone(&zone);
                let text = local.format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string();
                // ISO-8601 writes a zero offset as `Z`, which is also what the app has always produced.
                match text.strip_suffix("+00:00") {
                    Some(without_offset) => format!("{without_offset}Z"),
                    None => text,
                }
            }
            TimestampFormat::EpochMillis => millis.to_string(),
        }
    }

    /// Formats `instant` using a service's already-resolved `format` and `zone` parameters.
    pub fn format_with(instant: DateTime<Utc>, params: &ServiceParams) -> NextResult<String> {
        let format = Self::parse_format(params.string("format")?)?;
        let zone = Self::parse_zone(params.string("zone")?)?;
        Ok(Self::format(instant, format, zone))
    }

    /// Reads a format name, case insensitively.
    pub fn parse_format(text: &str) -> NextResult<TimestampFormat> {
        TimestampFormat::ALL
            .iter()
            .copied()
            .find(|format| format.name().eq_ignore_ascii_case(text.trim()))
            .ok_or_else(|| {
                let names: Vec<&str> = TimestampFormat::ALL.iter().map(|f| f.name()).collect();
                NextError::invalid_parameter(
                    "format",
                    format!("« {text} » inconnu (valeurs : {})", names.join(", ")),
                )
            })
    }

    /// Reads an IANA time zone name (`Europe/Paris`, `UTC`...).
    pub fn parse_zone(text: &str) -> NextResult<Tz> {
        text.trim().parse::<Tz>().map_err(|_| {
            NextError::invalid_parameter("zone", format!("fuseau « {text} » inconnu (ex. Europe/Paris, UTC)"))
        })
    }

    /// Reads back a timestamp produced by [`Timestamps::format`]: ISO-8601 (with `Z` or an offset) or
    /// epoch millis (12 digits or more). Returns `None` when `text` is not a timestamp.
    pub fn parse(text: &str) -> Option<DateTime<Utc>> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.len() >= EPOCH_MILLIS_MIN_DIGITS && trimmed.chars().all(|c| c.is_ascii_digit()) {
            return trimmed
                .parse::<i64>()
                .ok()
                .and_then(|millis| Utc.timestamp_millis_opt(millis).single());
        }
        if !trimmed.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        DateTime::parse_from_rfc3339(trimmed)
            .ok()
            .map(|parsed| parsed.with_timezone(&Utc))
            .or_else(|| Self::parse_zoned(trimmed))
    }

    /// Reads `2026-11-28T14:03:12.345+01:00[Europe/Paris]`, the zoned shape Java's `ZonedDateTime`
    /// writes, by dropping the trailing zone name.
    fn parse_zoned(text: &str) -> Option<DateTime<Utc>> {
        let base = text.split('[').next()?;
        DateTime::parse_from_rfc3339(base)
            .ok()
            .map(|parsed| parsed.with_timezone(&Utc))
    }
}
