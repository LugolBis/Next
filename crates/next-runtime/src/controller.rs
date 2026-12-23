//! The single owner of the running activity.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use next_core::engine::{ActivityEngine, ExecutionEvent, FailureDecision, FailureHandler, StepFailure};
use next_core::model::{Activity, SlotRow, StepRow, StepTree, TreeRow};
use next_core::registry::ServiceRegistry;
use next_platform::background::BackgroundSession;
use tokio::sync::{mpsc, oneshot, watch};

use crate::state::{RowKind, RunState, StepState, StepStatus};

/// What "Arrêter" says when the user did not give a reason.
const DEFAULT_STOP_REASON: &str = "Exécution interrompue.";

/// The **single** owner of an activity run (one at a time). Unlike a screen, it outlives it: that is
/// what lets a run carry on with the screen off.
///
/// If the activity holds a `requires_foreground` service (`listener`, say), the controller starts a
/// background session (persistent notification, microphone type, wake lock) for the length of the run
/// and stops it at the end. Otherwise the run is bound to the screen (see [`RunController::stop_if_screen_bound`]).
///
/// **Resuming after an error.** When a step fails for good, the engine pauses right there (see
/// [`FailureHandler`]): the run stays "running" but the failed step offers "Reprendre ici"
/// ([`RunController::resume`]). "Arrêter" ([`RunController::stop`]) gives up and lets the failure
/// unfold as it used to. The pause lives in memory: it does not survive the process (no more than the
/// run itself does).
pub struct RunController {
    engine: Arc<ActivityEngine>,
    registry: Arc<ServiceRegistry>,
    background: Arc<dyn BackgroundSession>,
    state: Arc<watch::Sender<RunState>>,
    pending: Arc<PendingDecision>,
    jobs: Mutex<Jobs>,
}

/// The run task and the counter that stops a cancelled run from disturbing the next one.
#[derive(Default)]
struct Jobs {
    job: Option<next_core::task::Task>,
    /// Fires to cancel the current run: dropping the engine's future *is* the cancellation.
    cancel: Option<oneshot::Sender<()>>,
    current_run: u64,
}

/// The decision the paused run is waiting for; `None` when it is not paused.
#[derive(Default)]
struct PendingDecision {
    slot: Mutex<Option<oneshot::Sender<FailureDecision>>>,
}

impl PendingDecision {
    /// Hands the decision over, if one is being waited for. Returns true when it was.
    fn settle(&self, decision: FailureDecision) -> bool {
        let sender = self.slot.lock().expect("pending decision").take();
        match sender {
            Some(sender) => sender.send(decision).is_ok(),
            None => false,
        }
    }

    fn clear(&self) {
        *self.slot.lock().expect("pending decision") = None;
    }

    fn is_waiting(&self) -> bool {
        self.slot.lock().expect("pending decision").is_some()
    }
}

/// Called by the engine on a final failure: waits for [`RunController::resume`] or
/// [`RunController::stop`] (or for the run to be cancelled, which drops this future).
struct ControllerFailureHandler {
    pending: Arc<PendingDecision>,
}

#[async_trait]
impl FailureHandler for ControllerFailureHandler {
    async fn on_failure(&self, _failure: StepFailure) -> FailureDecision {
        let (sender, receiver) = oneshot::channel();
        *self.pending.slot.lock().expect("pending decision") = Some(sender);
        // A dropped sender (a new run clearing the slot) reads as giving up, never as a resume.
        receiver.await.unwrap_or(FailureDecision::Stop)
    }
}

impl RunController {
    pub fn new(
        engine: Arc<ActivityEngine>,
        registry: Arc<ServiceRegistry>,
        background: Arc<dyn BackgroundSession>,
    ) -> Arc<Self> {
        let (state, _) = watch::channel(RunState::default());
        Arc::new(Self {
            engine,
            registry,
            background,
            state: Arc::new(state),
            pending: Arc::new(PendingDecision::default()),
            jobs: Mutex::new(Jobs::default()),
        })
    }

    /// The current run state.
    pub fn state(&self) -> RunState {
        self.state.borrow().clone()
    }

    /// A receiver the screen and the notification observe.
    pub fn subscribe(&self) -> watch::Receiver<RunState> {
        self.state.subscribe()
    }

    /// True when any step — nested in a block included — needs the background.
    pub fn needs_foreground(&self, activity: &Activity) -> bool {
        StepTree::all_steps(&activity.steps).into_iter().any(|step| {
            self.registry
                .find(&step.service_id)
                .is_some_and(|service| service.requires_foreground())
        })
    }

