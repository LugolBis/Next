//! The run screen: start, stop, resume, and what every step is doing.

use std::sync::Arc;

use dioxus::prelude::*;
use next_core::model::Activity;
use next_platform::permissions::permission;
use next_runtime::{RowKind, RunController, RunState, StepState, StepStatus};

use crate::components::{BlockRow, BlockScroll, Glyph, Icon, TopBar};
use crate::state::AppState;

/// Mirrors the run controller's state into a signal the screen can read.
fn use_run_state(controller: Arc<RunController>) -> Signal<RunState> {
    let mut state = use_signal(|| controller.state());
    let receiver = use_hook(move || controller.subscribe());
    use_future(move || {
        let mut receiver = receiver.clone();
        async move {
            while receiver.changed().await.is_ok() {
                let next = receiver.borrow().clone();
                state.set(next);
            }
        }
    });
    state
}

#[component]
pub fn RunScreen(activity_id: String) -> Element {
    let state = use_context::<AppState>();
    let run = use_run_state(Arc::clone(state.controller()));
    let mut message = use_signal(|| Option::<String>::None);
    let mut permission_denied = use_signal(|| false);
    let mut notification_asked = use_signal(|| false);

    let activity = use_resource({
        let state = state.clone();
        let id = activity_id.clone();
        move || {
            let state = state.clone();
            let id = id.clone();
            async move { state.activities().get(&id).await }
        }
    });

    // The run belongs to this screen only while the controller is running *this* activity.
    let run_now = run();
    let mine = run_now.activity_id.as_deref() == Some(activity_id.as_str());
    let running = mine && run_now.running;
    let busy_elsewhere = !mine && run_now.running;
    let awaiting_resume = mine && run_now.awaiting_resume();

    let loaded = activity.read_unchecked().clone();
    let Some(found) = loaded else {
        return rsx! {
            div { class: "screen",
                TopBar { title: "Exécution".to_string(), actions: rsx! {} }
                div { class: "centered", div { class: "spinner" } }
            }
        };
    };
    let Some(activity) = found else {
        return rsx! {
            div { class: "screen",
                TopBar { title: "Exécution".to_string(), actions: rsx! {} }
                div { class: "centered", "Activity introuvable." }
            }
        };
    };

    let uses_foreground = state.controller().needs_foreground(&activity);
    let template = state.controller().steps_of(&activity);
    let steps: Vec<StepState> = if mine { run_now.steps.clone() } else { template };
    let missing = state.engine().missing_permissions(&activity);
    // POST_NOTIFICATIONS is not blocking: it is asked for once, with the microphone.
    let notification_missing =
        uses_foreground && !notification_asked() && !state.permissions().is_granted(permission::POST_NOTIFICATIONS);
    let to_request: Vec<String> = missing
        .iter()
        .cloned()
        .chain(notification_missing.then(|| permission::POST_NOTIFICATIONS.to_string()))
        .collect();
    let battery_optimized = state.device().is_some_and(|device| device.battery_optimized());
    let shown_message = message().or_else(|| if mine { run_now.message.clone() } else { None });
    let title = if activity.name.trim().is_empty() {
        "Exécution".to_string()
    } else {
        activity.name.clone()
    };
    let no_steps = steps.is_empty();

    let start = {
        let state = state.clone();
        let activity = activity.clone();
        move || {
            message.set(None);
            permission_denied.set(false);
            if !state.controller().start(activity.clone()) {
                message.set(Some(
                    "Une autre activity est déjà en cours : arrêtez-la d'abord.".to_string(),
                ));
            }
        }
    };

    let on_primary = {
        let state = state.clone();
        let mut start = start.clone();
        let to_request = to_request.clone();
        let activity = activity.clone();
        move |_| {
            if running {
                state.controller().stop();
            } else if !to_request.is_empty() {
                notification_asked.set(true);
                match state.device() {
                    Some(device) => {
                        let keys: Vec<&str> = to_request.iter().map(String::as_str).collect();
                        device.request(&keys);
                        // Asking is asynchronous: the user comes back to the screen and taps again, when
                        // the permissions have been granted, exactly as before.
                        if state.engine().missing_permissions(&activity).is_empty() {
                            start();
                        } else {
                            permission_denied.set(true);
                            message.set(Some(
                                "Permission du micro refusée : l'activity ne peut pas démarrer.".to_string(),
                            ));
                        }
                    }
                    // No platform to ask: the checker already said yes, so just start.
                    None => start(),
                }
            } else {
                start();
            }
        }
    };

    rsx! {
        div { class: "screen",
            TopBar {
                title,
                actions: rsx! {},
            }
            div { class: "column", style: "padding: 1rem 1rem 0.75rem;",
                button {
                    class: "filled",
                    disabled: no_steps || busy_elsewhere,
                    onclick: on_primary,
                    Icon { glyph: if running { Glyph::Stop } else { Glyph::Play } }
                    if running { "Arrêter" } else { "Démarrer" }
                }
                if busy_elsewhere {
                    p { class: "muted",
                        "Une autre activity est en cours d'exécution : arrêtez-la (notification ou écran de cette activity) avant de lancer celle-ci."
                    }
                }
                match shown_message {
                    Some(text) => rsx! {
                        p { "{text}" }
                    },
                    None => rsx! {},
                }
                if awaiting_resume {
                    p { class: "error",
                        "L'activity est en pause sur une erreur. Corrigez la cause si besoin (micro, voix, connexion…), puis touchez « Reprendre ici » sur l'étape en échec — ou arrêtez l'activity."
                    }
                }
                if permission_denied() {
                    button {
                        class: "outlined",
                        onclick: {
                            let state = state.clone();
                            move |_| {
                                if let Some(device) = state.device() {
                                    device.open_app_settings();
                                }
                            }
                        },
                        "Ouvrir les paramètres de l'application"
                    }
                } else if !missing.is_empty() && !running {
                    p { class: "muted",
                        "Cette activity a besoin d'accéder au micro. L'autorisation sera demandée au démarrage."
                    }
                }
                if uses_foreground {
                    p { class: "muted",
                        if mine && run_now.running && run_now.in_background {
                            "L'activity continue en arrière-plan, écran verrouillé compris. Arrêtez-la avec le bouton ci-dessus ou depuis la notification."
                        } else {
                            "Cette activity écoute le micro en arrière-plan : une notification persistante s'affichera et l'écoute continuera écran éteint."
                        }
                    }
                    if battery_optimized {
                        button {
                            class: "outlined",
                            onclick: {
                                let state = state.clone();
                                move |_| {
                                    if let Some(device) = state.device() {
                                        device.open_battery_settings();
                                    }
                                }
                            },
                            "Désactiver l'optimisation de batterie"
                        }
                        p { class: "muted",
                            "Si votre téléphone suspend l'écoute écran éteint, excluez Next des optimisations de batterie (Doze)."
                        }
                    }
                }
            }
            BlockScroll { depth: steps.iter().map(|row| row.depth).max().unwrap_or(0),
                for row in steps {
                    RunRow { key: "{row.id}", row: row.clone() }
                }
            }
        }
    }
}

