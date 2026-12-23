//! Timestamps: the Europe/Paris default, the formats, and what `parse` accepts.
//!
//! Ported from `TimestampsTest.kt`.

use chrono::{DateTime, Utc};
use next_core::engine::VariableNameList;
use next_core::service::NextError;
use next_core::time::{TimestampFormat, Timestamps};

fn instant(text: &str) -> DateTime<Utc> {
    text.parse::<DateTime<Utc>>().expect(text)
}

fn winter() -> DateTime<Utc> {
    instant("2026-11-28T13:03:12.345678Z")
}

fn summer() -> DateTime<Utc> {
    instant("2026-07-15T10:00:00Z")
}

#[test]
fn iso_in_europe_paris_is_plus_one_in_winter_and_plus_two_in_summer() {
    assert_eq!(Timestamps::format_default(winter()), "2026-11-28T14:03:12.345+01:00");
    assert_eq!(Timestamps::format_default(summer()), "2026-07-15T12:00:00.000+02:00");
}

#[test]
fn iso_in_utc_ends_with_z() {
    let utc = Timestamps::parse_zone("UTC").expect("zone");
    assert_eq!(
        Timestamps::format(winter(), TimestampFormat::Iso, utc),
        "2026-11-28T13:03:12.345Z"
    );
}

#[test]
fn epoch_millis_truncates_to_the_millisecond() {
    assert_eq!(
        Timestamps::format(winter(), TimestampFormat::EpochMillis, chrono_tz::Europe::Paris),
        "1795870992345"
    );
}

#[test]
fn iso_and_epoch_both_round_trip() {
    let expected = instant("2026-11-28T13:03:12.345Z");
    assert_eq!(Timestamps::parse(&Timestamps::format_default(winter())), Some(expected));
    assert_eq!(
        Timestamps::parse(&Timestamps::format(
            winter(),
            TimestampFormat::EpochMillis,
            chrono_tz::Europe::Paris
        )),
        Some(expected)
    );
}

#[test]
fn parse_accepts_z_an_offset_and_a_bracketed_zone() {
    assert!(Timestamps::parse("2026-11-28T13:03:12Z").is_some());
    assert!(Timestamps::parse("2026-11-28T14:03:12+01:00[Europe/Paris]").is_some());
}

#[test]
fn parse_refuses_what_is_not_a_timestamp() {
    for text in ["3", "12.5", "hello", "", "2026"] {
        assert_eq!(Timestamps::parse(text), None, "« {text} »");
    }
}

#[test]
fn an_invalid_zone_or_format_is_an_invalid_parameter() {
    assert!(matches!(
        Timestamps::parse_zone("Mars/Olympus"),
        Err(NextError::InvalidParameter { .. })
    ));
    assert!(matches!(
        Timestamps::parse_format("xml"),
        Err(NextError::InvalidParameter { .. })
    ));
    assert_eq!(
        Timestamps::parse_format("epoch_millis").expect("format"),
        TimestampFormat::EpochMillis
    );
}

#[test]
fn a_variable_name_list_reads_json_arrays_braces_and_duplicates() {
    assert_eq!(
        VariableNameList::parse("[\"$T0\", \"$T_DETECT\"]"),
        vec!["T0".to_string(), "T_DETECT".to_string()]
    );
    assert_eq!(
        VariableNameList::parse("T0, ${T_DETECT}; $T0 X1"),
        vec!["T0".to_string(), "T_DETECT".to_string(), "X1".to_string()]
    );
    assert!(VariableNameList::parse("  [ ] ").is_empty());
}
