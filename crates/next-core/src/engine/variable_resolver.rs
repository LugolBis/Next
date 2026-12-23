//! Variable substitution inside a text.
//!
//! Syntax:
//!  - `$NAME` or `${NAME}` becomes the variable's value (a name is a letter or `_`, then letters,
//!    digits or `_`);
//!  - `$$` becomes a literal `$` (the escape);
//!  - a `$` followed by anything else (`$5`) stays as it is.
//!
//! Substitution is *not* recursive: a variable's value is inserted as-is.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use regex::{Captures, Regex};

use crate::service::{NextError, NextResult};

/// Substitutes `$NAME` tokens.
pub struct VariableResolver;

fn token_regex() -> &'static Regex {
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    TOKEN.get_or_init(|| {
        Regex::new(r"\$\$|\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").expect("valid regex")
    })
}

fn name_regex() -> &'static Regex {
    static NAME: OnceLock<Regex> = OnceLock::new();
    NAME.get_or_init(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("valid regex"))
}

impl VariableResolver {
    /// True if `name` is a valid variable name: letters, digits and `_`, not starting with a digit.
    pub fn is_valid_name(name: &str) -> bool {
        name_regex().is_match(name)
    }

    /// Replaces every `$NAME` by its value.
    ///
    /// Returns [`NextError::UnresolvedVariable`] when a referenced variable is not in `variables`.
    pub fn resolve(template: &str, variables: &BTreeMap<String, String>) -> NextResult<String> {
        let mut missing: Option<String> = None;
        let resolved = token_regex().replace_all(template, |caps: &Captures| {
            if &caps[0] == "$$" {
                return "$".to_string();
            }
            let name = variable_name(caps);
            match variables.get(&name) {
                Some(value) => value.clone(),
                None => {
                    if missing.is_none() {
                        missing = Some(name);
                    }
                    String::new()
                }
            }
        });
        match missing {
            Some(name) => Err(NextError::UnresolvedVariable(name)),
            None => Ok(resolved.into_owned()),
        }
    }

    /// Names of the variables `template` refers to (used by static validation).
    pub fn referenced_variables(template: &str) -> BTreeSet<String> {
        token_regex()
            .captures_iter(template)
            .filter(|caps| &caps[0] != "$$")
            .map(|caps| variable_name(&caps))
            .collect()
    }
}

fn variable_name(caps: &Captures) -> String {
    caps.get(1)
        .or_else(|| caps.get(2))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}
