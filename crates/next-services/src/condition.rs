//! The `condition` service: evaluates a boolean expression.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::expr::{ExpressionEvaluator, Value};
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams,
};
use next_core::time::Clock;

/// The parameter holding the expression.
pub const EXPRESSION: &str = "expression";

/// Service `condition`: evaluates a boolean expression and returns `true` or `false` as its output.
/// Typically placed in a `loop`'s "Arrêter quand" slot, but usable anywhere (a named output becomes
/// `$OK`; `failIfFalse` stops the activity).
///
/// The expression is *never* substituted textually: the `$NAME`s are bound to the variables at
/// evaluation time, with their type (number, boolean, text). Casts, arithmetic, comparisons and
/// functions: see [`next_core::expr::EXPRESSION_HELP`]. Examples: `$I >= 5`,
/// `time($T1) - time($T0) < 1000`, `now() - time($T0) > seconds(10)`.
pub struct ConditionService {
    evaluator: ExpressionEvaluator,
}

impl ConditionService {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            evaluator: ExpressionEvaluator::with_clock(Box::new(ArcClock(clock))),
        }
    }
}

/// Lets a shared clock be used where an owned one is expected.
pub(crate) struct ArcClock(pub Arc<dyn Clock>);

impl Clock for ArcClock {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.0.now()
    }
}

#[async_trait]
impl NextService for ConditionService {
    fn id(&self) -> &'static str {
        "condition"
    }

    fn display_name(&self) -> &'static str {
        "Condition"
    }

    fn description(&self) -> &'static str {
        "Évalue une expression (comparaisons, calculs, casts) et renvoie true ou false."
    }

    /// Renvoie `true` ou `false`.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new(
                EXPRESSION,
                "Expression booléenne. Ex. $I >= 5  ·  $NOM == \"Alice\"  ·  time($T1) - time($T0) < 1000",
            )
            .as_expression(),
            ParamSpec::new("failIfFalse", "Interrompre l'activity si la condition est fausse")
                .of_type(ParamType::Boolean)
                .defaulting("false"),
        ]
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let text = params.string(EXPRESSION)?.to_string();
        let value = self
            .evaluator
            .evaluate_text(&text, &context.variables)
            .map_err(|e| rewrite_param(e, EXPRESSION))?;
        let Value::Bool(result) = value else {
            return Err(NextError::invalid_parameter(
                EXPRESSION,
                format!(
                    "doit produire vrai ou faux, pas {} (« {} ») — ajoutez une comparaison",
                    value.type_name(),
                    value.display()
                ),
            ));
        };
        if !result && params.boolean("failIfFalse")? {
            return Err(NextError::ConditionNotMet(text));
        }
        Ok(ServiceOutput::value(result.to_string()))
    }
}

/// Points an expression error at the parameter the user actually edited.
pub(crate) fn rewrite_param(error: NextError, param: &str) -> NextError {
    match error {
        NextError::InvalidParameter { detail, .. } => NextError::invalid_parameter(param, detail),
        other => other,
    }
}
