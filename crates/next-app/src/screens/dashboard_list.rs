//! The "Previous" page: the dashboards (read, create, edit, delete).

use dioxus::prelude::*;
use next_core::model::Dashboard;

use crate::components::{Confirm, Glyph, Icon, IconButton, Tone};
use crate::hooks::use_changes;
use crate::nav::{Nav, Route, Section};
use crate::screens::home::Home;
use crate::state::AppState;

/// A dashboard and the name of the activity it targets (`None` once that activity is gone).
#[derive(Clone, PartialEq)]
struct Item {
    dashboard: Dashboard,
    activity_name: Option<String>,
}

#[component]
pub fn DashboardListScreen() -> Element {
    let state = use_context::<AppState>();
    let mut nav = use_context::<Nav>();
    let dashboard_changes = use_changes(state.dashboards().subscribe());
    let activity_changes = use_changes(state.activities().subscribe());
    let mut pending_delete = use_signal(|| Option::<Dashboard>::None);

    let items = use_resource({
        let state = state.clone();
        move || {
            let state = state.clone();
            let _ = dashboard_changes();
            let _ = activity_changes();
            async move {
                let activities = state.activities().activities().await;
                state
                    .dashboards()
                    .dashboards()
                    .await
                    .into_iter()
                    .map(|dashboard| Item {
                        activity_name: activities
                            .iter()
                            .find(|activity| activity.id == dashboard.activity_id)
                            .map(|activity| activity.name.clone()),
                        dashboard,
                    })
                    .collect::<Vec<_>>()
            }
        }
    });

    let delete = {
        let state = state.clone();
        move |id: String| {
            let state = state.clone();
            spawn(async move {
                let _ = state.dashboards().delete(&id).await;
            });
        }
    };

    rsx! {
        Home { section: Section::Previous,
            match &*items.read_unchecked() {
                None => rsx! {
                    div { class: "centered", div { class: "spinner" } }
                },
                Some(list) if list.is_empty() => rsx! {
                    div { class: "centered",
                        "Aucun DashBoard. Appuyez sur + pour en créer un (il affichera les statistiques enregistrées par le service BI)."
                    }
                },
                Some(list) => rsx! {
                    div { class: "body",
                        for item in list.clone() {
                            DashboardCard {
                                key: "{item.dashboard.id}",
                                item: item.clone(),
                                on_delete: move |value| pending_delete.set(Some(value)),
                            }
                        }
                    }
                },
            }
            button {
                class: "fab",
                aria_label: "Créer un DashBoard",
                onclick: move |_| nav.push(Route::EditDashboard(None)),
                Icon { glyph: Glyph::Plus }
            }
        }
        match pending_delete() {
            Some(dashboard) => rsx! {
                Confirm {
                    title: "Supprimer « {dashboard.name} » ?",
                    message: "Seule la définition du DashBoard est supprimée ; les runs enregistrés par BI sont conservés."
                        .to_string(),
                    confirm_label: "Supprimer".to_string(),
                    on_confirm: {
                        let delete = delete.clone();
                        let id = dashboard.id.clone();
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
fn DashboardCard(item: Item, on_delete: EventHandler<Dashboard>) -> Element {
    let mut nav = use_context::<Nav>();
    let id = item.dashboard.id.clone();
    let widgets = item.dashboard.widgets.len();

    rsx! {
        div { class: "card",
            div {
                onclick: {
                    let id = id.clone();
                    move |_| nav.push(Route::Dashboard(id.clone()))
                },
                div { class: "title", "{item.dashboard.name}" }
                match item.activity_name.clone() {
                    Some(name) => rsx! {
                        div { "Activity : {name}" }
                    },
                    None => rsx! {
                        div { class: "error", "L'activity ciblée n'existe plus" }
                    },
                }
                div { class: "muted", "{widgets} widget(s)" }
            }
            div { class: "card-actions",
                IconButton {
                    glyph: Glyph::Delete,
                    tone: Tone::Danger,
                    label: "Supprimer le DashBoard",
                    on_click: move |_| on_delete.call(item.dashboard.clone()),
                }
                IconButton {
                    glyph: Glyph::Edit,
                    tone: Tone::Tonal,
                    label: "Modifier le DashBoard",
                    on_click: {
                        let id = id.clone();
                        move |_| nav.push(Route::EditDashboard(Some(id.clone())))
                    },
                }
            }
        }
    }
}
