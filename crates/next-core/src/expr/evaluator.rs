//! Evaluates an expression against the variables of a run.
//!
//! **Typing.** A variable is stored as text; on read it is typed automatically (`"5"` becomes a number,
//! `"true"` a boolean, anything else text: see [`Value::from_variable`]). Literals are typed by their
//! syntax. The *explicit casts* `number() int() text() bool() time()` convert in every direction.
//!
//! **Implicit conversions** (only when the other operand calls for it): numeric text becomes a number in
//! arithmetic and comparison, `"true"`/`"false"` become a boolean in logic, a number or a text becomes a
//! date/time when facing a date.
//!
//! **Operators by type**
//! - number: `+ - * / %` and comparisons; dividing by zero is an error;
//! - text: `+` concatenates; comparisons use code-point order, case sensitive;
//! - boolean: `&& || !`, `==`, `!=`;
//! - date/time: `date - date` is a duration in ms; `date ± number` shifts the date by N ms; comparisons.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::{DateTime, TimeZone, Utc};
use regex::Regex;
use rust_decimal::prelude::*;
use rust_decimal::{Decimal, RoundingStrategy};

use super::parser::{BinaryOp, Expr, ExpressionParser, UnaryOp};
use super::value::{parse_decimal, Value};
use crate::service::{NextError, NextResult};
use crate::time::{Clock, SystemClock, Timestamps};

/// Evaluates expressions. The clock is injectable so `now()` is testable.
pub struct ExpressionEvaluator {
    clock: Box<dyn Clock>,
}

impl Default for ExpressionEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpressionEvaluator {
    /// An evaluator on the system clock.
    pub fn new() -> Self {
        Self {
            clock: Box::new(SystemClock),
        }
    }

    /// An evaluator on a custom clock (tests pin `now()`).
    pub fn with_clock(clock: Box<dyn Clock>) -> Self {
        Self { clock }
    }

    /// Parses `text` and evaluates it. A syntax error becomes
    /// [`NextError::InvalidParameter`] on the `expression` parameter.
    pub fn evaluate_text(&self, text: &str, variables: &BTreeMap<String, String>) -> NextResult<Value> {
        let expr = ExpressionParser::parse(text)
            .map_err(|e| NextError::invalid_parameter("expression", e.to_string()))?;
        self.evaluate(&expr, variables)
    }

    /// Evaluates an already parsed expression.
    pub fn evaluate(&self, expr: &Expr, variables: &BTreeMap<String, String>) -> NextResult<Value> {
        match expr {
            Expr::Lit(value) => Ok(value.clone()),
            Expr::Var(name) => variables
                .get(name)
                .map(|raw| Value::from_variable(raw))
                .ok_or_else(|| NextError::UnresolvedVariable(name.clone())),
            Expr::Unary { op, operand } => {
                let value = self.evaluate(operand, variables)?;
                match op {
                    UnaryOp::Not => Ok(Value::Bool(!implicit_bool(&value, "!")?)),
                    UnaryOp::Negate => Ok(Value::Num(-implicit_num(&value, "-")?)),
                }
            }
            Expr::Binary { op, left, right } => self.binary(*op, left, right, variables),
            Expr::Call { name, args, .. } => self.call(name, args, variables),
        }
    }