    /// An activity's rows "pending" (what is shown before and during a run): steps **and** slot headers,
    /// flattened with their depth.
    pub fn steps_of(&self, activity: &Activity) -> Vec<StepState> {
        let registry = Arc::clone(&self.registry);
        let slots_of = move |id: &str| {
            registry
                .find(id)
                .map(|service| service.slots().to_vec())
                .unwrap_or_default()
        };
        StepTree::flatten(&activity.steps, &slots_of, false)
            .into_iter()
            .filter_map(|row| match row {
                TreeRow::Step(StepRow {
                    step, depth, number, ..
                }) => Some(StepState {
                    label: self.registry.name_of(&step.service_id),
                    params: step
                        .params
                        .iter()
                        .map(|(key, value)| format!("{key}={value}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                    id: step.id,
                    depth,
                    number,
                    ..StepState::default()
                }),
                TreeRow::Slot(SlotRow { owner, spec, depth }) => Some(StepState {
                    // Le nom du slot ne suffit pas : « body » est celui de Loop, de Case et de Retry, donc
                    // deux blocs de la même activity donnent deux lignes de même identifiant. Dioxus refuse
                    // deux frères de même `key` et l'application s'arrête net. L'éditeur préfixe déjà par le
                    // bloc propriétaire ; la ligne d'exécution fait pareil.
                    id: format!("{}/{}", owner.id, spec.name),
                    label: spec.label.clone(),
                    depth,
                    kind: RowKind::Slot,
                    ..StepState::default()
                }),
                TreeRow::Add(_) => None,
            })
            .collect()
    }

    /// Starts `activity`; false when a run is already under way.
    pub fn start(self: &Arc<Self>, activity: Activity) -> bool {
        let mut jobs = self.jobs.lock().expect("jobs");
        if self.state.borrow().running {
            return false;
        }
        let background = self.needs_foreground(&activity);
        jobs.current_run += 1;
        let my_run = jobs.current_run;
        self.pending.clear();
        // `send_replace`, not `send`: a `watch` send fails while nobody is listening, and the run state
        // has to be right even before the screen subscribes.
        self.state.send_replace(RunState {
            activity_id: Some(activity.id.clone()),
            activity_name: activity.name.clone(),
            steps: self.steps_of(&activity),
            running: true,
            in_background: background,
            message: None,
        });

        if background {
            if let Err(error) = self.background.start(&activity.id, &activity.name) {
                let mut state = self.state.borrow().clone();
                state.running = false;
                state.message = Some(format!("Impossible de démarrer le service d'arrière-plan : {error}"));
                self.state.send_replace(state);
                return true;
            }
        }

        let previous = jobs.job.take();
        let previous_cancel = jobs.cancel.take();
        let (cancel, mut cancelled) = oneshot::channel();
        jobs.cancel = Some(cancel);

        let controller = Arc::clone(self);
        jobs.job = Some(next_core::task::spawn(async move {
            // The previous run frees the microphone and the voice before the new one starts.
            if let Some(cancel) = previous_cancel {
                let _ = cancel.send(());
            }
            if let Some(previous) = previous {
                let _ = previous.await;
            }

            let (events, mut incoming) = mpsc::unbounded_channel();
            let handler: Arc<dyn FailureHandler> = Arc::new(ControllerFailureHandler {
                pending: Arc::clone(&controller.pending),
            });
            let engine = Arc::clone(&controller.engine);
            let state = Arc::clone(&controller.state);
            let background_session = Arc::clone(&controller.background);

            let run = engine.run(activity, Some(handler), events);
            let pump = async {
                while let Some(event) = incoming.recv().await {
                    // Un run annulé n'a plus rien à dire : sans ce garde, les événements que le moteur
                    // émet entre l'annulation et l'abandon de sa future écrasent le message laissé par
                    // `cancel_run` — « Activity arrêtée sur une erreur. » à la place de l'interruption.
                    if controller.jobs.lock().expect("jobs").current_run != my_run {
                        break;
                    }
                    let mut next = state.borrow().clone();
                    reduce(&mut next, event);
                    if background_session.is_running() {
                        background_session.update(&next.progress_text());
                    }
                    state.send_replace(next);
                }
            };

            tokio::select! {
                biased;
                // Dropping the engine's future here is exactly what cancelling the Kotlin coroutine did.
                _ = &mut cancelled => {}
                _ = async { tokio::join!(run, pump) } => {}
            }

            controller.registry.release_all();
            let mut jobs = controller.jobs.lock().expect("jobs");
            if jobs.current_run == my_run {
                controller.pending.clear();
                jobs.cancel = None;
                let mut state = controller.state.borrow().clone();
                if state.running {
                    state.running = false;
                    controller.state.send_replace(state);
                }
                if background {
                    controller.background.stop();
                }
            }
        }));
        true
    }

    /// The "Arrêter" button and the notification's action. Paused on an error this means **giving up on
    /// resuming**: the engine unfolds the failure as usual (parent blocks fail, "Activity arrêtée sur une
    /// erreur") instead of cutting the run short.
    pub fn stop(&self) {
        self.stop_with(DEFAULT_STOP_REASON);
    }

    /// [`RunController::stop`] with the message the run screen shows.
    pub fn stop_with(&self, reason: &str) {
        if self.pending.is_waiting() {
            let mut state = self.state.borrow().clone();
            state.clear_resumable();
            self.state.send_replace(state);
            if self.pending.settle(FailureDecision::Stop) {
                return;
            }
        }
        self.cancel_run(reason);
    }

    /// Runs the failed step's service again (the "Reprendre ici" button): the activity carries on from
    /// there, in the same run, with its variables, its loops and its attempts intact. False when there is
    /// nothing to resume.
    pub fn resume(&self) -> bool {
        if !self.pending.is_waiting() {
            return false;
        }
        // The button disappears at once (no double tap).
        let mut state = self.state.borrow().clone();
        state.clear_resumable();
        self.state.send_replace(state);
        self.pending.settle(FailureDecision::Resume)
    }

    /// Stops at once, whatever the situation (paused included): the engine's future is dropped.
    fn cancel_run(&self, reason: &str) {
        // L'ordre compte. Le signal part d'abord : le `select!` étant `biased`, la future du moteur est
        // abandonnée dès que la tâche est repolled, donc l'étape en pause ne reprend pas et celles qui
        // suivent ne sont jamais atteintes. Réveiller l'étape d'abord — ce que fait `pending.clear()`,
        // puisqu'un `sender` relâché se lit comme un abandon — laissait le moteur dérouler l'échec et
        // courir contre l'annulation : sur une machine chargée, c'était lui qui gagnait.
        {
            let mut jobs = self.jobs.lock().expect("jobs");
            jobs.current_run += 1;
            if let Some(cancel) = jobs.cancel.take() {
                let _ = cancel.send(());
            }
        }
        self.pending.clear();
        let mut state = self.state.borrow().clone();
        if state.running {
            state.running = false;
            state.message = Some(reason.to_string());
            for step in state.steps.iter_mut().filter(|step| step.status == StepStatus::Running) {
                step.status = StepStatus::Pending;
            }
            state.clear_resumable();
            self.state.send_replace(state);
        }
        self.background.stop();
    }

    /// Stops `activity_id`'s run if it is bound to the screen (no background session).
    pub fn stop_if_screen_bound(&self, activity_id: &str) {
        let state = self.state.borrow().clone();
        if state.running && state.activity_id.as_deref() == Some(activity_id) && !state.in_background {
            self.cancel_run(DEFAULT_STOP_REASON);
        }
    }

    /// Reports a fatal error raised by the background session (Android refusing the start).
    pub fn fail(&self, message: &str) {
        self.cancel_run(message);
    }
}

/// Folds one engine event into the run state.
fn reduce(state: &mut RunState, event: ExecutionEvent) {
    match event {
        ExecutionEvent::Started { .. } => {}
        ExecutionEvent::StepStarted { step_id, .. } => state.with_step(&step_id, |step| {
            step.status = StepStatus::Running;
            step.detail = None;
            step.resumable = false;
        }),
        ExecutionEvent::StepSucceeded { step_id, output } => state.with_step(&step_id, |step| {
            step.status = StepStatus::Done;
            step.detail = output.map(|output| format!("Sortie : {output}"));
        }),
        ExecutionEvent::StepFailed {
            step_id,
            error,
            nested,
            resumable,
        } => state.with_step(&step_id, |step| {
            step.status = StepStatus::Failed;
            step.detail = Some(if nested {
                "↳ une étape imbriquée a échoué".to_string()
            } else {
                error.to_string()
            });
            step.resumable = resumable;
        }),
        ExecutionEvent::IterationStarted { step_id, iteration } => state.start_iteration(&step_id, iteration),
        ExecutionEvent::Finished { success } => {
            state.clear_resumable();
            state.running = false;
            state.message = Some(
                if success {
                    "Activity terminée."
                } else {
                    "Activity arrêtée sur une erreur."
                }
                .to_string(),
            );
        }
    }
}
