//! The `case` service: one branch of a `match`.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::expr::{Expr, ExpressionEvaluator, ExpressionParser, MatchOperator, Value};
use next_core::model::ServiceCall;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams, SlotSpec,
    StepCheck,
};
use next_core::time::Clock;

use crate::condition::ArcClock;
use crate::match_service::SUBJECT_VARIABLE;

pub const OPERATOR: &str = "operator";
pub const OPERANDS: &str = "operands";
pub const NEGATE: &str = "negate";
pub const BREAK_AFTER: &str = "breakAfter";
pub const BODY: &str = "body";

/// The outputs a `case` may return: the protocol between a `case` and its `match`.
pub const SKIPPED: &str = "skipped";
pub const MATCHED: &str = "matched";
pub const BREAK: &str = "break";

/// Service `case`: **one branch** of a [`crate::MatchService`]. It only exists in the "Cases" slot of a
/// `match` (the editor offers it nowhere else); it is a step in its own right so that each case has its
/// own parameters and block, and can be reordered, folded or moved like any other step.
///
/// Parameters:
///  - `operator`: how to compare the `match`'s value (see [`MatchOperator`]);
///  - `operands`: the comparison value(s), **expressions** separated by commas: `5` · `1, 10` ·
///    `"a", "b"` · `$LIMITE` · `$LIMITE * 2`; one for `==`, two for `between`, as many as wanted for
///    `in`, none for `isEmpty`;
///  - `negate`: inverts the test (`in` plus `negate` means "none of these values");
///  - `breakAfter`: `true` (the default) stops after this case, `false` keeps evaluating the next ones.
///
/// Output, read by the `match` and shown on the run screen: [`SKIPPED`] (the test was false, nothing
/// ran), [`MATCHED`] (the body ran, carry on) or [`BREAK`] (the body ran, stop).
pub struct CaseService {
    evaluator: ExpressionEvaluator,
}

impl CaseService {
    /// The identifier, also used by `match` to restrict its "Cases" slot.
    pub const ID: &'static str = "case";

    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            evaluator: ExpressionEvaluator::with_clock(Box::new(ArcClock(clock))),
        }
    }

    /// The operator a `case` step declares (the `==` default when empty), `None` when it is unknown.
    pub fn operator_of(call: &ServiceCall) -> Option<MatchOperator> {
        MatchOperator::from_id(call.param(OPERATOR).unwrap_or(MatchOperator::Equals.id()))
    }
}

#[async_trait]
impl NextService for CaseService {
    fn id(&self) -> &'static str {
        Self::ID
    }

    fn display_name(&self) -> &'static str {
        "Case"
    }

    fn description(&self) -> &'static str {
        "Une branche d'un Match : un test sur la valeur comparée et le bloc à exécuter s'il réussit."
    }

    fn standalone(&self) -> bool {
        false
    }

    /// Le `case` renvoie ce qu'il a fait : `matched`, `break` ou `skipped`.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new(
                OPERATOR,
                "== != < <= > >=  ·  between (a, b)  ·  in (a, b, c…)  ·  contains  ·  startsWith  ·  endsWith  ·  matches (regex)  ·  isEmpty  ·  expression (test libre)",
            )
            .defaulting(MatchOperator::Equals.id())
            .with_choices(MatchOperator::ids()),
            ParamSpec::new(
                OPERANDS,
                "Valeur(s) de comparaison, séparées par des virgules. Ex. 5  ·  1, 10  ·  \"a\", \"b\"  ·  $LIMITE  ·  $A > 3 && $B < 2 (avec « expression »)",
            )
            .optional()
            .as_expression_list(),
            ParamSpec::new(NEGATE, "Inverser le test (NOT)")
                .of_type(ParamType::Boolean)
                .defaulting("false"),
            ParamSpec::new(
                BREAK_AFTER,
                "true : s'arrêter après ce case (else if) · false : continuer d'évaluer les cases suivants",
            )
            .of_type(ParamType::Boolean)
            .defaulting("true"),
        ]
    }

    fn slots(&self) -> Vec<SlotSpec> {
        vec![SlotSpec::new(BODY, "Alors", "Étapes exécutées si le test réussit.")]
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        // An unknown operator is already reported by the choices check.
        let Some(operator) = Self::operator_of(call) else {
            return Vec::new();
        };
        let operands = match call.param(OPERANDS) {
            None => Vec::new(),
            // A syntax error is already reported, with its position.
            Some(raw) => match ExpressionParser::parse_list(raw) {
                Ok(list) => list,
                Err(_) => return Vec::new(),
            },
        };

        let mut checks = Vec::new();
        if let Some(message) = operator.arity_error(operands.len()) {
            checks.push(StepCheck::error(message));
        }

        // A literal regex is compiled now rather than in the middle of a run.
        if operator == MatchOperator::Matches {
            if let [Expr::Lit(value)] = operands.as_slice() {
                let pattern = value.display();
                if regex::Regex::new(&format!("^(?:{pattern})$")).is_err() {
                    checks.push(StepCheck::error(format!(
                        "Expression régulière invalide : « {pattern} »."
                    )));
                }
            }
        }
        checks
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let block = context.require_block(self.id())?;
        if !context.variables.contains_key(SUBJECT_VARIABLE) {
            return Err(NextError::ServiceUnavailable(
                "« case » doit être placé dans l'emplacement « Cases » d'un « match ».".into(),
            ));
        }

        let raw_operator = params.string(OPERATOR)?;
        let operator = MatchOperator::from_id(raw_operator)
            .ok_or_else(|| NextError::invalid_parameter(OPERATOR, format!("opérateur inconnu : « {raw_operator} »")))?;

        let operands = match params.non_blank(OPERANDS) {
            None => Vec::new(),
            Some(raw) => {
                ExpressionParser::parse_list(raw).map_err(|e| NextError::invalid_parameter(OPERANDS, e.to_string()))?
            }
        };
        if let Some(message) = operator.arity_error(operands.len()) {
            return Err(NextError::invalid_parameter(OPERANDS, message));
        }

        let subject = Expr::Var(SUBJECT_VARIABLE.to_string());
        let mut test = operator
            .predicate(&subject, &operands)
            .ok_or_else(|| NextError::invalid_parameter(OPERANDS, "nombre d'opérandes invalide"))?;
        if params.boolean(NEGATE)? {
            test = MatchOperator::negated(test);
        }

        let result = self
            .evaluator
            .evaluate(&test, &context.variables)
            .map_err(|e| crate::condition::rewrite_param(e, OPERANDS))?;
        let Value::Bool(matched) = result else {
            return Err(NextError::invalid_parameter(
                OPERANDS,
                format!(
                    "doit produire vrai ou faux, pas {} (« {} ») — ajoutez une comparaison",
                    result.type_name(),
                    result.display()
                ),
            ));
        };

        if !matched {
            return Ok(ServiceOutput::value(SKIPPED));
        }
        block.run_slot(BODY).await?;
        Ok(ServiceOutput::value(if params.boolean(BREAK_AFTER)? {
            BREAK
        } else {
            MATCHED
        }))
    }
}
