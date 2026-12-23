//! The rows the run screen draws, and the one invariant Dioxus enforces on them: the `key` of keyed
//! siblings must be unique.
//!
//! The run screen draws one `RunRow { key: "{row.id}" }` per row of [`RunController::steps_of`]. When
//! two rows carry the same id, Dioxus panics on the next diff — "keyed siblings must each have a
//! unique key" — and the whole app dies. Slot rows used to be keyed on the slot's *name* alone, which
//! every block shares ("body"), so the two demos with nested blocks killed the app on "Démarrer".

use std::sync::Arc;

use next_core::engine::ActivityEngine;
use next_core::model::{Activity, SampleActivities};
use next_core::permission::AllowAll;
use next_core::registry::ServiceRegistry;
use next_core::service::NextService;
use next_core::time::{Clock, FixedClock};
use next_platform::background::NoBackgroundSession;
use next_runtime::RunController;
use next_services::{
    CaseService, ConditionService, LoopService, MatchService, RetryService, SetService, SpeakerService, WaitService,
};

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at_millis(1_795_870_800_000))
}

/// A controller over the blocks the demos use.
fn controller() -> Arc<RunController> {
    let registry = Arc::new(ServiceRegistry::new(vec![
        Arc::new(LoopService) as Arc<dyn NextService>,
        Arc::new(ConditionService::new(clock())),
        Arc::new(SetService::new(clock())),
        Arc::new(MatchService::new(clock())),
        Arc::new(CaseService::new(clock())),
        Arc::new(RetryService),
        Arc::new(WaitService),
        Arc::new(SpeakerService::new(Arc::new(next_platform::speech::NoSpeech))),
    ]));
    let engine = Arc::new(ActivityEngine::new(Arc::clone(&registry), Arc::new(AllowAll)));
    RunController::new(engine, registry, Arc::new(NoBackgroundSession))
}

/// The ids of `activity`'s rows that appear more than once.
fn duplicated_ids(controller: &Arc<RunController>, activity: &Activity) -> Vec<String> {
    let rows = controller.steps_of(activity);
    let mut seen = std::collections::BTreeMap::new();
    for row in &rows {
        *seen.entry(row.id.clone()).or_insert(0usize) += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn every_demo_draws_rows_with_unique_keys() {
    let controller = controller();
    for activity in SampleActivities::all() {
        let duplicates = duplicated_ids(&controller, &activity);
        assert!(
            duplicates.is_empty(),
            "« {} » répète les identifiants {duplicates:?} : Dioxus refuse deux frères de même clé et \
             l'application se termine sur « Démarrer ».",
            activity.name
        );
    }
}
