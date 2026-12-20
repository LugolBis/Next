//! The activity editor: the details, the global variables, then the sequence of steps **as blocks**.
//!
//! A "block" service (Loop, say) shows its slots ("Répéter", "Arrêter quand") with their own steps,
//! indented and joined by a coloured rail; each slot has its own "add a step" button. Every step may be
//! collapsed on its own, and a JSON file may be imported from the device.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use dioxus::core::Task;
use dioxus::prelude::*;
use next_core::engine::{ActivityValidator, ScopeWalker, ValidationIssue};
use next_core::expr::{ExpressionParser, EXPRESSION_HELP};
use next_core::model::{Activity, MoveTarget, ServiceCall, StepRow, StepTree, TreeRow, Variable};
use next_core::registry::ServiceRegistry;
use next_core::service::{DownloadableResource, ParamSpec};

use crate::components::{BlockRow, Dialog, Dropdown, Pinned, TextField, Toast, TopBar};
use crate::nav::Nav;
use crate::screens::downloads::{collect_checks, DownloadIssue, DownloadPrompt, DownloadStatus};
use crate::state::AppState;

/// How long a step stays highlighted after it moves.
const HIGHLIGHT_MS: u64 = 900;

#[component]
pub fn ActivityEditorScreen(activity_id: Option<String>) -> Element {
    let state = use_context::<AppState>();
    let mut nav = use_context::<Nav>();
    let registry = state.registry().clone();

    // Shared with the children that need the tree (the move targets, the services a slot accepts).
    let mut draft = use_context_provider(|| Signal::new(Option::<Activity>::None));
    let issues = use_signal(Vec::<ValidationIssue>::new);
    let visible_variables = use_signal(BTreeMap::<String, Vec<String>>::new);
    let mut show_issues = use_signal(|| false);
    let mut collapsed = use_signal(BTreeSet::<String>::new);
    let moved_step = use_signal(|| Option::<String>::None);
    let mut message = use_signal(|| Option::<String>::None);
    let mut import_files = use_signal(|| Option::<Vec<String>>::None);
    let mut checking = use_signal(|| false);
    let mut prompt = use_signal(|| Option::<DownloadPrompt>::None);
    let mut resources = use_signal(HashMap::<String, DownloadableResource>::new);
    let mut work = use_signal(|| Option::<Task>::None);
    let is_new = activity_id.is_none();

    use_future({
        let state = state.clone();
        let id = activity_id.clone();
        move || {
            let state = state.clone();
            let id = id.clone();
            async move {
                let existing = match &id {
                    Some(id) => state.activities().get(id).await,
                    None => None,
                };
                let started = existing.unwrap_or_else(|| Activity::named(""));
                analyze(&started, state.registry(), issues, visible_variables);
                draft.set(Some(started));
            }
        }
    });

    let Some(current) = draft() else {
        return rsx! {
            div { class: "screen",
                TopBar { title: "Activity".to_string(), actions: rsx! {} }
                div { class: "centered", div { class: "spinner" } }
            }
        };
    };

    // Saving: validate, then ask every service what it still needs ([`NextService::optional_downloads`]).
    let save = {
        let state = state.clone();
        move |_| {
            if checking() || prompt().is_some() {
                return;
            }
            let Some(mut activity) = draft() else { return };
            activity.name = activity.name.trim().to_string();
            let found = ActivityValidator::validate(&activity, state.registry());
            if !ActivityValidator::blocking(&found).is_empty() {
                show_issues.set(true);
                return;
            }
            checking.set(true);
            let state = state.clone();
            let task = spawn(async move {
                check_then_save(state, activity, checking, prompt, resources, nav).await;
            });
            work.set(Some(task));
        }
    };

    let slots_of = {
        let registry = registry.clone();
        move |id: &str| registry.find(id).map(|service| service.slots()).unwrap_or_default()
    };
    let rows = StepTree::flatten(&current.steps, &slots_of, true);
    let max_depth = rows.iter().map(TreeRow::depth).max().unwrap_or(0);
    let visible_issues: Vec<ValidationIssue> = issues()
        .into_iter()
        .filter(|issue| show_issues() || issue.warning)
        .collect();
    let global_issues: Vec<ValidationIssue> = visible_issues
        .iter()
        .filter(|issue| issue.step_id.is_none())
        .cloned()
        .collect();
    // Deep blocks make the list wider than the screen; the rows that are not blocks stay put.
    let content_width = crate::components::block_row_width(max_depth, 320.0);

    rsx! {
        div { class: "screen",
            TopBar {
                title: if is_new { "Nouvelle activity".to_string() } else { "Modifier l'activity".to_string() },
                actions: rsx! {
                    button {
                        class: "text-button",
                        disabled: checking() || prompt().is_some(),
                        onclick: save,
                        "Enregistrer"
                    }
                },
            }
            div { class: "blocks",
                div { style: "min-width: {content_width}px;",
                    Pinned {
                        div { class: "column",
                            TextField {
                                label: "Nom de l'activity".to_string(),
                                value: current.name.clone(),
                                on_input: move |value: String| {
                                    edit(draft, issues, visible_variables, move |activity| activity.name = value.clone())
                                },
                            }
                            TextField {
                                label: "Description (facultative)".to_string(),
                                value: current.description.clone(),
                                multiline: true,
                                on_input: move |value: String| {
                                    edit(
                                        draft,
                                        issues,
                                        visible_variables,
                                        move |activity| activity.description = value.clone(),
                                    )
                                },
                            }
                            button {
                                class: "outlined",
                                onclick: {
                                    let state = state.clone();
                                    move |_| {
                                        let state = state.clone();
                                        spawn(async move {
                                            import_files.set(Some(json_files(&state).await));
                                        });
                                    }
                                },
                                "Importer depuis un fichier JSON"
                            }
                            div { class: "section-title", "Variables globales" }
                            for (index , variable) in current.variables.iter().cloned().enumerate() {
                                div { key: "{index}", class: "row",
                                    div { class: "grow",
                                        TextField {
                                            label: "Nom".to_string(),
                                            value: variable.name.clone(),
                                            on_input: move |value: String| {
                                                edit(
                                                    draft,
                                                    issues,
                                                    visible_variables,
                                                    move |activity| {
                                                        if let Some(slot) = activity.variables.get_mut(index) {
                                                            slot.name = value.clone();
                                                        }
                                                    },
                                                )
                                            },
                                        }
                                    }
                                    div { class: "grow",
                                        TextField {
                                            label: "Valeur".to_string(),
                                            value: variable.value.clone(),
                                            on_input: move |value: String| {
                                                edit(
                                                    draft,
                                                    issues,
                                                    visible_variables,
                                                    move |activity| {
                                                        if let Some(slot) = activity.variables.get_mut(index) {
                                                            slot.value = value.clone();
                                                        }
                                                    },
                                                )
                                            },
                                        }
                                    }
                                    button {
                                        class: "icon-button",
                                        aria_label: "Supprimer la variable",
                                        onclick: move |_| {
                                            edit(
                                                draft,
                                                issues,
                                                visible_variables,
                                                move |activity| {
                                                    if index < activity.variables.len() {
                                                        activity.variables.remove(index);
                                                    }
                                                },
                                            )
                                        },
                                        "🗑"
                                    }
                                }
                            }
                            button {
                                class: "outlined",
                                onclick: move |_| {
                                    edit(
                                        draft,
                                        issues,
                                        visible_variables,
                                        |activity| {
                                            let name = format!("VAR{}", activity.variables.len() + 1);
                                            activity.variables.push(Variable::new(name, ""));
                                        },
                                    )
                                },
                                "+ Ajouter une variable"
                            }
                            div { class: "section-title", "Séquence de services" }
                        }
                    }
                    for row in rows {
                        match row {
                            TreeRow::Step(step_row) => rsx! {
                                BlockRow { key: "{step_row.step.id}", depth: step_row.depth,
                                    StepCard {
                                        row: step_row.clone(),
                                        variables: visible_variables().get(&step_row.step.id).cloned().unwrap_or_default(),
                                        issues: visible_issues
                                            .iter()
                                            .filter(|issue| issue.step_id.as_deref() == Some(step_row.step.id.as_str()))
                                            .cloned()
                                            .collect::<Vec<_>>(),
                                        highlighted: moved_step() == Some(step_row.step.id.clone()),
                                        collapsed: collapsed().contains(&step_row.step.id),
                                        on_toggle: move |id: String| {
                                            let mut set = collapsed.write();
                                            if !set.remove(&id) {
                                                set.insert(id);
                                            }
                                        },
                                        on_change: move |updated: ServiceCall| {
                                            let id = updated.id.clone();
                                            edit(
                                                draft,
                                                issues,
                                                visible_variables,
                                                move |activity| {
                                                    activity.steps = StepTree::update(
                                                        &activity.steps,
                                                        &id,
                                                        &|_: &ServiceCall| updated.clone(),
                                                    );
                                                },
                                            );
                                        },
                                        on_move: move |(id , delta): (String, i32)| {
                                            move_step(draft, issues, visible_variables, moved_step, &id, delta);
                                        },
                                        on_move_to: move |(id , target): (String, MoveTarget)| {
                                            move_step_to(draft, issues, visible_variables, moved_step, &id, &target);
                                        },
                                        on_remove: move |id: String| {
                                            edit(
                                                draft,
                                                issues,
                                                visible_variables,
                                                move |activity| {
                                                    activity.steps = StepTree::remove(&activity.steps, &id);
                                                },
                                            )
                                        },
                                    }
                                }
                            },
                            TreeRow::Slot(slot_row) => rsx! {
                                BlockRow { key: "{slot_row.owner.id}/{slot_row.spec.name}", depth: slot_row.depth,
                                    div { class: "column", style: "gap: 0;",
                                        div { class: "slot-label", "{slot_row.spec.label.to_uppercase()}" }
                                        if !slot_row.spec.description.trim().is_empty() {
                                            div { class: "muted", "{slot_row.spec.description}" }
                                        }
                                    }
                                }
                            },
                            TreeRow::Add(add_row) => rsx! {
                                BlockRow {
                                    key: "{add_row.parent_id.clone().unwrap_or_default()}/{add_row.slot.clone().unwrap_or_default()}/add",
                                    depth: add_row.depth,
                                    AddStepButton {
                                        parent_id: add_row.parent_id.clone(),
                                        slot: add_row.slot.clone(),
                                        on_add: move |(parent, slot, service_id): (Option<String>, Option<String>, String)| {
                                            edit(
                                                draft,
                                                issues,
                                                visible_variables,
                                                move |activity| {
                                                    activity.steps = StepTree::append(
                                                        &activity.steps,
                                                        parent.as_deref(),
                                                        slot.as_deref(),
                                                        ServiceCall::new(service_id.clone()),
                                                    );
                                                },
                                            )
                                        },
                                    }
                                }
                            },
                        }
                    }
                    if !global_issues.is_empty() {
                        Pinned {
                            div { class: "column", style: "gap: 0.25rem; padding-top: 0.75rem;",
                                for issue in global_issues {
                                    IssueText { key: "{issue.message}", issue: issue.clone() }
                                }
                            }
                        }
                    }
                }
            }
        }
        match import_files() {
            Some(files) => rsx! {
                ImportDialog {
                    files,
                    on_pick: {
                        let state = state.clone();
                        move |name: String| {
                            import_files.set(None);
                            let state = state.clone();
                            spawn(async move {
                                let file = state.paths().root().join(&name);
                                match tokio::fs::read_to_string(&file).await {
                                    Err(error) => {
                                        message.set(Some(format!("Impossible de lire le fichier sélectionné. ({error})")));
                                    }
                                    Ok(text) => {
                                        match serde_json::from_str::<Activity>(&text) {
                                            Err(error) => message.set(Some(format!("Fichier JSON invalide : {error}"))),
                                            Ok(imported) => {
                                                // The draft keeps its identifier, so navigation does not break.
                                                edit(
                                                    draft,
                                                    issues,
                                                    visible_variables,
                                                    move |activity| {
                                                        let id = activity.id.clone();
                                                        *activity = imported.clone();
                                                        activity.id = id;
                                                    },
                                                );
                                                show_issues.set(false);
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    },
                    on_cancel: move |_| import_files.set(None),
                }
            },
            None => rsx! {},
        }
        match prompt() {
            Some(open) => rsx! {
                DownloadDialog {
                    prompt: open.clone(),
                    on_download: move |_| {
                        let task = spawn(async move { run_downloads(prompt, resources).await });
                        work.set(Some(task));
                    },
                    on_retry: {
                        let state = state.clone();
                        move |_| {
                            let Some(open) = prompt() else { return };
                            if open.busy() {
                                return;
                            }
                            if open.items.iter().any(|item| matches!(item.status, DownloadStatus::Failed(_))) {
                                let task = spawn(async move { run_downloads(prompt, resources).await });
                                work.set(Some(task));
                                return;
                            }
                            let Some(activity) = draft() else { return };
                            prompt
                                .with_mut(|value| {
                                    if let Some(value) = value.as_mut() {
                                        value.checking = true;
                                    }
                                });
                            let state = state.clone();
                            let task = spawn(async move {
                                check_then_save(state, activity, checking, prompt, resources, nav).await;
                            });
                            work.set(Some(task));
                        }
                    },
                    on_save_anyway: {
                        let state = state.clone();
                        move |_| {
                            if let Some(task) = work.take() {
                                task.cancel();
                            }
                            let Some(activity) = draft() else { return };
                            let state = state.clone();
                            spawn(async move {
                                if state.activities().save(activity).await.is_ok() {
                                    prompt.set(None);
                                    checking.set(false);
                                    nav.pop();
                                }
                            });
                        }
                    },
                    on_cancel: move |_| {
                        if let Some(task) = work.take() {
                            task.cancel();
                        }
                        prompt.set(None);
                        checking.set(false);
                        resources.write().clear();
                    },
                }
            },
            None => rsx! {},
        }
        match message() {
            Some(text) => rsx! {
                Toast { message: text, on_dismiss: move |_| message.set(None) }
            },
            None => rsx! {},
        }
    }
}

/// Recomputes what depends on the draft: the issues and the variables visible before each step.
fn analyze(
    activity: &Activity,
    registry: &ServiceRegistry,
    mut issues: Signal<Vec<ValidationIssue>>,
    mut visible: Signal<BTreeMap<String, Vec<String>>>,
) {
    issues.set(ActivityValidator::validate(activity, registry));
    visible.set(ScopeWalker::visible_before(activity, registry));
}

/// Every edit of the draft goes through here. The signals are `Copy`, so a handler needs to capture
/// nothing of its own to call it.
fn edit(
    mut draft: Signal<Option<Activity>>,
    issues: Signal<Vec<ValidationIssue>>,
    visible: Signal<BTreeMap<String, Vec<String>>>,
    change: impl FnOnce(&mut Activity),
) {
    let registry = use_context::<AppState>().registry().clone();
    let mut current = draft.write();
    let Some(activity) = current.as_mut() else {
        return;
    };
    change(activity);
    analyze(activity, &registry, issues, visible);
}

/// Moves a step up (−1) or down (+1) among its siblings, and highlights it for a moment.
fn move_step(
    draft: Signal<Option<Activity>>,
    issues: Signal<Vec<ValidationIssue>>,
    visible: Signal<BTreeMap<String, Vec<String>>>,
    moved: Signal<Option<String>>,
    id: &str,
    delta: i32,
) {
    let before = draft().map(|activity| activity.steps.clone()).unwrap_or_default();
    let after = StepTree::move_within(&before, id, delta as isize);
    if after == before {
        return;
    }
    edit(draft, issues, visible, |activity| activity.steps = after);
    highlight(moved, id);
}

/// Moves a step, with everything inside it, to the end of another slot ("Déplacer vers…").
fn move_step_to(
    draft: Signal<Option<Activity>>,
    issues: Signal<Vec<ValidationIssue>>,
    visible: Signal<BTreeMap<String, Vec<String>>>,
    moved: Signal<Option<String>>,
    id: &str,
    target: &MoveTarget,
) {
    let before = draft().map(|activity| activity.steps.clone()).unwrap_or_default();
    let after = StepTree::move_to(&before, id, target.parent_id.as_deref(), target.slot.as_deref());
    if after == before {
        return;
    }
    edit(draft, issues, visible, |activity| activity.steps = after);
    highlight(moved, id);
}

/// Fades the moved step towards the accent colour and back: it says plainly "this one just moved".
fn highlight(mut moved: Signal<Option<String>>, id: &str) {
    moved.set(Some(id.to_string()));
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(HIGHLIGHT_MS)).await;
        moved.set(None);
    });
}

/// Checks the resources: all clear, save; otherwise (re)open the pop-up with what came back.
async fn check_then_save(
    state: AppState,
    activity: Activity,
    mut checking: Signal<bool>,
    mut prompt: Signal<Option<DownloadPrompt>>,
    mut resources: Signal<HashMap<String, DownloadableResource>>,
    mut nav: Nav,
) {
    let (found, issues) = collect_checks(&activity, state.registry()).await;
    if found.is_empty() && issues.is_empty() {
        if state.activities().save(activity).await.is_ok() {
            prompt.set(None);
            checking.set(false);
            nav.pop();
        } else {
            checking.set(false);
        }
        return;
    }
    let items = found
        .iter()
        .map(|resource| crate::screens::downloads::DownloadItem {
            key: resource.key.clone(),
            title: resource.title.clone(),
            description: resource.description.clone(),
            status: DownloadStatus::Pending,
        })
        .collect();
    resources.set(
        found
            .into_iter()
            .map(|resource| (resource.key.clone(), resource))
            .collect(),
    );
    checking.set(false);
    prompt.set(Some(DownloadPrompt {
        items,
        issues,
        running: false,
        checking: false,
    }));
}

/// "Télécharger": installs the missing resources, one after another.
async fn run_downloads(
    mut prompt: Signal<Option<DownloadPrompt>>,
    resources: Signal<HashMap<String, DownloadableResource>>,
) {
    let Some(current) = prompt() else { return };
    if current.busy() {
        return;
    }
    prompt.with_mut(|value| {
        if let Some(value) = value.as_mut() {
            value.running = true;
        }
    });

    for item in current.items {
        if matches!(item.status, DownloadStatus::Done | DownloadStatus::Scheduled) {
            continue;
        }
        let Some(resource) = resources.read().get(&item.key).cloned() else {
            continue;
        };
        set_status(prompt, &item.key, DownloadStatus::Downloading(None));
        // The callback crosses threads, so it only sends; the signal is written here, on the UI side.
        let (sender, mut progress) = tokio::sync::mpsc::unbounded_channel::<u8>();
        let key = item.key.clone();
        let pump = spawn(async move {
            while let Some(percent) = progress.recv().await {
                set_status(prompt, &key, DownloadStatus::Downloading(Some(percent.min(100))));
            }
        });
        let reporter = std::sync::Arc::new(move |percent: u8| {
            let _ = sender.send(percent);
        });
        let status = match resource.download(reporter).await {
            Ok(next_core::service::DownloadOutcome::Completed) => DownloadStatus::Done,
            Ok(next_core::service::DownloadOutcome::Scheduled) => DownloadStatus::Scheduled,
            Err(error) => DownloadStatus::Failed(error.to_string()),
        };
        pump.cancel();
        set_status(prompt, &item.key, status);
    }

    prompt.with_mut(|value| {
        if let Some(value) = value.as_mut() {
            value.running = false;
        }
    });
}

fn set_status(mut prompt: Signal<Option<DownloadPrompt>>, key: &str, status: DownloadStatus) {
    prompt.with_mut(|value| {
        if let Some(value) = value.as_mut() {
            value.set_status(key, status);
        }
    });
}

/// The `.json` files of the data directory, offered as activities to import.
async fn json_files(state: &AppState) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(mut entries) = tokio::fs::read_dir(state.paths().root()).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".json") && name != "activities.json" && name != "dashboards.json" {
                names.push(name);
            }
        }
    }
    names.sort();
    names
}