    fn binary(
        &self,
        op: BinaryOp,
        left: &Expr,
        right: &Expr,
        vars: &BTreeMap<String, String>,
    ) -> NextResult<Value> {
        // Short-circuit: the right-hand side is evaluated only when needed, errors included.
        if op == BinaryOp::And {
            let l = implicit_bool(&self.evaluate(left, vars)?, "&&")?;
            return Ok(Value::Bool(l && implicit_bool(&self.evaluate(right, vars)?, "&&")?));
        }
        if op == BinaryOp::Or {
            let l = implicit_bool(&self.evaluate(left, vars)?, "||")?;
            return Ok(Value::Bool(l || implicit_bool(&self.evaluate(right, vars)?, "||")?));
        }

        let l = self.evaluate(left, vars)?;
        let r = self.evaluate(right, vars)?;
        match op {
            BinaryOp::Add => add(&l, &r),
            BinaryOp::Subtract => subtract(&l, &r),
            BinaryOp::Multiply => Ok(Value::Num(
                implicit_num(&l, "*")?
                    .checked_mul(implicit_num(&r, "*")?)
                    .ok_or_else(|| fail("Dépassement de capacité numérique"))?,
            )),
            BinaryOp::Divide => {
                let divisor = implicit_num(&r, "/")?;
                if divisor.is_zero() {
                    return Err(fail("Division par zéro"));
                }
                Ok(Value::Num(
                    implicit_num(&l, "/")?
                        .checked_div(divisor)
                        .ok_or_else(|| fail("Dépassement de capacité numérique"))?,
                ))
            }
            BinaryOp::Remainder => {
                let divisor = implicit_num(&r, "%")?;
                if divisor.is_zero() {
                    return Err(fail("Modulo par zéro"));
                }
                Ok(Value::Num(
                    implicit_num(&l, "%")?
                        .checked_rem(divisor)
                        .ok_or_else(|| fail("Dépassement de capacité numérique"))?,
                ))
            }
            BinaryOp::Equal => Ok(Value::Bool(equal(&l, &r))),
            BinaryOp::NotEqual => Ok(Value::Bool(!equal(&l, &r))),
            BinaryOp::Less => Ok(Value::Bool(compare(&l, &r, "<")? == Ordering::Less)),
            BinaryOp::LessOrEqual => Ok(Value::Bool(compare(&l, &r, "<=")? != Ordering::Greater)),
            BinaryOp::Greater => Ok(Value::Bool(compare(&l, &r, ">")? == Ordering::Greater)),
            BinaryOp::GreaterOrEqual => Ok(Value::Bool(compare(&l, &r, ">=")? != Ordering::Less)),
            BinaryOp::And | BinaryOp::Or => unreachable!("handled above"),
        }
    }

    // --------------------------------------------------------------------------------- functions
    fn call(&self, raw_name: &str, args: &[Expr], vars: &BTreeMap<String, String>) -> NextResult<Value> {
        let name = raw_name.to_lowercase();
        let values: Vec<Value> = args
            .iter()
            .map(|arg| self.evaluate(arg, vars))
            .collect::<NextResult<_>>()?;

        let arity = |n: usize| -> NextResult<()> {
            if values.len() != n {
                return Err(fail(format!(
                    "{name}() attend {n} argument(s), reçu {}",
                    values.len()
                )));
            }
            Ok(())
        };
        let at_least = |n: usize| -> NextResult<()> {
            if values.len() < n {
                return Err(fail(format!(
                    "{name}() attend au moins {n} argument(s), reçu {}",
                    values.len()
                )));
            }
            Ok(())
        };
        let num = |i: usize| implicit_num(&values[i], &format!("{name}()"));
        let text = |i: usize| values[i].display();

        match name.as_str() {
            // casts
            "number" => {
                arity(1)?;
                Ok(Value::Num(cast_num(&values[0])?))
            }
            "int" => {
                arity(1)?;
                Ok(Value::Num(
                    cast_num(&values[0])?.round_dp_with_strategy(0, RoundingStrategy::ToZero),
                ))
            }
            "text" | "string" => {
                arity(1)?;
                Ok(Value::Text(values[0].display()))
            }
            "bool" | "boolean" => {
                arity(1)?;
                Ok(Value::Bool(cast_bool(&values[0])?))
            }
            "time" | "date" => {
                arity(1)?;
                Ok(Value::Time(to_time(&values[0], "time()")?))
            }
            // time
            "now" => {
                arity(0)?;
                Ok(Value::Time(self.clock.now()))
            }
            "seconds" => {
                arity(1)?;
                Ok(Value::Num(num(0)? * Decimal::from(1_000)))
            }
            "minutes" => {
                arity(1)?;
                Ok(Value::Num(num(0)? * Decimal::from(60_000)))
            }
            // text
            "len" | "length" => {
                arity(1)?;
                Ok(Value::Num(Decimal::from(text(0).chars().count())))
            }
            "lower" => {
                arity(1)?;
                Ok(Value::Text(text(0).to_lowercase()))
            }
            "upper" => {
                arity(1)?;
                Ok(Value::Text(text(0).to_uppercase()))
            }
            "trim" => {
                arity(1)?;
                Ok(Value::Text(text(0).trim().to_string()))
            }
            "contains" => {
                arity(2)?;
                Ok(Value::Bool(text(0).contains(&text(1))))
            }
            "startswith" => {
                arity(2)?;
                Ok(Value::Bool(text(0).starts_with(&text(1))))
            }
            "endswith" => {
                arity(2)?;
                Ok(Value::Bool(text(0).ends_with(&text(1))))
            }
            "matches" => {
                arity(2)?;
                Ok(Value::Bool(full_match(&text(0), &text(1))?))
            }
            // numbers
            "abs" => {
                arity(1)?;
                Ok(Value::Num(num(0)?.abs()))
            }
            "floor" => {
                arity(1)?;
                Ok(Value::Num(num(0)?.floor()))
            }
            "ceil" => {
                arity(1)?;
                Ok(Value::Num(num(0)?.ceil()))
            }
            "round" => {
                if values.is_empty() || values.len() > 2 {
                    return Err(fail("round() attend 1 ou 2 arguments"));
                }
                let scale = if values.len() == 2 {
                    num(1)?.to_u32().ok_or_else(|| fail("round() : nombre de décimales invalide"))?
                } else {
                    0
                };
                Ok(Value::Num(
                    num(0)?.round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero),
                ))
            }
            "min" => {
                at_least(1)?;
                let mut best = num(0)?;
                for i in 1..values.len() {
                    best = best.min(num(i)?);
                }
                Ok(Value::Num(best))
            }
            "max" => {
                at_least(1)?;
                let mut best = num(0)?;
                for i in 1..values.len() {
                    best = best.max(num(i)?);
                }
                Ok(Value::Num(best))
            }
            _ => Err(fail(format!("Fonction inconnue : {raw_name}()"))),
        }
    }
}

