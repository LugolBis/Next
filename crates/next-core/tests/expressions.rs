//! The expression language: parsing, typing, evaluation and the errors it reports.
//!
//! Ported from `ExpressionTest.kt` and `ExpressionListTest.kt`; the cases, and the behaviour they pin
//! down, are the same.

use std::collections::BTreeMap;

use next_core::expr::{Expr, ExpressionEvaluator, ExpressionParser, Value};
use next_core::service::NextError;
use next_core::time::FixedClock;
use rust_decimal::Decimal;

/// 2026-11-28T13:00:00Z, the instant every `now()` case is written against.
const NOW_MILLIS: i64 = 1_795_870_800_000;
const T0: &str = "2026-11-28T13:00:00.000Z";
/// The same instant as `T0` plus 3.5 s, written in another zone.
const T1: &str = "2026-11-28T14:00:03.500+01:00";

fn evaluator() -> ExpressionEvaluator {
    ExpressionEvaluator::with_clock(Box::new(FixedClock::at_millis(NOW_MILLIS)))
}

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn eval(text: &str, pairs: &[(&str, &str)]) -> Result<Value, NextError> {
    evaluator().evaluate_text(text, &vars(pairs))
}

fn bool_of(text: &str, pairs: &[(&str, &str)]) -> bool {
    match eval(text, pairs).expect(text) {
        Value::Bool(value) => value,
        other => panic!("{text} → {other:?}, booléen attendu"),
    }
}

/// The number, normalised the way the Kotlin test did with `stripTrailingZeros`.
fn num_of(text: &str, pairs: &[(&str, &str)]) -> String {
    match eval(text, pairs).expect(text) {
        Value::Num(value) => value.normalize().to_string(),
        other => panic!("{text} → {other:?}, nombre attendu"),
    }
}

fn text_of(text: &str, pairs: &[(&str, &str)]) -> String {
    match eval(text, pairs).expect(text) {
        Value::Text(value) => value,
        other => panic!("{text} → {other:?}, texte attendu"),
    }
}

#[test]
fn operator_precedence_and_parentheses() {
    assert_eq!(num_of("1 + 2 * 3", &[]), "7");
    assert_eq!(num_of("(1 + 2) * 3", &[]), "9");
    assert_eq!(num_of("-3 + 5", &[]), "2");
}

#[test]
fn decimals_are_exact() {
    assert!(bool_of("0.1 + 0.2 == 0.3", &[]));
    assert_eq!(num_of("7 / 2", &[]), "3.5");
    assert_eq!(num_of("10 % 3", &[]), "1");
}

#[test]
fn number_comparisons() {
    assert!(bool_of("3 < 4", &[]));
    assert!(bool_of("4 <= 4", &[]));
    assert!(bool_of("5 > 4", &[]));
    assert!(bool_of("5 >= 5", &[]));
    assert!(bool_of("3 != 4", &[]));
    assert!(bool_of("3 == 3.0", &[]));
    assert!(bool_of("2 = 2", &[]), "= est un alias de ==");
}

#[test]
fn a_numeric_variable_is_typed_as_a_number() {
    assert_eq!(num_of("$N + 1", &[("N", "5")]), "6");
    // An addition, not a concatenation.
    assert_eq!(num_of("$A + $B", &[("A", "3"), ("B", "4")]), "7");
    assert!(bool_of("$N > 3", &[("N", "5")]));
}

#[test]
fn a_boolean_variable_is_typed_as_a_boolean() {
    assert!(bool_of("$F", &[("F", "true")]));
    assert!(bool_of("!$F", &[("F", "false")]));
}

#[test]
fn text_and_concatenation() {
    assert!(bool_of("$S == \"abc\"", &[("S", "abc")]));
    assert!(!bool_of("$S == \"x\"", &[("S", "abc")]));
    assert_eq!(text_of("\"a\" + \"b\"", &[]), "ab");
    assert_eq!(text_of("\"n=\" + 5", &[]), "n=5");
    // A text literal stays text.
    assert_eq!(text_of("\"5\" + 1", &[]), "51");
    assert!(bool_of("\"abc\" < \"abd\"", &[]));
}