#[component]
fn ImportDialog(files: Vec<String>, on_pick: EventHandler<String>, on_cancel: EventHandler<()>) -> Element {
    let state = use_context::<AppState>();
    rsx! {
        Dialog {
            title: "Importer depuis un fichier JSON".to_string(),
            dismissible: true,
            on_dismiss: move |_| on_cancel.call(()),
            actions: rsx! {
                button { class: "text-button", onclick: move |_| on_cancel.call(()), "Annuler" }
            },
            if files.is_empty() {
                p { class: "muted",
                    "Aucun fichier .json trouvé dans le dossier de données de Next. Copiez-y l'activity à importer, puis réessayez."
                }
                p { class: "muted", "Dossier : {state.paths().root().display()}" }
            }
            for name in files {
                button {
                    key: "{name}",
                    class: "outlined",
                    onclick: {
                        let name = name.clone();
                        move |_| on_pick.call(name.clone())
                    },
                    "{name}"
                }
            }
        }
    }
}

/// The pop-up "Enregistrer" opens when the check finds resources to download and/or problems (shown
/// **in red**, under the resources). The buttons follow the situation:
///  - **offer** (nothing asked for yet): "Télécharger" / "Plus tard" (saves without);
///  - **under way** (a download or a new check): "Annuler" stops it and goes back to the editor;
///  - **a failed download or a passing problem**: "Réessayer" / "Enregistrer quand même";
///  - **a problem only the user can fix** (an invalid parameter, a missing service): "Corriger" goes
///    back to the editor, "Enregistrer quand même" saves anyway;
///  - **a download the system scheduled**: "Enregistrer".
#[component]
fn DownloadDialog(
    prompt: DownloadPrompt,
    on_download: EventHandler<()>,
    on_retry: EventHandler<()>,
    on_save_anyway: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let busy = prompt.busy();
    let untouched = prompt.untouched();
    let retryable = prompt.retryable();
    let has_issues = !prompt.issues.is_empty();
    let no_items = prompt.items.is_empty();

    rsx! {
        Dialog {
            title: if no_items { "Problème détecté".to_string() } else { "Ressources à télécharger".to_string() },
            dismissible: !busy,
            on_dismiss: move |_| on_cancel.call(()),
            actions: rsx! {
                if busy {
                    button { class: "text-button", onclick: move |_| on_cancel.call(()), "Annuler" }
                } else if untouched {
                    button { class: "text-button", onclick: move |_| on_save_anyway.call(()), "Plus tard" }
                    button { class: "text-button", onclick: move |_| on_download.call(()), "Télécharger" }
                } else if retryable {
                    button { class: "text-button", onclick: move |_| on_save_anyway.call(()), "Enregistrer quand même" }
                    button { class: "text-button", onclick: move |_| on_retry.call(()), "Réessayer" }
                } else if has_issues {
                    button { class: "text-button", onclick: move |_| on_cancel.call(()), "Corriger" }
                    button { class: "text-button", onclick: move |_| on_save_anyway.call(()), "Enregistrer quand même" }
                } else {
                    button { class: "text-button", onclick: move |_| on_save_anyway.call(()), "Enregistrer" }
                }
            },
            if untouched {
                p {
                    "Cette activity utilise des ressources qui ne sont pas encore installées sur cet appareil. Les télécharger maintenant ?"
                }
            } else if no_items {
                p {
                    "Le contrôle des ressources de cette activity a rencontré un problème. Vous pouvez quand même l'enregistrer."
                }
            }
            for item in prompt.items.clone() {
                div { key: "{item.key}", class: "column", style: "gap: 0.25rem;",
                    div { class: "subtitle", "{item.title}" }
                    if !item.description.trim().is_empty() {
                        div { class: "muted", "{item.description}" }
                    }
                    match item.status.clone() {
                        DownloadStatus::Pending => rsx! {},
                        DownloadStatus::Downloading(percent) => rsx! {
                            match percent {
                                Some(value) => rsx! {
                                    div { class: "bar", div { style: "width: {value}%;" } }
                                    div { class: "muted", "Téléchargement… {value} %" }
                                },
                                None => rsx! {
                                    div { class: "bar indeterminate", div {} }
                                    div { class: "muted", "Téléchargement…" }
                                },
                            }
                        },
                        DownloadStatus::Done => rsx! {
                            div { class: "accent", "✓ Installé" }
                        },
                        DownloadStatus::Scheduled => rsx! {
                            div { class: "muted",
                                "Téléchargement planifié : il démarrera dès que les conditions le permettent (ex. connexion Wi-Fi)."
                            }
                        },
                        DownloadStatus::Failed(error) => rsx! {
                            div { class: "error", "{error}" }
                        },
                    }
                }
            }
            if prompt.checking {
                div { class: "bar indeterminate", div {} }
                div { class: "muted", "Nouvelle vérification…" }
            } else {
                for issue in prompt.issues.clone() {
                    DownloadIssueRow { key: "{issue.source}{issue.error.message}", issue: issue.clone() }
                }
            }
        }
    }
}

