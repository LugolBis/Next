//! Fixtures the tests of this crate and of `next-services` share.
//!
//! Behind the `test-util` feature, so nothing here ships in the application.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::bi::{BiRepository, DeltaSpec, Run, RunFilters, RunSummary, Stats, StatsCalculator};
use crate::model::ServiceCall;
use crate::service::{ExecutionContext, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams, SlotSpec};

/// What a [`ScriptedService`] runs instead of its canned answer.
type ScriptedAction = dyn Fn(&ExecutionContext<'_>, &ServiceParams) -> NextResult<Option<String>> + Send + Sync;

/// What a [`ScriptedService`] call recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub service_id: String,
    pub params: BTreeMap<String, String>,
    pub activity_id: String,
    pub activity_name: String,
    pub run_started_at: i64,
    pub variables: BTreeMap<String, String>,
}

/// A scripted test service: it records every call and returns the output it was given.
pub struct ScriptedService {
    id: &'static str,
    parameters: Vec<ParamSpec>,
    slots: Vec<SlotSpec>,
    permissions: Vec<&'static str>,
    output: Option<String>,
    /// Set to fail the call with this message instead of succeeding.
    failure: Option<String>,
    /// Runs instead of the canned answer: lets a test count calls, read the scope, fail on the third
    /// one, and so on.
    action: Option<Box<ScriptedAction>>,
    calls: Arc<Mutex<Vec<Invocation>>>,
}

impl ScriptedService {
    /// A service with one optional `p` parameter, like the Kotlin fixture.
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            parameters: vec![ParamSpec::new("p", "").optional()],
            slots: Vec::new(),
            permissions: Vec::new(),
            output: None,
            failure: None,
            action: None,
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// A service with no parameters at all.
    pub fn bare(id: &'static str) -> Self {
        Self {
            parameters: Vec::new(),
            ..Self::new(id)
        }
    }

    pub fn with_parameters(mut self, parameters: Vec<ParamSpec>) -> Self {
        self.parameters = parameters;
        self
    }

    pub fn with_slots(mut self, slots: Vec<SlotSpec>) -> Self {
        self.slots = slots;
        self
    }

    pub fn requiring(mut self, permission: &'static str) -> Self {
        self.permissions.push(permission);
        self
    }

    pub fn returning(mut self, output: impl Into<String>) -> Self {
        self.output = Some(output.into());
        self
    }

    /// Makes every call fail with `message` (wrapped by the engine, as an unexpected failure is).
    pub fn failing(mut self, message: impl Into<String>) -> Self {
        self.failure = Some(message.into());
        self
    }

    /// Runs `action` on every call: its `Ok(Some(..))` is the step's output, its `Err` the failure.
    pub fn acting(
        mut self,
        action: impl Fn(&ExecutionContext<'_>, &ServiceParams) -> NextResult<Option<String>> + Send + Sync + 'static,
    ) -> Self {
        self.action = Some(Box::new(action));
        self
    }

    /// A handle on what this service was called with, readable after the run.
    pub fn calls(&self) -> Arc<Mutex<Vec<Invocation>>> {
        Arc::clone(&self.calls)
    }
}

#[async_trait]
impl NextService for ScriptedService {
    fn id(&self) -> &'static str {
        self.id
    }

    fn display_name(&self) -> &'static str {
        self.id
    }

    fn description(&self) -> &'static str {
        "service de test"
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        self.parameters.clone()
    }

    fn required_permissions(&self) -> Vec<&'static str> {
        self.permissions.clone()
    }

    fn slots(&self) -> Vec<SlotSpec> {
        self.slots.clone()
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        self.calls.lock().expect("calls").push(Invocation {
            service_id: self.id.to_string(),
            params: params.values().clone(),
            activity_id: context.activity_id.to_string(),
            activity_name: context.activity_name.to_string(),
            run_started_at: context.run_started_at_millis,
            variables: context.variables.clone(),
        });
        if let Some(action) = &self.action {
            return action(context, params).map(|output| match output {
                Some(output) => ServiceOutput::value(output),
                None => ServiceOutput::empty(),
            });
        }
        match &self.failure {
            Some(message) => Err(crate::service::NextError::ServiceUnavailable(message.clone())),
            None => Ok(match &self.output {
                Some(output) => ServiceOutput::value(output.clone()),
                None => ServiceOutput::empty(),
            }),
        }
    }
}

/// A step of `service`.
pub fn step(service: &str) -> ServiceCall {
    ServiceCall::new(service)
}

/// A `loop` block: `times`, `index`, `check_first`, `max`, the steps of "Répéter" and of "Arrêter quand".
pub fn loop_step(
    times: Option<&str>,
    index: Option<&str>,
    check_first: bool,
    max: Option<&str>,
    body: Vec<ServiceCall>,
    stop: Vec<ServiceCall>,
) -> ServiceCall {
    let mut call = ServiceCall::new("loop");
    if let Some(times) = times {
        call = call.with_param("times", times);
    }
    if let Some(index) = index {
        call = call.with_param("indexVariable", index);
    }
    if check_first {
        call = call.with_param("checkFirst", "true");
    }
    if let Some(max) = max {
        call = call.with_param("maxIterations", max);
    }
    if !body.is_empty() {
        call = call.with_slot("body", body);
    }
    if !stop.is_empty() {
        call = call.with_slot("stopWhen", stop);
    }
    call
}

