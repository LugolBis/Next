//! The `set` service: computes an expression into a global variable.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::engine::VariableResolver;
use next_core::expr::ExpressionEvaluator;
use next_core::model::ServiceCall;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams, StepCheck,
};
use next_core::time::Clock;

use crate::condition::{rewrite_param, ArcClock};

pub const VARIABLE: &str = "variable";
pub const EXPRESSION: &str = "expression";

/// Service `set`: computes an **expression** and puts the result into a **global variable** (created
/// when it does not exist, overwritten otherwise). It is the same language as the `condition` service,
/// but the result need not be a boolean: a number, a text, true/false or a date.
///
/// Examples (`variable` = `expression`):
///  - `N` = `$N + 1` (a counter); `TOTAL` = `$TOTAL + (time($T1) - time($T0))` (accumulated durations);
///  - `NOM` = `upper(trim($NOM))`; `ANSWER` = `$SCORE >= 10 && $TRIES < 3` (a boolean);
///  - `LIMITE` = `now() + seconds(30)` (a date).
///
/// The expression is *never* substituted textually: the `$NAME`s are bound to the variables with their
/// type, as in `condition`. The variable is written only when the evaluation succeeds in full: an error
/// leaves it alone.
///
/// Several operations mean several `set` steps, run in order (the second sees the first's result).
///
/// Output: the computed value, so it also works with "Stocker la sortie dans la variable".
pub struct SetService {
    evaluator: ExpressionEvaluator,
}

impl SetService {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            evaluator: ExpressionEvaluator::with_clock(Box::new(ArcClock(clock))),
        }
    }
}

fn name_error(name: &str) -> String {
    format!(
        "Nom de variable invalide : « {name} » (lettres, chiffres et _, sans commencer par un chiffre, sans « $ »)."
    )
}

#[async_trait]
impl NextService for SetService {
    fn id(&self) -> &'static str {
        "set"
    }

    fn display_name(&self) -> &'static str {
        "Set"
    }

    fn description(&self) -> &'static str {
        "Calcule une expression (calculs, texte, casts, dates) et la stocke dans une variable globale."
    }

    /// Renvoie la valeur calculée.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new(
                VARIABLE,
                "Nom de la variable à définir ou écraser, sans « $ ». Ex. TOTAL",
            ),
            ParamSpec::new(
                EXPRESSION,
                "Valeur calculée. Ex. $N + 1  ·  upper($NOM)  ·  time($T1) - time($T0)  ·  \"Bonjour \" + $NOM",
            )
            .as_expression(),
        ]
    }

    fn defined_variables(&self, call: &ServiceCall) -> BTreeSet<String> {
        call.param(VARIABLE)
            .map(str::trim)
            .filter(|name| VariableResolver::is_valid_name(name))
            .map(|name| BTreeSet::from([name.to_string()]))
            .unwrap_or_default()
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        let name = call.params.get(VARIABLE).map(|v| v.trim()).unwrap_or("");
        if !name.is_empty() && !VariableResolver::is_valid_name(name) {
            vec![StepCheck::error(name_error(name))]
        } else {
            Vec::new()
        }
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let name = params.string(VARIABLE)?.trim().to_string();
        if !VariableResolver::is_valid_name(&name) {
            return Err(NextError::invalid_parameter(VARIABLE, name_error(&name)));
        }
        let text = params.string(EXPRESSION)?;
        let value = self
            .evaluator
            .evaluate_text(text, &context.variables)
            .map_err(|e| rewrite_param(e, EXPRESSION))?
            .display();
        Ok(ServiceOutput::value(value.clone()).defining(name, value))
    }
}
