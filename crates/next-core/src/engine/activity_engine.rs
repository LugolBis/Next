//! Runs an activity: for each step, in order:
//!  1. find the service in the [`ServiceRegistry`];
//!  2. check the permissions;
//!  3. resolve the parameters (defaults, then variable substitution, then type checking; `variable_list`
//!     and expression parameters are passed through untouched);
//!  4. call `execute` and, when asked, store the output in `output_variable`.
//!
//! **Blocks.** A service that declares slots (e.g. `loop`) receives a [`BlockRunner`] to run its nested
//! steps with this same engine, so blocks nest without any technical limit.
//!
//! **Variable scope.** One variable table for the whole execution: globals first, then each step's
//! output *as it comes* (inside blocks included). A block's steps therefore see everything before them,
//! and what a block defines stays visible after it. Only a block's local variables (a loop index) are
//! saved and restored, by the service that creates them.
//!
//! Execution stops at the first error. Dropping the returned future (the "Arrêter" button, or closing
//! the screen) cleanly interrupts the running service, block included.
//!
//! **Resuming after an error.** When [`ActivityEngine::run`] is given a [`FailureHandler`], a *final*
//! error (one no enclosing block is going to absorb, see [`BlockRunner::set_handles_child_errors`]) does
//! not climb straight away: the engine emits `StepFailed { resumable: true }` and then *waits* for the
//! handler's decision, unwinding nothing. On [`FailureDecision::Resume`] it runs the step's service again,
//! in place (parameters resolved afresh, current variables), so a running loop, `retry` or `match` keeps
//! all of its state. On [`FailureDecision::Stop`] the failure climbs as usual. With no handler, nothing
//! changes.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures::future::BoxFuture;
use futures::FutureExt;
use tokio::sync::mpsc::UnboundedSender;

use super::events::ExecutionEvent;
use super::failure::{FailureDecision, FailureHandler, StepFailure};
use super::variable_resolver::VariableResolver;
use crate::model::{Activity, ServiceCall, StepTree};
use crate::permission::PermissionChecker;
use crate::registry::ServiceRegistry;
use crate::service::{
    BlockRunner, ExecutionContext, NextError, NextResult, NextService, ServiceOutput, ServiceParams,
};
use crate::time::{Clock, SystemClock};

/// Runs activities. Cheap to clone-share behind an [`Arc`].
pub struct ActivityEngine {
    registry: Arc<ServiceRegistry>,
    permissions: Arc<dyn PermissionChecker>,
    clock: Arc<dyn Clock>,
}

impl ActivityEngine {
    /// An engine over this registry and permission checker, on the system clock.
    pub fn new(registry: Arc<ServiceRegistry>, permissions: Arc<dyn PermissionChecker>) -> Self {
        Self {
            registry,
            permissions,
            clock: Arc::new(SystemClock),
        }
    }

    /// An engine on a custom clock (tests pin the run's start instant).
    pub fn with_clock(
        registry: Arc<ServiceRegistry>,
        permissions: Arc<dyn PermissionChecker>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            registry,
            permissions,
            clock,
        }
    }

    pub fn registry(&self) -> &Arc<ServiceRegistry> {
        &self.registry
    }

    /// Permissions missing to run `activity`, nested steps included.
    pub fn missing_permissions(&self, activity: &Activity) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for step in StepTree::all_steps(&activity.steps) {
            let Some(service) = self.registry.find(&step.service_id) else {
                continue;
            };
            for permission in service.required_permissions() {
                if !out.iter().any(|seen| seen == permission) && !self.permissions.is_granted(permission) {
                    out.push(permission.to_string());
                }
            }
        }
        out
    }

    /// Runs `activity`, emitting every [`ExecutionEvent`] on `events`.
    ///
    /// `on_failure` decides what to do with a final failure (resume or stop); `None` stops at the first
    /// error. The returned future completes when the activity ends; dropping it cancels the run.
    pub async fn run(
        self: &Arc<Self>,
        activity: Activity,
        on_failure: Option<Arc<dyn FailureHandler>>,
        events: UnboundedSender<ExecutionEvent>,
    ) -> bool {
        let total_steps = StepTree::count(&activity.steps);
        // Identifies the run (the BI service's persistence key); kept across a resume.
        let started_at = self.clock.millis();
        let _ = events.send(ExecutionEvent::Started { total_steps });

        let execution = Arc::new(Execution {
            variables: Mutex::new(activity.globals()),
            activity_id: activity.id.clone(),
            activity_name: activity.name.clone(),
            started_at,
            on_failure,
            events: events.clone(),
            running: Mutex::new(Vec::new()),
            registry: Arc::clone(&self.registry),
            permissions: Arc::clone(&self.permissions),
        });

        let success = matches!(execution.run_steps(&activity.steps).await, Outcome::Completed(_));
        let _ = events.send(ExecutionEvent::Finished { success });
        success
    }
}