/// A `loop` repeating `body` `times` times.
pub fn simple_loop(times: &str, body: Vec<ServiceCall>) -> ServiceCall {
    loop_step(Some(times), None, false, None, body, Vec::new())
}

pub fn condition_step(expression: &str, fail_if_false: bool) -> ServiceCall {
    let call = ServiceCall::new("condition").with_param("expression", expression);
    if fail_if_false {
        call.with_param("failIfFalse", "true")
    } else {
        call
    }
}

/// A `set`: `variable` = `expression`.
pub fn set_step(variable: &str, expression: &str) -> ServiceCall {
    ServiceCall::new("set")
        .with_param("variable", variable)
        .with_param("expression", expression)
}

/// A `case` of a `match`: `operator` defaults to `==`, `body` is the "Alors" slot.
pub fn case_step(
    operator: Option<&str>,
    operands: Option<&str>,
    body: Vec<ServiceCall>,
    break_after: Option<bool>,
    negate: bool,
) -> ServiceCall {
    let mut call = ServiceCall::new("case");
    if let Some(operator) = operator {
        call = call.with_param("operator", operator);
    }
    if let Some(operands) = operands {
        call = call.with_param("operands", operands);
    }
    if let Some(break_after) = break_after {
        call = call.with_param("breakAfter", break_after.to_string());
    }
    if negate {
        call = call.with_param("negate", "true");
    }
    if body.is_empty() {
        call
    } else {
        call.with_slot("body", body)
    }
}

/// A `match`: `subject` (an expression), the steps of "Cases" and of "Sinon".
pub fn match_step(subject: Option<&str>, cases: Vec<ServiceCall>, default: Vec<ServiceCall>) -> ServiceCall {
    let mut call = ServiceCall::new("match");
    if let Some(subject) = subject {
        call = call.with_param("subject", subject);
    }
    if !cases.is_empty() {
        call = call.with_slot("cases", cases);
    }
    if !default.is_empty() {
        call = call.with_slot("default", default);
    }
    call
}

/// The BI in memory, with the same merge and filter rules as the SQLite one: for the tests that want
/// no database.
#[derive(Default)]
pub struct InMemoryBiRepository {
    runs: Mutex<Vec<Run>>,
}

impl InMemoryBiRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every run recorded so far, in insertion order.
    pub fn all(&self) -> Vec<Run> {
        self.runs.lock().expect("runs").clone()
    }
}

#[async_trait]
impl BiRepository for InMemoryBiRepository {
    async fn record_run(
        &self,
        activity_id: &str,
        timestamp: i64,
        variables: BTreeMap<String, String>,
    ) -> NextResult<()> {
        let mut runs = self.runs.lock().expect("runs");
        let existing = runs
            .iter()
            .position(|run| run.activity_id == activity_id && run.timestamp == timestamp);
        let mut merged = match existing {
            Some(index) => runs.remove(index).variables,
            None => BTreeMap::new(),
        };
        merged.extend(variables);
        runs.push(Run::new(activity_id, timestamp, merged));
        Ok(())
    }

    async fn list_runs(&self, activity_id: &str, filters: RunFilters) -> NextResult<Vec<Run>> {
        let runs = self.runs.lock().expect("runs");
        let mut found: Vec<Run> = runs
            .iter()
            .filter(|run| {
                run.activity_id == activity_id && run.timestamp >= filters.from() && run.timestamp <= filters.to()
            })
            .cloned()
            .collect();
        found.sort_by_key(|run| run.timestamp);
        if let Some(last) = filters.last_n.filter(|n| *n > 0) {
            let skip = found.len().saturating_sub(last as usize);
            found = found.split_off(skip);
        }
        Ok(found)
    }

    async fn run_summary(&self, activity_id: &str, filters: RunFilters) -> NextResult<RunSummary> {
        let found = self.list_runs(activity_id, filters).await?;
        Ok(RunSummary {
            count: found.len(),
            first_run_at: found.first().map(|run| run.timestamp),
            last_run_at: found.last().map(|run| run.timestamp),
        })
    }

    async fn run_stats(&self, activity_id: &str, filters: RunFilters, deltas: Vec<DeltaSpec>) -> NextResult<Stats> {
        let found = self.list_runs(activity_id, filters).await?;
        Ok(StatsCalculator::compute(activity_id, found, deltas))
    }

    async fn delete_run(&self, activity_id: &str, timestamp: i64) -> NextResult<()> {
        self.runs
            .lock()
            .expect("runs")
            .retain(|run| !(run.activity_id == activity_id && run.timestamp == timestamp));
        Ok(())
    }

    async fn delete_runs(&self, activity_id: &str) -> NextResult<()> {
        self.runs
            .lock()
            .expect("runs")
            .retain(|run| run.activity_id != activity_id);
        Ok(())
    }

    async fn activity_ids(&self) -> NextResult<Vec<String>> {
        let runs = self.runs.lock().expect("runs");
        let mut ids: Vec<String> = Vec::new();
        for run in runs.iter() {
            if !ids.contains(&run.activity_id) {
                ids.push(run.activity_id.clone());
            }
        }
        Ok(ids)
    }

    async fn export_all(&self) -> NextResult<Vec<Run>> {
        Ok(self.all())
    }

    async fn import_all(&self, incoming: Vec<Run>) -> NextResult<usize> {
        let count = incoming.len();
        let mut runs = self.runs.lock().expect("runs");
        for run in incoming {
            runs.retain(|kept| !(kept.activity_id == run.activity_id && kept.timestamp == run.timestamp));
            runs.push(run);
        }
        Ok(count)
    }
}
