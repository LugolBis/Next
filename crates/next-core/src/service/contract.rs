//! The contract every Next service implements.

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;

use super::downloads::DownloadCheck;
use super::errors::{NextError, NextResult};
use super::params::{ParamSpec, ServiceParams, SlotSpec};
use crate::model::ServiceCall;

/// The result of one static, service-specific check on a step ([`NextService::validate`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepCheck {
    pub message: String,
    /// A warning does not prevent saving; an error does.
    pub warning: bool,
}

impl StepCheck {
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            warning: false,
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            warning: true,
        }
    }
}

/// What a service call produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceOutput {
    /// Optional; when set and the step declares an `output_variable`, it is stored there.
    pub output: Option<String>,
    /// Global variables to define (or overwrite) *only if the step succeeds* (the `set` service). The
    /// engine applies them in one go, so a failing step never changes anything halfway. A service that
    /// returns some must also declare them up front in [`NextService::defined_variables`].
    pub variables: BTreeMap<String, String>,
}

impl ServiceOutput {
    /// Success with no output.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Success carrying an output value.
    pub fn value(output: impl Into<String>) -> Self {
        Self {
            output: Some(output.into()),
            variables: BTreeMap::new(),
        }
    }

    /// Adds a global variable the step defines on success.
    pub fn defining(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.variables.insert(name.into(), value.into());
        self
    }
}

/// How a "block" service reaches its nested steps. The engine hands one to every service that declares
/// [`NextService::slots`].
///
/// Variable scope: *one scope per execution*. Global variables and the outputs of every step (nested
/// ones included) are visible to later steps, inside the block as well as after it. A block may also
/// define a *local* variable (e.g. a loop index) by saving it and restoring it: see
/// [`BlockRunner::variable`] and [`BlockRunner::set_variable`].
#[async_trait]
pub trait BlockRunner: Send + Sync {
    fn has_steps(&self, slot: &str) -> bool;

    /// Runs the steps of `slot` once, in order. Returns the *output of the last step* (or `None`). If a
    /// nested step fails its error is returned: let it propagate to stop the activity.
    async fn run_slot(&self, slot: &str) -> NextResult<Option<String>>;

    /// How many steps `slot` holds *directly*.
    fn step_count(&self, slot: &str) -> usize;

    /// Runs a *single* step (rank `index`, from 0) of `slot` and returns its output. For a block that
    /// drives its children itself instead of chaining them (e.g. `match`, which stops at the first
    /// `case` that says "break"). A step's error is returned, as with [`BlockRunner::run_slot`].
    async fn run_step(&self, slot: &str, index: usize) -> NextResult<Option<String>>;

    /// The *current* value of a variable (unlike [`ExecutionContext::variables`], frozen at call time).
    fn variable(&self, name: &str) -> Option<String>;

    /// Sets a variable; `None` removes it.
    fn set_variable(&self, name: &str, value: Option<String>);

    /// Signals that iteration `number` (1, 2, ...) starts: the run screen resets the nested steps.
    async fn mark_iteration(&self, number: usize);

    /// To be called by a block that *absorbs* the errors of its nested steps (e.g. `retry`, which is
    /// about to try again): while this is true a nested error is not offered to the user for resuming,
    /// since the block handles it. Set it back to false as soon as the block will not retry any more
    /// (last attempt): the error is then final and may be resumed. Default: the block absorbs nothing
    /// (`loop`, `match`, `case`...).
    fn set_handles_child_errors(&self, _handles: bool) {}
}

/// The context handed to a service. Deliberately free of any platform handle: platform services receive
/// theirs through their constructor, which keeps the core testable off-device.
pub struct ExecutionContext<'a> {
    /// Identifier of the running activity (the BI service's persistence key).
    pub activity_id: String,
    pub activity_name: String,
    /// A read-only copy of the variables at call time (globals plus the outputs of earlier steps).
    pub variables: BTreeMap<String, String>,
    /// When the run started (epoch millis, UTC): this identifies the run.
    pub run_started_at_millis: i64,
    /// Non-`None` only for a service that declares [`NextService::slots`].
    pub block: Option<&'a dyn BlockRunner>,
}

impl<'a> ExecutionContext<'a> {
    /// A context with no block, for calling a service by hand or from a test.
    pub fn simple(activity_id: impl Into<String>, variables: BTreeMap<String, String>) -> Self {
        let id = activity_id.into();
        Self {
            activity_name: id.clone(),
            activity_id: id,
            variables,
            run_started_at_millis: 0,
            block: None,
        }
    }