/// A problem from the check, in red: the service (and the parameter to fix), the message, then the
/// stable technical code.
#[component]
fn DownloadIssueRow(issue: DownloadIssue) -> Element {
    let heading = match issue.error.param.clone() {
        Some(param) => format!("{} · paramètre « {param} »", issue.source),
        None => issue.source.clone(),
    };
    rsx! {
        div { class: "column", style: "gap: 0.125rem;",
            div { class: "error", style: "font-weight: 500;", "{heading}" }
            div { class: "error", "{issue.error.message}" }
            match issue.error.code.clone() {
                Some(code) => rsx! {
                    div { class: "error", style: "font-size: 0.75rem;", "{code}" }
                },
                None => rsx! {},
            }
        }
    }
}

#[component]
fn IssueText(issue: ValidationIssue) -> Element {
    let text = if issue.warning {
        format!("⚠ {}", issue.message)
    } else {
        issue.message.clone()
    };
    rsx! {
        div { class: if issue.warning { "warning" } else { "error" }, "{text}" }
    }
}

/// The button that opens the list of services straight away: pick one and the step is created (there
/// is no "default" service).
#[component]
fn AddStepButton(
    parent_id: Option<String>,
    slot: Option<String>,
    on_add: EventHandler<(Option<String>, Option<String>, String)>,
) -> Element {
    let state = use_context::<AppState>();
    let draft_services = services_for(&state, parent_id.as_deref(), slot.as_deref());
    let mut open = use_signal(|| false);

    let label = match (&parent_id, draft_services.len()) {
        (None, _) => "Ajouter un service".to_string(),
        (_, 1) => format!("Ajouter : {}", draft_services[0].1),
        _ => "Ajouter une étape ici".to_string(),
    };
    let only = (draft_services.len() == 1).then(|| draft_services[0].0.clone());

    rsx! {
        div { class: "menu-anchor",
            button {
                class: "outlined",
                onclick: {
                    let parent_id = parent_id.clone();
                    let slot = slot.clone();
                    let only = only.clone();
                    move |_| {
                        match &only {
                            Some(id) => on_add.call((parent_id.clone(), slot.clone(), id.clone())),
                            None => open.set(true),
                        }
                    }
                },
                "+ {label}"
            }
            if open() {
                div { class: "menu",
                    for (id , name , description) in draft_services.iter().map(|(id, name, description)| {
                        (id.clone(), name.clone(), description.clone())
                    })
                    {
                        button {
                            key: "{id}",
                            onclick: {
                                let parent_id = parent_id.clone();
                                let slot = slot.clone();
                                let id = id.clone();
                                move |_| {
                                    open.set(false);
                                    on_add.call((parent_id.clone(), slot.clone(), id.clone()));
                                }
                            },
                            div { "{name}" }
                            div { class: "muted", "{description}" }
                        }
                    }
                }
            }
        }
    }
}

