//! The services Next ships with.
//!
//! Adding a service is two steps: write a type that implements [`next_core::service::NextService`], and
//! add one line to [`all_services`]. Nothing else changes: the registry, the editor and the engine
//! discover it on their own.

mod bi_service;
mod case;
mod clock;
mod condition;
mod dashboard;
mod exception;
mod listener;
mod loop_service;
mod match_service;
mod retry;
mod set;
mod speaker;
mod vibrate;
mod wait;

use std::sync::Arc;

use next_core::bi::{BiRepository, DashboardEvaluator};
use next_core::service::NextService;
use next_core::time::Clock;

pub use bi_service::BiService;
pub use case::CaseService;
pub use clock::ClockService;
pub use condition::ConditionService;
pub use dashboard::{DashBoardService, DashboardSource};
pub use exception::ExceptionService;
pub use listener::{ListenerDeps, ListenerService};
pub use loop_service::LoopService;
pub use match_service::MatchService;
pub use retry::RetryService;
pub use set::SetService;
pub use speaker::SpeakerService;
pub use vibrate::VibrateService;
pub use wait::WaitService;

/// Everything the app and the services need from outside the core.
pub struct ServiceDeps {
    pub clock: Arc<dyn Clock>,
    pub bi: Arc<dyn BiRepository>,
    pub dashboards: Arc<dyn DashboardSource>,
    pub evaluator: Arc<DashboardEvaluator>,
    pub speech: Arc<dyn next_platform::SpeechSynthesizer>,
    pub vibration: Arc<dyn next_platform::Vibrator>,
    pub listener: Arc<listener::ListenerDeps>,
}

/// Every bundled service, in the order they were written. **Register a new service here**, with one
/// line.
pub fn all_services(deps: &ServiceDeps) -> Vec<Arc<dyn NextService>> {
    vec![
        Arc::new(ClockService::new(Arc::clone(&deps.clock))),
        Arc::new(WaitService),
        Arc::new(ConditionService::new(Arc::clone(&deps.clock))),
        Arc::new(SetService::new(Arc::clone(&deps.clock))),
        Arc::new(LoopService),
        Arc::new(MatchService::new(Arc::clone(&deps.clock))),
        Arc::new(CaseService::new(Arc::clone(&deps.clock))),
        Arc::new(RetryService),
        Arc::new(ExceptionService),
        Arc::new(BiService::new(Arc::clone(&deps.bi))),
        Arc::new(DashBoardService::new(
            Arc::clone(&deps.dashboards),
            Arc::clone(&deps.evaluator),
        )),
        Arc::new(SpeakerService::new(Arc::clone(&deps.speech))),
        Arc::new(VibrateService::new(
            Arc::clone(&deps.vibration),
            Arc::clone(&deps.clock),
        )),
        Arc::new(ListenerService::new(Arc::clone(&deps.listener))),
    ]
}
