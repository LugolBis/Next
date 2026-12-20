//! What the service tests share: an engine over the real services, and the events it emitted.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use next_core::engine::{
    ActivityEngine, ActivityValidator, ExecutionEvent, FailureDecision, FailureHandler, StepFailure,
};
use next_core::model::{Activity, ServiceCall, Variable};
use next_core::permission::AllowAll;
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextService};
use next_core::time::{Clock, FixedClock};
use tokio::sync::mpsc;

/// 2026-11-28T13:00:00Z, the instant the service tests are written against.
pub const NOW_MILLIS: i64 = 1_795_870_800_000;

pub fn fixed_clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at_millis(NOW_MILLIS))
}

/// An engine over `services`, every permission granted, on a fixed clock.
pub fn engine_of(services: Vec<Arc<dyn NextService>>, clock: Arc<dyn Clock>) -> Arc<ActivityEngine> {
    Arc::new(ActivityEngine::with_clock(
        Arc::new(ServiceRegistry::new(services)),
        Arc::new(AllowAll),
        clock,
    ))
}

/// The events of one run, in order.
pub struct Events(pub Vec<ExecutionEvent>);

impl Events {
    pub async fn of(
        engine: &Arc<ActivityEngine>,
        activity: Activity,
        on_failure: Option<Arc<dyn FailureHandler>>,
    ) -> Self {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        engine.run(activity, on_failure, sender).await;
        let mut events = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            events.push(event);
        }
        Self(events)
    }

    /// True when the run finished successfully.
    pub fn ok(&self) -> bool {
        self.0.last() == Some(&ExecutionEvent::Finished { success: true })
    }

    pub fn finished_with(&self, success: bool) -> bool {
        self.0.last() == Some(&ExecutionEvent::Finished { success })
    }

    pub fn failures(&self) -> Vec<(&String, &NextError, bool, bool)> {
        self.0
            .iter()
            .filter_map(|event| match event {
                ExecutionEvent::StepFailed {
                    step_id,
                    error,
                    nested,
                    resumable,
                } => Some((step_id, error, *nested, *resumable)),
                _ => None,
            })
            .collect()
    }

    /// The error of the first failure that is not a cascade, i.e. the one that really happened.
    pub fn failure(&self) -> NextError {
        self.failures()
            .into_iter()
            .find(|(_, _, nested, _)| !nested)
            .map(|(_, error, _, _)| error.clone())
            .expect("un échec attendu")
    }

    /// The output of the first step that succeeded.
    pub fn first_output(&self) -> Option<String> {
        self.0.iter().find_map(|event| match event {
            ExecutionEvent::StepSucceeded { output, .. } => Some(output.clone()),
            _ => None,
        })?
    }

    /// The output of step `step_id`, which must have succeeded exactly once.
    pub fn output_of(&self, step_id: &str) -> Option<String> {
        let mut found = self.0.iter().filter_map(|event| match event {
            ExecutionEvent::StepSucceeded { step_id: id, output } if id == step_id => Some(output.clone()),
            _ => None,
        });
        let output = found.next().expect("l'étape a réussi");
        assert!(found.next().is_none(), "une seule réussite attendue");
        output
    }

    /// The iteration numbers of every `IterationStarted`, in order.
    pub fn iterations(&self) -> Vec<usize> {
        self.0
            .iter()
            .filter_map(|event| match event {
                ExecutionEvent::IterationStarted { iteration, .. } => Some(*iteration),
                _ => None,
            })
            .collect()
    }

    /// The kind of each event about step `step_id`, as a readable name.
    pub fn cycle_of(&self, step_id: &str) -> Vec<&'static str> {
        self.0
            .iter()
            .filter_map(|event| match event {
                ExecutionEvent::StepStarted { step_id: id, .. } if id == step_id => Some("StepStarted"),
                ExecutionEvent::StepSucceeded { step_id: id, .. } if id == step_id => Some("StepSucceeded"),
                ExecutionEvent::StepFailed { step_id: id, .. } if id == step_id => Some("StepFailed"),
                _ => None,
            })
            .collect()
    }
}

/// An activity named `t` made of `steps`.
pub fn activity(steps: Vec<ServiceCall>) -> Activity {
    Activity {
        steps,
        ..Activity::named("t")
    }
}

/// The same, with global variables.
pub fn activity_with(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> Activity {
    Activity {
        variables,
        steps,
        ..Activity::named("t")
    }
}

/// The validator's messages for an activity made of `steps`.
pub fn issues(
    registry: &ServiceRegistry,
    variables: Vec<Variable>,
    steps: Vec<ServiceCall>,
) -> Vec<next_core::engine::ValidationIssue> {
    ActivityValidator::validate(&activity_with(variables, steps), registry)
}

/// A handler that answers the failures in order, then stops: what the Kotlin test's deque did.
pub struct Decisions {
    answers: Mutex<std::collections::VecDeque<FailureDecision>>,
    asked: Arc<Mutex<Vec<StepFailure>>>,
}

impl Decisions {
    pub fn new(answers: Vec<FailureDecision>) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers.into_iter().collect()),
            asked: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Every failure the engine asked about.
    pub fn asked(&self) -> Arc<Mutex<Vec<StepFailure>>> {
        Arc::clone(&self.asked)
    }
}

#[async_trait::async_trait]
impl FailureHandler for Decisions {
    async fn on_failure(&self, failure: StepFailure) -> FailureDecision {
        self.asked.lock().expect("asked").push(failure);
        self.answers
            .lock()
            .expect("answers")
            .pop_front()
            .unwrap_or(FailureDecision::Stop)
    }
}
