//! What the caller decides when a step fails for good.

use async_trait::async_trait;

use crate::model::ServiceCall;
use crate::service::NextError;

/// A step has just failed and nothing will absorb it: `step` raised `error`.
#[derive(Debug, Clone)]
pub struct StepFailure {
    pub step: ServiceCall,
    pub error: NextError,
}

/// What the caller decides after a final failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureDecision {
    /// Run the failed step's service again, in place, then carry on with the activity.
    Resume,
    /// Give up: the failure propagates as usual (parent blocks fail, the activity stops).
    Stop,
}

/// Called by [`super::ActivityEngine::run`] *at the very moment* of a final failure, before the error
/// climbs back through the blocks.
///
/// This is what makes resuming reliable in every situation: a running loop, `retry` or `match` keeps its
/// state (iteration number, attempt, local variables...) because its future is simply suspended while
/// `on_failure` waits. Resuming means running the step's service again, rebuilding nothing.
///
/// The implementation may wait as long as it needs (typically until the user taps); it must stay
/// cancel-safe. With no handler, the engine stops at the first error, as it always did.
#[async_trait]
pub trait FailureHandler: Send + Sync {
    async fn on_failure(&self, failure: StepFailure) -> FailureDecision;
}