// ------------------------------------------------------------------------------------- operators

fn add(l: &Value, r: &Value) -> NextResult<Value> {
    match (l, r) {
        (Value::Time(time), Value::Num(ms)) => Ok(Value::Time(shift(*time, *ms)?)),
        (Value::Num(ms), Value::Time(time)) => Ok(Value::Time(shift(*time, *ms)?)),
        (Value::Num(a), Value::Num(b)) => Ok(Value::Num(
            a.checked_add(*b).ok_or_else(|| fail("Dépassement de capacité numérique"))?,
        )),
        (Value::Text(_), _) | (_, Value::Text(_)) => Ok(Value::Text(l.display() + &r.display())),
        _ => Err(fail(format!(
            "« + » impossible entre {} et {}",
            l.type_name(),
            r.type_name()
        ))),
    }
}

fn subtract(l: &Value, r: &Value) -> NextResult<Value> {
    match (l, r) {
        (Value::Time(a), Value::Time(b)) => Ok(Value::Num(Decimal::from(
            a.timestamp_millis() - b.timestamp_millis(),
        ))),
        (Value::Time(time), Value::Num(ms)) => Ok(Value::Time(shift(*time, -*ms)?)),
        _ => Ok(Value::Num(
            implicit_num(l, "-")?
                .checked_sub(implicit_num(r, "-")?)
                .ok_or_else(|| fail("Dépassement de capacité numérique"))?,
        )),
    }
}

/// Shifts an instant by a number of milliseconds, refusing a value no instant can hold.
fn shift(time: DateTime<Utc>, millis: Decimal) -> NextResult<DateTime<Utc>> {
    let delta = millis
        .trunc()
        .to_i64()
        .ok_or_else(|| fail("Décalage de date hors limites"))?;
    time.timestamp_millis()
        .checked_add(delta)
        .and_then(|millis| Utc.timestamp_millis_opt(millis).single())
        .ok_or_else(|| fail("Décalage de date hors limites"))
}

/// Forgiving equality: incompatible types are simply "different", never an error.
fn equal(l: &Value, r: &Value) -> bool {
    match (l, r) {
        (Value::Time(_), _) | (_, Value::Time(_)) => match (try_time(l), try_time(r)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        },
        (Value::Num(a), Value::Num(b)) => a == b,
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Num(a), Value::Text(b)) | (Value::Text(b), Value::Num(a)) => {
            parse_decimal(b).map(|parsed| parsed == *a).unwrap_or(false)
        }
        (Value::Bool(a), Value::Text(b)) | (Value::Text(b), Value::Bool(a)) => bool_or_none(b) == Some(*a),
        _ => false,
    }
}

