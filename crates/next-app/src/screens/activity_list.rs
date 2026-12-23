//! The "Next" page: the activities, and what to do with them.

use dioxus::prelude::*;
use next_core::model::{Activity, StepTree};

use crate::components::{Confirm, Glyph, Icon, IconButton, Tone};
use crate::hooks::use_changes;
use crate::nav::{Nav, Route, Section};
use crate::screens::home::Home;
use crate::state::AppState;

#[component]
pub fn ActivityListScreen() -> Element {
    let state = use_context::<AppState>();
    let mut nav = use_context::<Nav>();
    let revision = use_changes(state.activities().subscribe());
    let mut pending_delete = use_signal(|| Option::<Activity>::None);

    let activities = use_resource({
        let state = state.clone();
        move || {
            let state = state.clone();
            let _ = revision();
            async move { state.activities().activities().await }
        }
    });

    let delete = {
        let state = state.clone();
        move |id: String| {
            let state = state.clone();
            spawn(async move {
                let _ = state.activities().delete(&id).await;
            });
        }
    };

    rsx! {
        Home { section: Section::Next,
            match &*activities.read_unchecked() {
                None => rsx! {
                    div { class: "centered", div { class: "spinner" } }
                },
                Some(list) if list.is_empty() => rsx! {
                    div { class: "centered", "Aucune activity. Appuyez sur + pour en créer une." }
                },
                Some(list) => rsx! {
                    div { class: "body",
                        for activity in list.clone() {
                            ActivityCard {
                                key: "{activity.id}",
                                activity: activity.clone(),
                                on_delete: move |value| pending_delete.set(Some(value)),
                            }
                        }
                    }
                },
            }
            button {
                class: "fab",
                aria_label: "Créer une activity",
                onclick: move |_| nav.push(Route::EditActivity(None)),
                Icon { glyph: Glyph::Plus }
            }
        }
        match pending_delete() {
            Some(activity) => rsx! {
                Confirm {
                    title: "Supprimer « {activity.name} » ?",
                    message: "Cette action est définitive.".to_string(),
                    confirm_label: "Supprimer".to_string(),
                    on_confirm: {
                        let delete = delete.clone();
                        let id = activity.id.clone();
                        move |_| {
                            delete(id.clone());
                            pending_delete.set(None);
                        }
                    },
                    on_cancel: move |_| pending_delete.set(None),
                }
            },
            None => rsx! {},
        }
    }
}

#[component]
fn ActivityCard(activity: Activity, on_delete: EventHandler<Activity>) -> Element {
    let mut nav = use_context::<Nav>();
    let steps = StepTree::count(&activity.steps);
    let variables = activity.variables.len();
    let id = activity.id.clone();

    rsx! {
        div { class: "card",
            div { class: "title", "{activity.name}" }
            if !activity.description.trim().is_empty() {
                div { class: "description", "{activity.description}" }
            }
            div { class: "muted", "{steps} étape(s) · {variables} variable(s)" }
            div { class: "card-actions",
                IconButton {
                    glyph: Glyph::Delete,
                    tone: Tone::Danger,
                    label: "Supprimer l'activity",
                    on_click: move |_| on_delete.call(activity.clone()),
                }
                IconButton {
                    glyph: Glyph::Edit,
                    tone: Tone::Tonal,
                    label: "Modifier l'activity",
                    on_click: {
                        let id = id.clone();
                        move |_| nav.push(Route::EditActivity(Some(id.clone())))
                    },
                }
                IconButton {
                    glyph: Glyph::Play,
                    tone: Tone::Primary,
                    label: "Lancer l'activity",
                    on_click: {
                        let id = id.clone();
                        move |_| nav.push(Route::Run(id.clone()))
                    },
                }
            }
        }
    }
}
