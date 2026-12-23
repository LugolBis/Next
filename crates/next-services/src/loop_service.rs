//! The `loop` service: repeats nested steps.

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
pub const STOP_WHEN: &str = "stopWhen";

/// One millisecond between iterations, so a loop with no wait of its own still yields and stays
/// cancellable.
const ITERATION_PAUSE: Duration = Duration::from_millis(1);

/// Service `loop`: repeats the steps of the **"Répéter"** slot. Loops may nest.
///
/// The loop stops on whichever comes first:
///  - `times`: a number of iterations;
///  - the **"Arrêter quand"** slot: put a step there (typically a `condition`); the *output of the last
///    step* must be `true` to stop. Evaluated *after* each iteration (do-while) or *before* it
///    (`checkFirst`);
///  - `maxIterations`: a guard rail, *only without `times`* — reaching it fails the loop, so it never
///    stops silently.
///
/// Variables: everything visible before the loop is visible inside it, and what the steps define (their
/// output variable) stays visible *after*. The one exception is `indexVariable`: the iteration number
/// (1, 2, ...) *local to the loop*, which shadows and then restores a variable of the same name, so
/// nested loops may both use `I` without clashing.
///
/// Output: how many iterations ran.
pub struct LoopService;

#[async_trait]
impl NextService for LoopService {
    fn id(&self) -> &'static str {
        "loop"
    }

    fn display_name(&self) -> &'static str {
        "Loop"
    }

    fn description(&self) -> &'static str {
        "Répète des étapes N fois et/ou jusqu'à ce qu'une condition soit vraie."
    }

    fn slots(&self) -> Vec<SlotSpec> {
        vec![
            SlotSpec::new(BODY, "Répéter", "Étapes exécutées à chaque itération."),
            SlotSpec::new(
                STOP_WHEN,
                "Arrêter quand",
                "Étapes évaluées pour décider d'arrêter ; la sortie de la dernière (ex. Condition) doit valoir true.",
            ),
        ]
    }

    /// Renvoie le nombre d'itérations.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("times", "Nombre d'itérations (vide : jusqu'à la condition d'arrêt)")
                .of_type(ParamType::Int)
                .optional(),
            ParamSpec::new(
                "indexVariable",
                "Variable recevant le n° d'itération (1, 2…), locale à la boucle. Ex. I",
            )
            .optional(),
            ParamSpec::new(
                "checkFirst",
                "Évaluer la condition d'arrêt avant chaque itération (while) au lieu d'après (do-while)",
            )
            .of_type(ParamType::Boolean)
            .defaulting("false"),
            ParamSpec::new("maxIterations", "Garde-fou sans « times » : au-delà, la boucle échoue")
                .of_type(ParamType::Int)
                .defaulting("1000"),
        ]
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        let mut checks = Vec::new();
        let index = call.params.get("indexVariable").map(|v| v.trim()).unwrap_or("");
        if !index.is_empty() && !VariableResolver::is_valid_name(index) {
            checks.push(StepCheck::error(format!(
                "Nom de variable d'index invalide : « {index} »."
            )));
        }
        if call.slot(BODY).is_empty() {
            checks.push(StepCheck::warning("La boucle ne contient aucune étape à répéter."));
        }
        if call.param("times").is_none() && call.slot(STOP_WHEN).is_empty() {
            checks.push(StepCheck::warning(
                "Sans « times » ni condition d'arrêt, la boucle échouera après maxIterations itérations.",
            ));
        }
        checks
    }

    fn scoped_variables(&self, call: &ServiceCall) -> BTreeSet<String> {
        call.param("indexVariable")
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| BTreeSet::from([name.to_string()]))
            .unwrap_or_default()
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let block = context.require_block(self.id())?;
        let times = params.int_opt("times")?;
        let max_iterations = params.int("maxIterations")?;
        let check_first = params.boolean("checkFirst")?;
        let index_variable = params.non_blank("indexVariable").map(str::to_string);

        if let Some(times) = times {
            if times < 0 {
                return Err(NextError::invalid_parameter("times", "doit être positif ou nul"));
            }
        }
        if max_iterations <= 0 {
            return Err(NextError::invalid_parameter(
                "maxIterations",
                "doit être strictement positif",
            ));
        }

        let has_stop_condition = block.has_steps(STOP_WHEN);
        // Shadowed while the loop runs, restored afterwards.
        let previous_index = index_variable.as_deref().and_then(|name| block.variable(name));
        let mut iterations: i64 = 0;

        let outcome = async {
            loop {
                if let Some(times) = times {
                    if iterations >= times {
                        break Ok(());
                    }
                } else if iterations >= max_iterations {
                    break Err(NextError::ServiceTimeout(format!(
                        "La boucle a atteint maxIterations ({max_iterations}) sans que la condition d'arrêt soit vraie."
                    )));
                }

                if check_first && has_stop_condition {
                    if let Some(name) = index_variable.as_deref() {
                        block.set_variable(name, Some((iterations + 1).to_string()));
                    }
                    if should_stop(block).await? {
                        break Ok(());
                    }
                }

                iterations += 1;
                if let Some(name) = index_variable.as_deref() {
                    block.set_variable(name, Some(iterations.to_string()));
                }
                block.mark_iteration(iterations as usize).await;
                block.run_slot(BODY).await?;

                if !check_first && has_stop_condition && should_stop(block).await? {
                    break Ok(());
                }
                next_core::time::sleep(ITERATION_PAUSE).await;
            }
        }
        .await;

        if let Some(name) = index_variable.as_deref() {
            block.set_variable(name, previous_index);
        }
        outcome?;
        Ok(ServiceOutput::value(iterations.to_string()))
    }
}

/// Runs the "Arrêter quand" slot and reads its verdict.
async fn should_stop(block: &dyn next_core::service::BlockRunner) -> NextResult<bool> {
    let output = block.run_slot(STOP_WHEN).await?;
    let trimmed = output.as_deref().map(str::trim);
    match trimmed {
        Some(value) if value.eq_ignore_ascii_case("true") => Ok(true),
        Some(value) if value.eq_ignore_ascii_case("false") => Ok(false),
        other => Err(NextError::invalid_parameter(
            STOP_WHEN,
            format!(
                "la dernière étape doit renvoyer true ou false (reçu : {}) — placez-y une Condition",
                match other {
                    Some(value) => format!("« {value} »"),
                    None => "rien".to_string(),
                }
            ),
        )),
    }
}