    /// The block runner, or [`NextError::ServiceUnavailable`] saying the service must run as a block.
    pub fn require_block(&self, service_id: &str) -> NextResult<&dyn BlockRunner> {
        self.block
            .ok_or_else(|| NextError::ServiceUnavailable(format!("« {service_id} » doit être exécuté comme un bloc.")))
    }
}

/// The contract of a Next service. To add one:
///  1. write a type that implements this trait;
///  2. register it in `next_services::all_services` (one line).
///
/// Nothing else changes: the registry, the editor and the engine discover it on their own.
#[async_trait]
pub trait NextService: Send + Sync {
    /// Stable identifier, stored in the JSON (`"speaker"`). Never rename it after release.
    fn id(&self) -> &'static str;

    /// Name shown in the editor.
    fn display_name(&self) -> &'static str;

    /// One-line description shown in the service picker.
    fn description(&self) -> &'static str;

    /// Schema of the named inputs.
    fn parameters(&self) -> Vec<ParamSpec> {
        Vec::new()
    }

    /// Platform permissions to obtain *before* running (e.g. `RECORD_AUDIO`).
    fn required_permissions(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// True if the service must keep working with the screen off or the app in the background (e.g. the
    /// `listener`'s microphone). Any activity holding one runs under a platform background session
    /// (on Android, a persistent notification; in a browser, the screen wake lock): see `next_runtime`.
    fn requires_foreground(&self) -> bool {
        false
    }

    /// Slots for nested steps: non-empty means a *block* service (e.g. `loop`). The editor then renders
    /// blocks, and `execute` receives a [`BlockRunner`] in [`ExecutionContext::block`].
    fn slots(&self) -> Vec<SlotSpec> {
        Vec::new()
    }

    /// True when the service returns a value worth storing in a step's `output_variable` (`clock`
    /// returns a timestamp, `wait` returns nothing). The editor offers the output field only for these,
    /// and the generated documentation says so.
    fn has_output(&self) -> bool {
        false
    }

    /// True (the default) if the service can be added on its own, anywhere. False for a "child" service
    /// (e.g. `case`) that only makes sense in a slot which accepts it explicitly ([`SlotSpec::accepts`]):
    /// the editor then keeps it out of the general service lists.
    fn standalone(&self) -> bool {
        true
    }

    /// Static, service-specific checks on step `call` (before saving or running).
    fn validate(&self, _call: &ServiceCall) -> Vec<StepCheck> {
        Vec::new()
    }

    /// Variables this block defines *only inside* its slots (e.g. a loop index): visible to the nested
    /// steps, removed (or restored) on the way out.
    fn scoped_variables(&self, _call: &ServiceCall) -> BTreeSet<String> {
        BTreeSet::new()
    }

    /// *Global* variables step `call` defines on top of its `output_variable` (e.g. the target of the
    /// `set` service): visible to later steps. Must match the [`ServiceOutput::variables`] returned at
    /// run time.
    fn defined_variables(&self, _call: &ServiceCall) -> BTreeSet<String> {
        BTreeSet::new()
    }

    /// *Optional* — checks the downloadable resources step `call` needs to work (e.g. the `listener`'s
    /// offline language pack). On "Enregistrer" the editor asks every step of the activity; if the
    /// result holds at least one resource *or* one error, it opens a pop-up: resources are offered for
    /// download, errors are shown in red.
    ///
    /// By default: [`DownloadCheck::none`]. A service with nothing to download implements *nothing*; the
    /// editor knows no service in particular.
    ///
    /// What to return:
    ///  - a [`super::DownloadableResource`] only when it is genuinely missing *and* downloadable (never
    ///    offer what `download` will not be able to obtain);
    ///  - a [`super::DownloadCheckError`] when something is wrong *and the user can act on it*: pick the
    ///    right kind, a stable code and, for a bad parameter, its name;
    ///  - [`DownloadCheck::none`] when there is nothing to say: resource already installed, check
    ///    irrelevant on this device, or answer unknown at edit time (e.g. a parameter that depends on
    ///    another step's output).
    ///
    /// Constraints: it must be fast (the "Enregistrer" button waits for the answer, so plan a deadline)
    /// and download nothing itself. It may be called again as-is if the user picks "Réessayer".
    ///
    /// `globals` holds the activity's global variables (name to value), to resolve a parameter such as
    /// `$LANGUE`.
    async fn optional_downloads(&self, _call: &ServiceCall, _globals: &BTreeMap<String, String>) -> DownloadCheck {
        DownloadCheck::none()
    }

    /// Runs the service. It must be *cancel-safe*: dropping the future (the "Arrêter" button) has to
    /// release the microphone or the speaker right away.
    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput>;

    /// Frees heavy resources (speech synthesis, recognizer...). Called when the run screen closes.
    fn release(&self) {}
}