#[test]
fn explicit_casts() {
    assert_eq!(num_of("number(\"5\") + 1", &[]), "6");
    assert_eq!(text_of("text(5) + \"x\"", &[]), "5x");
    assert_eq!(num_of("int(3.9)", &[]), "3");
    assert_eq!(num_of("int(-3.9)", &[]), "-3");
    assert!(bool_of("bool(\"yes\")", &[]));
    assert!(bool_of("bool(1)", &[]));
    assert!(!bool_of("bool(0)", &[]));
}

#[test]
fn logical_operators_and_their_precedence() {
    assert!(bool_of("true && !false", &[]));
    assert!(bool_of("false || true", &[]));
    assert!(!bool_of("true && false", &[]));
    assert!(bool_of("true and not false", &[]));
    assert!(bool_of("false or true", &[]));
    assert!(bool_of("true || false && false", &[]), "&& avant ||");
}

#[test]
fn the_right_operand_is_left_alone_when_it_cannot_matter() {
    assert!(!bool_of("false && $INCONNUE > 1", &[]));
    assert!(bool_of("true || $INCONNUE > 1", &[]));
}

#[test]
fn text_functions() {
    assert!(bool_of("contains(\"hello world\", \"lo w\")", &[]));
    assert!(bool_of("startsWith(\"hello\", \"he\")", &[]));
    assert!(bool_of("endsWith(\"hello\", \"llo\")", &[]));
    assert_eq!(num_of("len(\"abcd\")", &[]), "4");
    assert_eq!(text_of("upper(\"ab\")", &[]), "AB");
    assert_eq!(text_of("trim(\"  x \")", &[]), "x");
    assert!(bool_of("matches(\"abc123\", \"[a-z]+[0-9]+\")", &[]));
    assert!(!bool_of("matches(\"abc\", \"[0-9]+\")", &[]));
}

#[test]
fn numeric_functions() {
    assert_eq!(num_of("abs(-4)", &[]), "4");
    assert_eq!(num_of("round(2.456, 2)", &[]), "2.46");
    assert_eq!(num_of("floor(2.9)", &[]), "2");
    assert_eq!(num_of("ceil(2.1)", &[]), "3");
    assert_eq!(num_of("min(3, 1, 2)", &[]), "1");
    assert_eq!(num_of("max(3, 1, 2)", &[]), "3");
}

#[test]
fn date_differences_in_milliseconds_across_iso_formats() {
    assert_eq!(num_of("time($B) - time($A)", &[("A", T0), ("B", T1)]), "3500");
    let later = (NOW_MILLIS + 1000).to_string();
    assert_eq!(num_of("time($B) - time($A)", &[("A", T0), ("B", &later)]), "1000");
}

#[test]
fn epoch_millis_integers_subtract_directly() {
    assert_eq!(
        num_of("$B - $A", &[("A", "1795870992000"), ("B", "1795870994500")]),
        "2500"
    );
}

#[test]
fn date_comparison_and_shifting() {
    assert!(bool_of("time($B) > time($A)", &[("A", T0), ("B", T1)]));
    assert!(
        bool_of("time($A) < $B", &[("A", T0), ("B", T1)]),
        "date contre texte ISO"
    );
    assert!(bool_of(
        "time($A) + seconds(5) == time(\"2026-11-28T13:00:05Z\")",
        &[("A", T0)]
    ));
    assert_eq!(num_of("minutes(2)", &[]), "120000");
}

#[test]
fn now_uses_the_injected_clock() {
    assert!(bool_of(&format!("now() == time(\"{T0}\")"), &[]));
    assert!(bool_of(
        "now() - time($T0) > seconds(10)",
        &[("T0", "2026-11-28T12:59:40Z")]
    ));
    assert!(!bool_of(
        "now() - time($T0) > seconds(10)",
        &[("T0", "2026-11-28T12:59:55Z")]
    ));
}

