//! Substituting `$NAME` in a parameter.
//!
//! Ported from `VariableResolverTest.kt`.

use std::collections::BTreeMap;

use next_core::engine::VariableResolver;
use next_core::service::NextError;

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn resolve(text: &str, pairs: &[(&str, &str)]) -> String {
    VariableResolver::resolve(text, &vars(pairs)).expect(text)
}

#[test]
fn the_plain_syntax_is_substituted() {
    assert_eq!(resolve("say $WORD", &[("WORD", "hello")]), "say hello");
}

#[test]
fn the_braced_syntax_works_next_to_text() {
    assert_eq!(resolve("${WORD}s", &[("WORD", "hello")]), "hellos");
}

#[test]
fn several_variables_are_substituted() {
    assert_eq!(resolve("$WORD x$N", &[("WORD", "hello"), ("N", "3")]), "hello x3");
}

#[test]
fn a_doubled_dollar_is_a_literal_one() {
    assert_eq!(resolve("$$WORD", &[("WORD", "hello")]), "$WORD");
}

#[test]
fn a_lone_dollar_or_one_before_a_digit_stays_put() {
    assert_eq!(resolve("prix: $5 et $", &[("WORD", "hello")]), "prix: $5 et $");
}

#[test]
fn an_unknown_variable_is_named_in_the_error() {
    match VariableResolver::resolve("$MISSING", &vars(&[("WORD", "hello")])) {
        Err(NextError::UnresolvedVariable(name)) => assert_eq!(name, "MISSING"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn substitution_is_not_recursive() {
    assert_eq!(resolve("$A", &[("A", "$N"), ("N", "3")]), "$N");
}

#[test]
fn the_referenced_variables_are_listed() {
    let names: Vec<String> = VariableResolver::referenced_variables("$WORD ${N} $$IGNORE $5")
        .into_iter()
        .collect();
    assert_eq!(names, vec!["N".to_string(), "WORD".to_string()]);
}