fn compare(l: &Value, r: &Value, op: &str) -> NextResult<Ordering> {
    match (l, r) {
        (Value::Time(_), _) | (_, Value::Time(_)) => Ok(to_time(l, op)?.cmp(&to_time(r, op)?)),
        (Value::Num(a), Value::Num(b)) => Ok(a.cmp(b)),
        (Value::Text(a), Value::Text(b)) => Ok(a.cmp(b)),
        (Value::Num(_), _) | (_, Value::Num(_)) => Ok(implicit_num(l, op)?.cmp(&implicit_num(r, op)?)),
        _ => Err(fail(format!(
            "« {op} » impossible entre {} et {}",
            l.type_name(),
            r.type_name()
        ))),
    }
}

// ----------------------------------------------------------------------------------- conversions

fn implicit_num(value: &Value, op: &str) -> NextResult<Decimal> {
    match value {
        Value::Num(number) => Ok(*number),
        Value::Text(text) => parse_decimal(text).ok_or_else(|| {
            fail(format!(
                "« {op} » attend un nombre, pas le texte « {text} » (utilisez number(...) pour convertir)"
            ))
        }),
        other => Err(fail(format!(
            "« {op} » attend un nombre, pas {} (utilisez number(...) pour convertir)",
            other.type_name()
        ))),
    }
}

fn implicit_bool(value: &Value, op: &str) -> NextResult<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        Value::Text(text) => bool_or_none(text).ok_or_else(|| {
            fail(format!(
                "« {op} » attend un booléen, pas le texte « {text} » (utilisez bool(...) pour convertir)"
            ))
        }),
        other => Err(fail(format!(
            "« {op} » attend un booléen, pas {} (utilisez bool(...) pour convertir)",
            other.type_name()
        ))),
    }
}

fn bool_or_none(text: &str) -> Option<bool> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        Some(true)
    } else if trimmed.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn try_time(value: &Value) -> Option<DateTime<Utc>> {
    match value {
        Value::Time(time) => Some(*time),
        Value::Num(millis) => millis
            .trunc()
            .to_i64()
            .and_then(|millis| Utc.timestamp_millis_opt(millis).single()),
        Value::Text(text) => Timestamps::parse(text),
        Value::Bool(_) => None,
    }
}

fn to_time(value: &Value, what: &str) -> NextResult<DateTime<Utc>> {
    try_time(value).ok_or_else(|| {
        fail(format!(
            "« {what} » : {} « {} » n'est pas une date/heure (ISO-8601 ou epoch en ms)",
            value.type_name(),
            value.display()
        ))
    })
}

fn cast_num(value: &Value) -> NextResult<Decimal> {
    match value {
        Value::Num(number) => Ok(*number),
        Value::Text(text) => {
            parse_decimal(text).ok_or_else(|| fail(format!("number() : « {text} » n'est pas un nombre")))
        }
        Value::Bool(flag) => Ok(if *flag { Decimal::ONE } else { Decimal::ZERO }),
        Value::Time(time) => Ok(Decimal::from(time.timestamp_millis())),
    }
}

fn cast_bool(value: &Value) -> NextResult<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        Value::Num(number) => Ok(!number.is_zero()),
        Value::Text(text) => match text.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "oui" | "on" => Ok(true),
            "false" | "0" | "no" | "non" | "off" => Ok(false),
            _ => Err(fail(format!(
                "bool() : « {text} » n'est pas un booléen (true/false, 1/0, yes/no)"
            ))),
        },
        Value::Time(_) => Err(fail("bool() : une date/heure ne se convertit pas en booléen")),
    }
}

/// `matches(s, regex)`: the pattern must match the *whole* text, as in Kotlin's `Regex.matches`.
pub(crate) fn full_match(text: &str, pattern: &str) -> NextResult<bool> {
    let anchored = format!("^(?:{pattern})$");
    let regex = Regex::new(&anchored)
        .map_err(|_| fail(format!("matches() : expression régulière invalide « {pattern} »")))?;
    Ok(regex.is_match(text))
}

fn fail(message: impl Into<String>) -> NextError {
    NextError::invalid_parameter("expression", message)
}