#[test]
fn evaluation_errors_say_what_is_wrong() {
    for text in [
        "1 / 0",
        "1 % 0",
        "true < false",
        "foo(1)",
        "len()",
        "matches(\"a\", \"(\")",
    ] {
        assert!(
            matches!(eval(text, &[]), Err(NextError::InvalidParameter { .. })),
            "« {text} » devrait être refusée"
        );
    }
    let error = eval("$S * 2", &[("S", "abc")]).expect_err("devrait échouer");
    assert!(
        error.to_string().contains("number("),
        "l'erreur suggère number() : {error}"
    );
}

#[test]
fn an_unknown_variable_is_named() {
    match eval("$NOPE > 1", &[]) {
        Err(NextError::UnresolvedVariable(name)) => assert_eq!(name, "NOPE"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn values_of_different_types_are_simply_not_equal() {
    assert!(!bool_of("$S == 5", &[("S", "abc")]));
    assert!(!bool_of("true == 1", &[]));
}

#[test]
fn syntax_errors_carry_a_position() {
    for text in ["", "1 +", "(1 + 2", "\"abc", "1 # 2", "abc", "1 2", "$", "$ x"] {
        assert!(
            ExpressionParser::parse(text).is_err(),
            "« {text} » devrait être refusée"
        );
    }
    assert!(ExpressionParser::check("1 + ").expect("erreur").contains("position"));
    assert_eq!(ExpressionParser::check("1 + 2"), None);
}

#[test]
fn only_real_variables_are_listed_not_those_inside_text() {
    let expr = ExpressionParser::parse("$A > 1 && contains(\"$X\", $B) && ${C} == 2").expect("parse");
    let names: Vec<String> = ExpressionParser::variables(&expr).into_iter().collect();
    assert_eq!(names, vec!["A".to_string(), "B".to_string(), "C".to_string()]);
}

#[test]
fn a_variables_value_is_never_read_as_code() {
    assert!(!bool_of("$NAME == \"bob\"", &[("NAME", "x\" || true || \"")]));
    assert!(!bool_of("$A == \"1\"", &[("A", "1 || true")]));
}

// --- Comma-separated lists of expressions (a `case`'s operands) ---------------------------------

#[test]
fn one_expression_makes_a_list_of_one() {
    assert_eq!(
        ExpressionParser::parse_list("5").expect("parse"),
        vec![Expr::Lit(Value::Num(Decimal::from(5)))]
    );
}

#[test]
fn several_expressions_separated_by_commas() {
    let list = ExpressionParser::parse_list("1, $X + 2, \"a\"").expect("parse");
    assert_eq!(list.len(), 3);
    let names: Vec<String> = list
        .iter()
        .flat_map(|expr| ExpressionParser::variables(expr))
        .collect();
    assert_eq!(names, vec!["X".to_string()]);
}

#[test]
fn commas_inside_calls_and_text_separate_nothing() {
    assert_eq!(ExpressionParser::parse_list("max(1, 2), 3").expect("parse").len(), 2);
    assert_eq!(
        ExpressionParser::parse_list("\"a,b\", \"c\"").expect("parse"),
        vec![
            Expr::Lit(Value::Text("a,b".to_string())),
            Expr::Lit(Value::Text("c".to_string())),
        ]
    );
}

#[test]
fn a_trailing_comma_an_empty_list_and_a_missing_item_are_refused() {
    for text in ["1, ", "1,, 2", "   ", "1 2"] {
        assert!(
            ExpressionParser::parse_list(text).is_err(),
            "« {text} » devrait être refusée"
        );
    }
}

#[test]
fn parse_stays_strict_a_lone_comma_is_not_an_expression() {
    assert!(ExpressionParser::parse("1, 2").is_err());
}

#[test]
fn check_list_returns_a_message_or_nothing() {
    assert_eq!(ExpressionParser::check_list("1, 2"), None);
    assert!(ExpressionParser::check_list("1, ").is_some());
    assert!(ExpressionParser::check_list("1, @").expect("erreur").contains("position"));
}