/// The services a slot accepts: those it names explicitly (a `match`'s "Cases" takes only `case`),
/// otherwise every standalone service.
fn services_for(state: &AppState, parent_id: Option<&str>, slot: Option<&str>) -> Vec<(String, String, String)> {
    let registry = state.registry();
    let accepted: Option<Vec<String>> = parent_id.and_then(|parent| {
        let owner = StepTree::find(&draft_steps(), parent)?;
        let service = registry.find(&owner.service_id)?;
        service
            .slots()
            .into_iter()
            .find(|spec| Some(spec.name.as_str()) == slot)
            .and_then(|spec| spec.accepts)
    });
    registry
        .all()
        .into_iter()
        .filter(|service| match &accepted {
            Some(ids) => ids.iter().any(|id| id == service.id()),
            None => service.standalone(),
        })
        .map(|service| {
            (
                service.id().to_string(),
                service.display_name().to_string(),
                service.description().to_string(),
            )
        })
        .collect()
}

/// The steps of the draft being edited, shared by the editor through the context.
fn draft_steps() -> Vec<ServiceCall> {
    use_context::<Signal<Option<Activity>>>()
        .read()
        .as_ref()
        .map(|activity| activity.steps.clone())
        .unwrap_or_default()
}

#[component]
fn StepCard(
    row: StepRow,
    variables: Vec<String>,
    issues: Vec<ValidationIssue>,
    highlighted: bool,
    collapsed: bool,
    on_toggle: EventHandler<String>,
    on_change: EventHandler<ServiceCall>,
    on_move: EventHandler<(String, i32)>,
    on_move_to: EventHandler<(String, MoveTarget)>,
    on_remove: EventHandler<String>,
) -> Element {
    let state = use_context::<AppState>();
    let registry = state.registry().clone();
    let step = row.step.clone();
    let service = registry.find(&step.service_id);
    let mut menu_open = use_signal(|| false);
    let mut help_open = use_signal(|| false);

    let container = if highlighted {
        "card moved"
    } else if row.is_block {
        "card block"
    } else {
        "card"
    };
    let heading = format!("{} {}", if row.is_block { "Bloc" } else { "Étape" }, row.number);
    let service_name = service
        .as_ref()
        .map(|service| service.display_name().to_string())
        .unwrap_or_else(|| format!("{} (introuvable)", step.service_id));
    let parameters: Vec<ParamSpec> = service.as_ref().map(|service| service.parameters()).unwrap_or_default();
    // Only a service that answers a value can fill a variable: `wait` and `speaker` never do.
    let has_output = service.as_ref().is_some_and(|service| service.has_output());
    let pickable: Vec<(String, String)> = registry
        .all()
        .into_iter()
        .filter(|candidate| candidate.standalone() || candidate.id() == step.service_id)
        .map(|candidate| (candidate.id().to_string(), candidate.display_name().to_string()))
        .collect();
    let targets: Vec<MoveTarget> = if menu_open() {
        StepTree::move_targets(
            &draft_steps(),
            &step.id,
            &|id: &str| registry.find(id).map(|service| service.slots()).unwrap_or_default(),
            &|id: &str| registry.find(id).map(|service| service.standalone()).unwrap_or(true),
            &|id: &str| registry.name_of(id),
        )
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "{container}",
            div { class: "row",
                button {
                    class: "icon-button",
                    aria_label: if collapsed { "Développer l'étape" } else { "Réduire l'étape" },
                    onclick: {
                        let id = step.id.clone();
                        move |_| on_toggle.call(id.clone())
                    },
                    if collapsed { "›" } else { "⌄" }
                }
                div {
                    class: "grow",
                    onclick: {
                        let id = step.id.clone();
                        move |_| on_toggle.call(id.clone())
                    },
                    div { class: "subtitle", "{heading}" }
                    if collapsed {
                        div { class: "muted", "{service_name}" }
                    }
                }
                button {
                    class: "icon-button",
                    aria_label: "Monter",
                    disabled: row.index_in_slot == 0,
                    onclick: {
                        let id = step.id.clone();
                        move |_| on_move.call((id.clone(), -1))
                    },
                    "↑"
                }
                button {
                    class: "icon-button",
                    aria_label: "Descendre",
                    disabled: row.index_in_slot + 1 >= row.sibling_count,
                    onclick: {
                        let id = step.id.clone();
                        move |_| on_move.call((id.clone(), 1))
                    },
                    "↓"
                }
                div { class: "menu-anchor",
                    button {
                        class: "icon-button",
                        aria_label: "Plus d'actions",
                        onclick: move |_| menu_open.toggle(),
                        "⋮"
                    }
                    if menu_open() {
                        div { class: "menu",
                            if targets.is_empty() {
                                button { disabled: true, "Aucun autre emplacement" }
                            }
                            for target in targets.clone() {
                                button {
                                    key: "{target.label}",
                                    onclick: {
                                        let id = step.id.clone();
                                        let target = target.clone();
                                        move |_| {
                                            menu_open.set(false);
                                            on_move_to.call((id.clone(), target.clone()));
                                        }
                                    },
                                    "Déplacer vers : {target.label}"
                                }
                            }
                        }
                    }
                }
                button {
                    class: "icon-button",
                    aria_label: "Supprimer",
                    onclick: {
                        let id = step.id.clone();
                        move |_| on_remove.call(id.clone())
                    },
                    "🗑"
                }
            }
            // Errors stay visible even collapsed.
            if collapsed {
                for issue in issues.clone() {
                    IssueText { key: "{issue.message}", issue: issue.clone() }
                }
            } else {
                div { class: "column",
                    Dropdown {
                        label: "Service".to_string(),
                        selected: Some(step.service_id.clone()),
                        options: pickable,
                        on_select: {
                            let step = step.clone();
                            let registry = registry.clone();
                            move |service_id: String| {
                                // Changing the service drops the parameters, and the slots it does not have.
                                let kept: Vec<String> = registry
                                    .find(&service_id)
                                    .map(|service| service.slots().into_iter().map(|spec| spec.name).collect())
                                    .unwrap_or_default();
                                let mut updated = step.clone();
                                updated.service_id = service_id;
                                updated.params.clear();
                                updated.slots.retain(|name, _| kept.contains(name));
                                on_change.call(updated);
                            }
                        },
                    }
                    for spec in parameters {
                        ParamField {
                            key: "{spec.name}",
                            spec: spec.clone(),
                            value: step.params.get(&spec.name).cloned().unwrap_or_default(),
                            variables: variables.clone(),
                            on_value: {
                                let step = step.clone();
                                let name = spec.name.clone();
                                move |value: String| {
                                    let mut updated = step.clone();
                                    updated.params.insert(name.clone(), value);
                                    on_change.call(updated);
                                }
                            },
                            on_help: move |_| help_open.set(true),
                        }
                    }
                    if has_output {
                        TextField {
                            label: "Stocker la sortie dans la variable (facultatif)".to_string(),
                            value: step.output_variable.clone().unwrap_or_default(),
                            on_input: {
                                let step = step.clone();
                                move |value: String| {
                                    let mut updated = step.clone();
                                    updated.output_variable = Some(value).filter(|text| !text.trim().is_empty());
                                    on_change.call(updated);
                                }
                            },
                        }
                    }
                    for issue in issues.clone() {
                        IssueText { key: "{issue.message}", issue: issue.clone() }
                    }
                }
            }
        }
        if help_open() {
            Dialog {
                title: "Expressions".to_string(),
                dismissible: true,
                on_dismiss: move |_| help_open.set(false),
                actions: rsx! {
                    button { class: "text-button", onclick: move |_| help_open.set(false), "Fermer" }
                },
                pre { style: "white-space: pre-wrap; font-size: 0.8rem;", "{EXPRESSION_HELP}" }
            }
        }
    }
}

