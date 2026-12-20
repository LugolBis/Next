//! The typed value expressions work with.

use chrono::{DateTime, Utc};
use rust_decimal::prelude::*;
use rust_decimal::Decimal;

use crate::time::Timestamps;

/// A typed value handled by expressions. Four types: text, number (exact decimal, so
/// `0.1 + 0.2 == 0.3`), boolean and date/time.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Num(Decimal),
    Bool(bool),
    Time(DateTime<Utc>),
}

impl Value {
    /// The type name, for error messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Text(_) => "texte",
            Value::Num(_) => "nombre",
            Value::Bool(_) => "booléen",
            Value::Time(_) => "date/heure",
        }
    }

    /// Text representation (concatenation, `text(x)`): `3`, `2.5`, `true`,
    /// `2026-11-28T14:03:12.345+01:00`.
    pub fn display(&self) -> String {
        match self {
            Value::Text(value) => value.clone(),
            Value::Num(value) => value.normalize().to_string(),
            Value::Bool(value) => value.to_string(),
            Value::Time(value) => Timestamps::format_default(*value),
        }
    }

    /// *Automatic* typing of a variable's value (always stored as text): a decimal number becomes
    /// [`Value::Num`], `true`/`false` becomes [`Value::Bool`], anything else stays [`Value::Text`].
    /// Dates stay text until an explicit `time(...)`, so an ambiguous integer never becomes a date.
    pub fn from_variable(raw: &str) -> Self {
        let trimmed = raw.trim();
        if let Some(number) = parse_decimal(trimmed) {
            return Value::Num(number);
        }
        if trimmed.eq_ignore_ascii_case("true") {
            return Value::Bool(true);
        }
        if trimmed.eq_ignore_ascii_case("false") {
            return Value::Bool(false);
        }
        Value::Text(raw.to_string())
    }

    /// Convenience constructor from an integer.
    pub fn int(value: i64) -> Self {
        Value::Num(Decimal::from(value))
    }
}

/// Parses a decimal the way Kotlin's `toBigDecimalOrNull` does: plain or scientific notation, no
/// trailing junk, and no bare sign.
pub fn parse_decimal(text: &str) -> Option<Decimal> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    // `Decimal::from_str` accepts `1_000` and other shapes Kotlin rejects: require digits only.
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
    {
        return None;
    }
    Decimal::from_str(trimmed)
        .ok()
        .or_else(|| Decimal::from_scientific(trimmed).ok())
}
