//! The `match` service: the `case ... esac` of Next.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::expr::{ExpressionEvaluator, MatchOperator};
use next_core::model::ServiceCall;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams, SlotSpec, StepCheck,
};
use next_core::time::Clock;

use crate::case::{self, CaseService};
use crate::condition::{rewrite_param, ArcClock};

pub const SUBJECT: &str = "subject";
pub const CASES: &str = "cases";
pub const DEFAULT: &str = "default";

/// The local variable carrying the compared value, read by the `case` steps and by their bodies.
pub const SUBJECT_VARIABLE: &str = "MATCH";

/// Service `match`: the `case ... esac` of Next, usable instead of an `if / else if / else`.
///
/// The block evaluates its `subject` **once** (a variable or an expression: `$ETAT`, `lower($REPONSE)`,
/// `$A + $B`), then walks the `case` steps of the "Cases" slot **in order**. Each [`CaseService`] tests
/// the value with the operator of its choice (see [`MatchOperator`]: `==`, `between`, `in`, `contains`,
/// `matches`, a free expression...) and, when the test succeeds, runs its own "Alors" block.
///
/// **Break or carry on — per case.** A `case`'s `breakAfter` parameter decides what follows its body:
///  - `true` (the default): **stop** (the `;;` of Bash, the "else if");
///  - `false`: **keep evaluating** the later cases, which run too when they also match (the `;;&` of Bash).
///
/// A `case` whose test fails runs nothing and never cuts the rest short.
///
/// **Sinon.** The "Sinon" slot runs when **no** case matched (the "else").
///
/// Local variable: `$MATCH` holds the compared value, visible in every slot (cases, bodies, sinon); it
/// shadows and then restores a global of the same name, like a loop index, so `match` blocks nest.
///
/// Output: the numbers (from 1) of the cases that ran, comma separated (`2`, `1,3`), `default` when
/// "Sinon" ran, `none` when nothing did.
pub struct MatchService {
    evaluator: ExpressionEvaluator,
}

impl MatchService {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            evaluator: ExpressionEvaluator::with_clock(Box::new(ArcClock(clock))),
        }
    }
}

#[async_trait]
impl NextService for MatchService {
    fn id(&self) -> &'static str {
        "match"
    }

    fn display_name(&self) -> &'static str {
        "Match"
    }

    fn description(&self) -> &'static str {
        "Compare une valeur à une suite de cases (égal, intervalle, liste, texte, regex, expression…) : if / else if / else."
    }

    /// Renvoie les numéros des cases exécutés, `default` ou `none`.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new(
            SUBJECT,
            "Valeur à comparer, évaluée une fois (variable ou expression). Ex. $ETAT  ·  lower($REPONSE). \
             Inutile si les cases utilisent « expression ». Disponible ensuite dans $MATCH.",
        )
        .optional()
        .as_expression()]
    }

    fn slots(&self) -> Vec<SlotSpec> {
        vec![
            SlotSpec::new(
                CASES,
                "Cases",
                "Évalués dans l'ordre. « break » (défaut) arrête au premier qui correspond ; sinon la suite est évaluée aussi.",
            )
            .accepting([CaseService::ID]),
            SlotSpec::new(DEFAULT, "Sinon", "Exécuté si aucun case ne correspond."),
        ]
    }

    fn scoped_variables(&self, _call: &ServiceCall) -> BTreeSet<String> {
        BTreeSet::from([SUBJECT_VARIABLE.to_string()])
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        let mut checks = Vec::new();
        let cases = call.slot(CASES);
        if cases.is_empty() {
            checks.push(StepCheck::warning("Le match ne contient aucun case."));
        }

        for (index, child) in cases.iter().enumerate() {
            if child.service_id != CaseService::ID {
                checks.push(StepCheck::error(format!(
                    "« Cases » ne peut contenir que des steps « Case » (n°{} : « {} »).",
                    index + 1,
                    child.service_id
                )));
            }
        }

        let needs_subject = cases.iter().any(|child| {
            child.service_id == CaseService::ID
                && CaseService::operator_of(child).is_none_or(|operator| operator.uses_subject())
        });
        if needs_subject && call.param(SUBJECT).is_none() {
            checks.push(StepCheck::error(format!(
                "Aucune valeur à comparer : renseignez « {SUBJECT} » (ou utilisez l'opérateur « {} » dans les cases).",
                MatchOperator::Expression.id()
            )));
        }
        checks
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let block = context.require_block(self.id())?;

        let subject = match params.non_blank(SUBJECT) {
            None => String::new(),
            Some(text) => self
                .evaluator
                .evaluate_text(text, &context.variables)
                .map_err(|e| rewrite_param(e, SUBJECT))?
                .display(),
        };

        // Shadowed while the match runs, restored afterwards.
        let previous = block.variable(SUBJECT_VARIABLE);
        block.set_variable(SUBJECT_VARIABLE, Some(subject));

        let mut executed: Vec<usize> = Vec::new();
        let mut ran_default = false;
        let outcome = async {
            for index in 0..block.step_count(CASES) {
                match block.run_step(CASES, index).await?.as_deref() {
                    Some(case::SKIPPED) => {}
                    Some(case::MATCHED) => executed.push(index + 1),
                    Some(case::BREAK) => {
                        executed.push(index + 1);
                        break;
                    }
                    other => {
                        return Err(NextError::invalid_parameter(
                            CASES,
                            format!(
                                "ne peut contenir que des steps « Case » (l'étape n°{} a renvoyé {})",
                                index + 1,
                                match other {
                                    Some(value) => format!("« {value} »"),
                                    None => "rien".to_string(),
                                }
                            ),
                        ));
                    }
                }
            }
            if executed.is_empty() && block.has_steps(DEFAULT) {
                block.run_slot(DEFAULT).await?;
                ran_default = true;
            }
            Ok(())
        }
        .await;

        block.set_variable(SUBJECT_VARIABLE, previous);
        outcome?;

        let output = if !executed.is_empty() {
            executed.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
        } else if ran_default {
            "default".to_string()
        } else {
            "none".to_string()
        };
        Ok(ServiceOutput::value(output))
    }
}
