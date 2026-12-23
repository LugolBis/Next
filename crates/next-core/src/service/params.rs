//! Parameter schema and the already-resolved values handed to a service.

use std::collections::BTreeMap;

use super::errors::{NextError, NextResult};

/// Supported parameter types. Values live as text in the JSON and are checked before `execute` runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParamType {
    #[default]
    String,
    Int,
    Decimal,
    Boolean,
}

impl ParamType {
    /// The type name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            ParamType::String => "texte",
            ParamType::Int => "entier",
            ParamType::Decimal => "décimal",
            ParamType::Boolean => "booléen",
        }
    }

    /// True if `value` (after variable resolution) converts to this type.
    pub fn accepts(self, value: &str) -> bool {
        let trimmed = value.trim();
        match self {
            ParamType::String => true,
            ParamType::Int => trimmed.parse::<i64>().is_ok(),
            ParamType::Decimal => trimmed.parse::<f64>().is_ok(),
            ParamType::Boolean => trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("false"),
        }
    }
}

/// One named input: the "schema" the editor renders as a form field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamSpec {
    pub name: String,
    pub param_type: ParamType,
    pub required: bool,
    pub default_value: Option<String>,
    pub description: String,
    /// True if the parameter holds a list of variable *names* (e.g. `["$T0", "$T_DETECT"]`) rather
    /// than values: the engine substitutes nothing (the service reads the variables itself from the
    /// execution context) and the validator checks that each name is defined.
    pub variable_list: bool,
    /// True if the parameter is an *expression* (e.g. `$I >= 5 && time($T1) - time($T0) < 3000`): never
    /// substituted textually, since a value holding quotes or operators would break the parse, or even
    /// let code be injected; the service binds the `$NAME`s to the context itself. The validator parses
    /// the syntax and checks that the variables it mentions exist.
    pub expression: bool,
    /// True if the parameter is a *comma-separated list of expressions* (e.g. `1, 10` or `"a", "b"`):
    /// same rules as [`ParamSpec::expression`], but a comma separates values instead of being an error.
    pub expression_list: bool,
    /// Allowed values; a non-empty list becomes a dropdown in the editor. Checked at run time and, as
    /// long as the value holds no `$variable`, by static validation too.
    pub choices: Vec<String>,
}

impl ParamSpec {
    /// A required parameter of type [`ParamType::String`].
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            param_type: ParamType::String,
            required: true,
            default_value: None,
            description: description.into(),
            variable_list: false,
            expression: false,
            expression_list: false,
            choices: Vec::new(),
        }
    }

    pub fn of_type(mut self, param_type: ParamType) -> Self {
        self.param_type = param_type;
        self
    }

    /// Makes the parameter optional, with no default: the service reads it with `string_opt`.
    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    /// Makes the parameter optional and gives it a default the engine applies before `execute`.
    pub fn defaulting(mut self, value: impl Into<String>) -> Self {
        self.required = false;
        self.default_value = Some(value.into());
        self
    }

    /// Keeps the parameter required but gives it a default the editor pre-fills.
    pub fn required_default(mut self, value: impl Into<String>) -> Self {
        self.required = true;
        self.default_value = Some(value.into());
        self
    }

    pub fn as_variable_list(mut self) -> Self {
        self.variable_list = true;
        self
    }

    pub fn as_expression(mut self) -> Self {
        self.expression = true;
        self
    }

    pub fn as_expression_list(mut self) -> Self {
        self.expression_list = true;
        self
    }

    pub fn with_choices<I, S>(mut self, choices: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.choices = choices.into_iter().map(Into::into).collect();
        self
    }

    /// True if the engine passes the value through untouched (no `$VAR` substitution): the service
    /// reads it itself.
    pub fn verbatim(&self) -> bool {
        self.variable_list || self.expression || self.expression_list
    }
}

/// A named slot where a "block" service (e.g. `loop`) hosts nested steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotSpec {
    pub name: String,
    /// Label shown in the editor above the steps of this slot.
    pub label: String,
    pub description: String,
    /// Identifiers of the only services allowed here (e.g. `match` only accepts `case` in "Cases");
    /// `None` = any standalone service.
    pub accepts: Option<Vec<String>>,
}

impl SlotSpec {
    pub fn new(name: impl Into<String>, label: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            description: description.into(),
            accepts: None,
        }
    }

    /// Restricts the slot to the listed service identifiers.
    pub fn accepting<I, S>(mut self, services: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.accepts = Some(services.into_iter().map(Into::into).collect());
        self
    }
}

/// Parameters *already resolved* by the engine: variables substituted, defaults applied, types
/// checked. The typed accessors return [`NextError::InvalidParameter`] on a problem.
#[derive(Debug, Clone, Default)]
pub struct ServiceParams {
    values: BTreeMap<String, String>,
}

impl ServiceParams {
    pub fn new(values: BTreeMap<String, String>) -> Self {
        Self { values }
    }

    /// Builds params straight from pairs, for tests and for calling a service by hand.
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self {
            values: pairs.into_iter().map(|(k, v)| (k.into(), v.into())).collect(),
        }
    }

    /// The raw values, as the engine resolved them. Lets a test see exactly what a service was handed.
    pub fn values(&self) -> &BTreeMap<String, String> {
        &self.values
    }

    pub fn string(&self, name: &str) -> NextResult<&str> {
        self.values
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| NextError::invalid_parameter(name, "valeur manquante"))
    }

    /// Value of an optional parameter with no default (`None` when it is not filled in).
    pub fn string_opt(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// Value of an optional parameter, ignoring blanks.
    pub fn non_blank(&self, name: &str) -> Option<&str> {
        self.string_opt(name).map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn int(&self, name: &str) -> NextResult<i64> {
        self.string(name)?
            .trim()
            .parse()
            .map_err(|_| NextError::invalid_parameter(name, "entier attendu"))
    }

    pub fn int_opt(&self, name: &str) -> NextResult<Option<i64>> {
        match self.values.get(name) {
            None => Ok(None),
            Some(raw) => raw
                .trim()
                .parse()
                .map(Some)
                .map_err(|_| NextError::invalid_parameter(name, "entier attendu")),
        }
    }

    pub fn double(&self, name: &str) -> NextResult<f64> {
        self.string(name)?
            .trim()
            .parse()
            .map_err(|_| NextError::invalid_parameter(name, "nombre attendu"))
    }

    pub fn boolean(&self, name: &str) -> NextResult<bool> {
        let raw = self.string(name)?.trim();
        if raw.eq_ignore_ascii_case("true") {
            Ok(true)
        } else if raw.eq_ignore_ascii_case("false") {
            Ok(false)
        } else {
            Err(NextError::invalid_parameter(name, "« true » ou « false » attendu"))
        }
    }
}
