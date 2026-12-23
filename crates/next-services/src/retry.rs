//! The `retry` service: runs nested steps again while they fail.

use std::collections::BTreeSet;
use std::time::Duration;

use async_trait::async_trait;
use next_core::engine::VariableResolver;
use next_core::model::ServiceCall;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams, SlotSpec,
    StepCheck,
};

pub const BODY: &str = "body";

/// The smallest pause between attempts, for the same reason `loop` has one.
const MIN_PAUSE: Duration = Duration::from_millis(1);

/// Service `retry`: runs the steps of the **"Étapes à réessayer"** slot again while they fail and
/// attempts remain.
///
/// Semantics:
///  - `times`: the **largest number of attempts**, the first run included (at least 1, 3 by default).
///    `times = 3` means at most 3 runs of the body (1 try plus 2 retries); `times = 1` means one run and
///    no retry.
///  - The body restarts *from the beginning* on each attempt; the variables a failed attempt defined
///    keep their value (as with an interrupted `loop`).
///  - On success (no error) it returns at once.
///  - If the last attempt fails, the original error propagates untouched: the engine and the run screen
///    show it like any other service's.
///
/// Variables: everything visible before the step is visible inside, and what the body defines stays
/// visible after. The one exception is `attemptVariable`: the attempt number (1, 2, ...) *local to the
/// service*, which shadows and then restores a variable of the same name.
///
/// Output: how many attempts actually ran, which is handy to log or to check a retry happened.
///
/// Manual resume: only the *last* attempt's error is offered for resuming (see
/// [`next_core::service::BlockRunner::set_handles_child_errors`]). If the user resumes the step and it
/// succeeds, the body carries on inside that same attempt; a fresh error is final, since no attempt is
/// left.
pub struct RetryService;

#[async_trait]
impl NextService for RetryService {
    fn id(&self) -> &'static str {
        "retry"
    }

    fn display_name(&self) -> &'static str {
        "Retry"
    }

    fn description(&self) -> &'static str {
        "Exécute des étapes et les réessaie jusqu'à N tentatives en cas d'erreur."
    }

    fn slots(&self) -> Vec<SlotSpec> {
        vec![SlotSpec::new(
            BODY,
            "Étapes à réessayer",
            "Étapes exécutées à chaque tentative ; la première erreur déclenche une nouvelle tentative tant qu'il en reste.",
        )]
    }

    /// Renvoie le nombre de tentatives.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new(
                "times",
                "Nombre maximal de tentatives (l'exécution initiale comprise), au moins 1.",
            )
            .of_type(ParamType::Int)
            .required_default("3"),
            ParamSpec::new(
                "attemptVariable",
                "Variable recevant le n° de tentative (1, 2…), locale au service. Ex. ESSAI",
            )
            .optional(),
            ParamSpec::new(
                "delayMillis",
                "Délai entre deux tentatives (ms). 0 = pause minimale (1 ms) juste pour céder au scheduler.",
            )
            .of_type(ParamType::Int)
            .defaulting("0"),
        ]
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        let mut checks = Vec::new();
        let attempt = call.params.get("attemptVariable").map(|v| v.trim()).unwrap_or("");
        if !attempt.is_empty() && !VariableResolver::is_valid_name(attempt) {
            checks.push(StepCheck::error(format!(
                "Nom de variable de tentative invalide : « {attempt} »."
            )));
        }
        if call.slot(BODY).is_empty() {
            checks.push(StepCheck::warning("Aucune étape à réessayer."));
        }
        if let Some(times) = call.params.get("times").and_then(|v| v.trim().parse::<i64>().ok()) {
            if times < 1 {
                checks.push(StepCheck::error("« times » doit être au moins 1."));
            }
        }
        if let Some(delay) = call
            .params
            .get("delayMillis")
            .and_then(|v| v.trim().parse::<i64>().ok())
        {
            if delay < 0 {
                checks.push(StepCheck::error("« delayMillis » ne peut pas être négatif."));
            }
        }
        checks
    }

    fn scoped_variables(&self, call: &ServiceCall) -> BTreeSet<String> {
        call.param("attemptVariable")
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| BTreeSet::from([name.to_string()]))
            .unwrap_or_default()
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let block = context.require_block(self.id())?;
        let times = params
            .int_opt("times")?
            .ok_or_else(|| NextError::invalid_parameter("times", "valeur manquante"))?;
        if times < 1 {
            return Err(NextError::invalid_parameter("times", "doit être au moins 1"));
        }
        let delay_millis = params.int_opt("delayMillis")?.unwrap_or(0).max(0) as u64;
        let pause = Duration::from_millis(delay_millis).max(MIN_PAUSE);

        let attempt_variable = params.non_blank("attemptVariable").map(str::to_string);
        // Shadowed while the service runs, restored afterwards.
        let previous_attempt = attempt_variable.as_deref().and_then(|name| block.variable(name));

        let mut attempt: i64 = 0;
        let outcome = async {
            loop {
                attempt += 1;
                if let Some(name) = attempt_variable.as_deref() {
                    block.set_variable(name, Some(attempt.to_string()));
                }
                block.mark_iteration(attempt as usize).await;
                // While an attempt remains, this service handles the error, so it is not offered for
                // resuming. On the last attempt the error is final and the user may run the step again.
                block.set_handles_child_errors(attempt < times);

                match block.run_slot(BODY).await {
                    Ok(_) => break Ok(attempt),
                    Err(error) => {
                        if attempt >= times {
                            break Err(error);
                        }
                        next_core::time::sleep(pause).await;
                    }
                }
            }
        }
        .await;

        if let Some(name) = attempt_variable.as_deref() {
            block.set_variable(name, previous_attempt);
        }
        Ok(ServiceOutput::value(outcome?.to_string()))
    }
}