/// How one step, or one list of steps, ended.
enum Outcome {
    Completed(Option<String>),
    Failed(NextError),
}

/// The state of one block that is currently running.
struct BlockState {
    step: ServiceCall,
    /// The error propagated out of a nested step, which marks the failure as "in cascade".
    child_error: Mutex<Option<NextError>>,
    /// True while the block declares it will handle its nested steps' errors itself.
    handles_child_errors: AtomicBool,
}

/// The state of one execution: live variables plus event emission. Runs the steps recursively.
struct Execution {
    variables: Mutex<BTreeMap<String, String>>,
    activity_id: String,
    activity_name: String,
    started_at: i64,
    on_failure: Option<Arc<dyn FailureHandler>>,
    events: UnboundedSender<ExecutionEvent>,
    /// Blocks of the steps *currently running*, from the root to the deepest (a stack). Used, at the
    /// moment of a failure, to know whether an enclosing block is going to absorb it.
    running: Mutex<Vec<Arc<BlockState>>>,
    registry: Arc<ServiceRegistry>,
    permissions: Arc<dyn PermissionChecker>,
}

impl Execution {
    fn run_steps<'a>(self: &'a Arc<Self>, steps: &'a [ServiceCall]) -> BoxFuture<'a, Outcome> {
        async move {
            let mut last_output = None;
            for step in steps {
                match self.run_step(step).await {
                    Outcome::Completed(output) => last_output = output,
                    failed @ Outcome::Failed(_) => return failed,
                }
            }
            Outcome::Completed(last_output)
        }
        .boxed()
    }

    fn run_step<'a>(self: &'a Arc<Self>, step: &'a ServiceCall) -> BoxFuture<'a, Outcome> {
        async move {
            let block = Arc::new(BlockState {
                step: step.clone(),
                child_error: Mutex::new(None),
                handles_child_errors: AtomicBool::new(false),
            });
            self.running.lock().expect("lock").push(Arc::clone(&block));
            let outcome = self.run_step_inner(step, &block).await;
            self.running.lock().expect("lock").pop();
            outcome
        }
        .boxed()
    }

    /// One pass over the step, unless the user asks to resume the failed step.
    async fn run_step_inner(self: &Arc<Self>, step: &ServiceCall, block: &Arc<BlockState>) -> Outcome {
        loop {
            let _ = self.events.send(ExecutionEvent::StepStarted {
                step_id: step.id.clone(),
                service_id: step.service_id.clone(),
            });
            match self.execute_step(step, block).await {
                Ok(result) => {
                    {
                        // The `set` service: applied only here, so a step never writes halfway.
                        let mut variables = self.variables.lock().expect("lock");
                        variables.extend(result.variables.clone());
                        if let (Some(target), Some(output)) = (
                            step.output_variable.as_deref().filter(|name| !name.trim().is_empty()),
                            result.output.as_deref(),
                        ) {
                            variables.insert(target.to_string(), output.to_string());
                        }
                    }
                    let _ = self.events.send(ExecutionEvent::StepSucceeded {
                        step_id: step.id.clone(),
                        output: result.output.clone(),
                    });
                    return Outcome::Completed(result.output);
                }
                Err(error) => {
                    // "nested": the same error was propagated out of a nested step.
                    let nested = block
                        .child_error
                        .lock()
                        .expect("lock")
                        .as_ref()
                        .is_some_and(|child| child == &error);
                    // Resuming is offered only for the original error (not its cascading echoes) and when
                    // no enclosing block is going to handle it itself (a `retry` with attempts left).
                    let absorbed = self
                        .running
                        .lock()
                        .expect("lock")
                        .iter()
                        .any(|other| !Arc::ptr_eq(other, block) && other.handles_child_errors.load(Ordering::SeqCst));
                    let handler = self.on_failure.as_ref().filter(|_| !nested && !absorbed);

                    let _ = self.events.send(ExecutionEvent::StepFailed {
                        step_id: step.id.clone(),
                        error: error.clone(),
                        nested,
                        resumable: handler.is_some(),
                    });

                    if let Some(handler) = handler {
                        let decision = handler
                            .on_failure(StepFailure {
                                step: step.clone(),
                                error: error.clone(),
                            })
                            .await;
                        if decision == FailureDecision::Resume {
                            *block.child_error.lock().expect("lock") = None;
                            // Run the step's service again; everything around it stayed as it was.
                            continue;
                        }
                    }
                    return Outcome::Failed(error);
                }
            }
        }
    }