/// One parameter of a step: a drop-down when the values are fixed, a field otherwise, with the
/// expression's syntax checked as it is typed and the visible variables offered as chips.
#[component]
fn ParamField(
    spec: ParamSpec,
    value: String,
    variables: Vec<String>,
    on_value: EventHandler<String>,
    on_help: EventHandler<()>,
) -> Element {
    let label = format!("{}{}", spec.name, if spec.required { " *" } else { "" });

    if !spec.choices.is_empty() {
        let selected = if value.is_empty() {
            spec.default_value.clone()
        } else {
            Some(value.clone())
        };
        return rsx! {
            Dropdown {
                label,
                selected,
                options: spec.choices.iter().map(|choice| (choice.clone(), choice.clone())).collect::<Vec<_>>(),
                on_select: move |choice: String| on_value.call(choice),
            }
            if !spec.description.trim().is_empty() {
                div { class: "muted", "{spec.description}" }
            }
        };
    }

    // A syntax error in an expression (or a list of them) is reported live, while typing.
    let syntax_error = if value.trim().is_empty() {
        None
    } else if spec.expression {
        ExpressionParser::check(&value)
    } else if spec.expression_list {
        ExpressionParser::check_list(&value)
    } else {
        None
    };
    let is_expression = spec.expression || spec.expression_list;
    let field_label = format!("{label} ({})", spec.param_type.label());

    rsx! {
        TextField {
            label: field_label,
            value: value.clone(),
            placeholder: spec.default_value.clone().unwrap_or_default(),
            help: spec.description.clone(),
            error: syntax_error,
            on_input: move |text: String| on_value.call(text),
        }
        if is_expression {
            button { class: "text-button", onclick: move |_| on_help.call(()), "Aide : syntaxe des expressions" }
        }
        if !variables.is_empty() {
            // Shortcuts: tap a variable to add it at the end of the field.
            div { class: "chips",
                for name in variables {
                    button {
                        key: "{name}",
                        class: "chip",
                        onclick: {
                            let name = name.clone();
                            let value = value.clone();
                            move |_| {
                                let separator = if spec.variable_list && !value.is_empty() {
                                    ", "
                                } else if is_expression && !value.is_empty() && !value.ends_with(' ') {
                                    " "
                                } else {
                                    ""
                                };
                                on_value.call(format!("{value}{separator}${name}"));
                            }
                        },
                        "${name}"
                    }
                }
            }
        }
    }
}
