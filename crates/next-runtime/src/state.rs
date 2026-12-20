//! What the run screen, and the persistent notification, show of a run.

/// Where a step is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepStatus {
    #[default]
    Pending,
    Running,
    Done,
    Failed,
}

/// What a row of the run screen stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowKind {
    /// A step.
    #[default]
    Step,
    /// The header of a block's slot ("Répéter", "Arrêter quand").
    Slot,
}

/// One row of the run screen. A block's steps are **flattened** with their [`StepState::depth`]
/// (the indentation): a block is followed by its slot headers and their steps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepState {
    pub id: String,
    pub label: String,
    pub params: String,
    pub depth: usize,
    pub kind: RowKind,
    /// The hierarchical number (`2`, `2.1`...).
    pub number: String,
    pub status: StepStatus,
    pub detail: Option<String>,
    /// For a repeating block: the iteration under way (1, 2, ...).
    pub iteration: Option<usize>,
    /// True when the run is paused on this step's failure: the "Reprendre ici" button is offered.
    pub resumable: bool,
}

/// The state of the current run (or of the last one). Observed by the run screen and the notification.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunState {
    pub activity_id: Option<String>,
    pub activity_name: String,
    pub steps: Vec<StepState>,
    pub running: bool,
    /// True when the run is protected by a background session (screen off, app in the background).
    pub in_background: bool,
    pub message: Option<String>,
}

impl RunState {
    /// True when the run is waiting for the user to resume (or give up on) the failed step.
    pub fn awaiting_resume(&self) -> bool {
        self.running && self.steps.iter().any(|step| step.resumable)
    }

    /// The short text of the persistent notification: the chain of running steps, e.g. "Loop #3 › Listener".
    pub fn progress_text(&self) -> String {
        if let Some(failed) = self.steps.iter().find(|step| step.resumable) {
            if self.running {
                return format!("En pause : « {} » a échoué", failed.label);
            }
        }
        let active: Vec<String> = self
            .steps
            .iter()
            .filter(|step| step.kind == RowKind::Step && step.status == StepStatus::Running)
            .map(|step| match step.iteration {
                Some(iteration) => format!("{} #{iteration}", step.label),
                None => step.label.clone(),
            })
            .collect();
        if !active.is_empty() {
            active.join(" › ")
        } else if self.running {
            "En cours…".to_string()
        } else {
            self.message.clone().unwrap_or_else(|| "Terminé".to_string())
        }
    }

    /// Applies `transform` to the row carrying `id`.
    pub(crate) fn with_step(&mut self, id: &str, transform: impl FnOnce(&mut StepState)) {
        if let Some(step) = self.steps.iter_mut().find(|step| step.id == id) {
            transform(step);
        }
    }

    /// No step waits for a decision any more (resume asked for, given up on, run finished or cancelled).
    pub(crate) fn clear_resumable(&mut self) {
        for step in self.steps.iter_mut().filter(|step| step.resumable) {
            step.resumable = false;
        }
    }

    /// Iteration `iteration` of a block begins: remember the number and put everything nested inside it
    /// (the following, deeper rows) back to pending, so each turn displays cleanly.
    pub(crate) fn start_iteration(&mut self, id: &str, iteration: usize) {
        let Some(start) = self.steps.iter().position(|step| step.id == id) else {
            return;
        };
        let depth = self.steps[start].depth;
        let mut end = start + 1;
        while end < self.steps.len() && self.steps[end].depth > depth {
            end += 1;
        }
        self.steps[start].iteration = Some(iteration);
        for step in &mut self.steps[start + 1..end] {
            step.status = StepStatus::Pending;
            step.detail = None;
            step.iteration = None;
            step.resumable = false;
        }
    }
}