    /// Never panics: every error becomes an `Err`.
    async fn execute_step(
        self: &Arc<Self>,
        step: &ServiceCall,
        block: &Arc<BlockState>,
    ) -> NextResult<ServiceOutput> {
        let service = self.registry.require(&step.service_id)?;
        self.check_permissions(service.as_ref())?;
        let params = ServiceParams::new(self.resolve_params(service.as_ref(), step)?);
        let runner = BlockRunnerImpl {
            execution: Arc::clone(self),
            state: Arc::clone(block),
        };
        let has_slots = !service.slots().is_empty();
        let context = ExecutionContext {
            activity_id: self.activity_id.clone(),
            activity_name: self.activity_name.clone(),
            variables: self.variables.lock().expect("lock").clone(),
            run_started_at_millis: self.started_at,
            block: if has_slots { Some(&runner) } else { None },
        };
        service.execute(&context, &params).await
    }

    fn check_permissions(&self, service: &dyn NextService) -> NextResult<()> {
        for permission in service.required_permissions() {
            if !self.permissions.is_granted(permission) {
                return Err(NextError::PermissionDenied(permission.to_string()));
            }
        }
        Ok(())
    }

    fn resolve_params(
        &self,
        service: &dyn NextService,
        step: &ServiceCall,
    ) -> NextResult<BTreeMap<String, String>> {
        let variables = self.variables.lock().expect("lock").clone();
        let mut resolved = BTreeMap::new();
        for spec in service.parameters() {
            let raw = match step.param(&spec.name).map(str::to_string).or(spec.default_value.clone()) {
                Some(raw) => raw,
                None => {
                    if spec.required {
                        return Err(NextError::invalid_parameter(
                            &spec.name,
                            "valeur obligatoire manquante",
                        ));
                    }
                    continue;
                }
            };
            // Name lists and (lists of) expressions go through untouched: the service reads the context.
            let value = if spec.verbatim() {
                raw
            } else {
                VariableResolver::resolve(&raw, &variables)?
            };
            if !spec.param_type.accepts(&value) {
                return Err(NextError::invalid_parameter(
                    &spec.name,
                    format!("« {value} » n'est pas de type {}", spec.param_type.label()),
                ));
            }
            if !spec.choices.is_empty() && !spec.choices.iter().any(|choice| choice == &value) {
                return Err(NextError::invalid_parameter(
                    &spec.name,
                    format!(
                        "« {value} » n'est pas une valeur autorisée ({})",
                        spec.choices.join(" · ")
                    ),
                ));
            }
            resolved.insert(spec.name.clone(), value);
        }
        Ok(resolved)
    }
}

/// The bridge handed to a "block" service: runs its slots with the same engine and the same variables.
struct BlockRunnerImpl {
    execution: Arc<Execution>,
    state: Arc<BlockState>,
}

impl BlockRunnerImpl {
    /// The output of a nested execution; its error is propagated (and recorded, to mark the failure as
    /// "in cascade").
    fn unwrap(&self, outcome: Outcome) -> NextResult<Option<String>> {
        match outcome {
            Outcome::Completed(output) => Ok(output),
            Outcome::Failed(error) => {
                *self.state.child_error.lock().expect("lock") = Some(error.clone());
                Err(error)
            }
        }
    }
}

#[async_trait]
impl BlockRunner for BlockRunnerImpl {
    fn has_steps(&self, slot: &str) -> bool {
        !self.state.step.slot(slot).is_empty()
    }

    async fn run_slot(&self, slot: &str) -> NextResult<Option<String>> {
        let steps = self.state.step.slot(slot).to_vec();
        let outcome = self.execution.run_steps(&steps).await;
        self.unwrap(outcome)
    }

    fn step_count(&self, slot: &str) -> usize {
        self.state.step.slot(slot).len()
    }

    async fn run_step(&self, slot: &str, index: usize) -> NextResult<Option<String>> {
        let Some(child) = self.state.step.slot(slot).get(index).cloned() else {
            return Err(NextError::invalid_parameter(
                slot,
                format!("Pas d'étape n°{index} dans l'emplacement « {slot} »."),
            ));
        };
        let outcome = self.execution.run_steps(std::slice::from_ref(&child)).await;
        self.unwrap(outcome)
    }

    fn variable(&self, name: &str) -> Option<String> {
        self.execution.variables.lock().expect("lock").get(name).cloned()
    }

    fn set_variable(&self, name: &str, value: Option<String>) {
        let mut variables = self.execution.variables.lock().expect("lock");
        match value {
            Some(value) => {
                variables.insert(name.to_string(), value);
            }
            None => {
                variables.remove(name);
            }
        }
    }

    async fn mark_iteration(&self, number: usize) {
        let _ = self.execution.events.send(ExecutionEvent::IterationStarted {
            step_id: self.state.step.id.clone(),
            iteration: number,
        });
    }

    fn set_handles_child_errors(&self, handles: bool) {
        self.state.handles_child_errors.store(handles, Ordering::SeqCst);
    }
}