#[component]
fn RunRow(row: StepState) -> Element {
    let state = use_context::<AppState>();
    let label = row.label.clone();

    if row.kind == RowKind::Slot {
        let upper = label.to_uppercase();
        return rsx! {
            BlockRow { depth: row.depth,
                div { class: "slot-label", "{upper}" }
            }
        };
    }

    let heading = match row.iteration {
        Some(iteration) => format!("{}. {}  ·  itération {iteration}", row.number, label),
        None => format!("{}. {}", row.number, label),
    };
    let detail_class = if row.status == StepStatus::Failed {
        "error"
    } else {
        "accent"
    };

    rsx! {
        BlockRow { depth: row.depth,
            div { class: "card",
                div { class: "row",
                    StatusIcon { status: row.status }
                    div { class: "grow",
                        div { class: "subtitle", "{heading}" }
                        if !row.params.trim().is_empty() {
                            div { class: "muted", "{row.params}" }
                        }
                        match row.detail.clone() {
                            Some(detail) => rsx! {
                                div { class: "{detail_class}", "{detail}" }
                            },
                            None => rsx! {},
                        }
                        if row.resumable {
                            // Runs this step's service again, then carries on where the activity stopped.
                            button {
                                class: "tonal",
                                style: "margin-top: 0.5rem;",
                                onclick: move |_| {
                                    state.controller().resume();
                                },
                                Icon { glyph: Glyph::Play }
                                "Reprendre ici"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn StatusIcon(status: StepStatus) -> Element {
    match status {
        StepStatus::Pending => rsx! {
            span { class: "status", span { class: "pending-dot" } }
        },
        StepStatus::Running => rsx! {
            span { class: "status", div { class: "spinner small" } }
        },
        StepStatus::Done => rsx! {
            span { class: "status done", aria_label: "Terminé", Icon { glyph: Glyph::Check } }
        },
        StepStatus::Failed => rsx! {
            span { class: "status failed", aria_label: "Échec", Icon { glyph: Glyph::Cross } }
        },
    }
}

/// The run screen is what stops a screen-bound run when the user leaves it; the controller keeps a
/// background run going on its own.
pub fn stop_if_screen_bound(state: &AppState, activity: &Activity) {
    state.controller().stop_if_screen_bound(&activity.id);
}
