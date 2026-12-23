//! The events the engine emits while running an activity.

use crate::service::NextError;

/// Emitted by [`super::ActivityEngine::run`]: the UI only has to observe them. A step is identified by
/// its `id`, not its rank: with blocks, one step may run several times (a loop).
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionEvent {
    /// `total_steps` counts every defined step, blocks and nested steps included.
    Started {
        total_steps: usize,
    },
    StepStarted {
        step_id: String,
        service_id: String,
    },
    StepSucceeded {
        step_id: String,
        output: Option<String>,
    },
    StepFailed {
        step_id: String,
        error: NextError,
        /// True if the failure comes from a nested step (the parent block "fails" in cascade).
        nested: bool,
        /// True if the engine is *now waiting* for the failure handler's decision: the step may be run
        /// again ([`super::FailureDecision::Resume`]). False for a failure the engine does not offer to
        /// resume: in cascade, absorbed by an enclosing block (e.g. a `retry` that will try again), or
        /// with no handler at all.
        resumable: bool,
    },
    /// Iteration `iteration` (1, 2, ...) of block `step_id` begins: its nested steps go back to pending.
    IterationStarted {
        step_id: String,
        iteration: usize,
    },
    Finished {
        success: bool,
    },
}
