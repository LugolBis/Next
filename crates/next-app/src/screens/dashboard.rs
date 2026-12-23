//! Showing a dashboard. The screen consumes a `DashboardResult` the BI layer has already computed.

use dioxus::prelude::*;
use next_core::bi::WidgetResult;

use crate::components::TopBar;
use crate::nav::{Nav, Route};
use crate::screens::charts::SeriesChart;
use crate::state::AppState;

#[component]
pub fn DashboardScreen(dashboard_id: String) -> Element {
    let state = use_context::<AppState>();
    let mut nav = use_context::<Nav>();
    let mut reload = use_signal(|| 0u64);

    // Recomputed when the screen opens and whenever the user asks: new runs change the figures.
    let result = use_resource({
        let state = state.clone();
        let id = dashboard_id.clone();
        move || {
            let state = state.clone();
            let id = id.clone();
            let _ = reload();
            async move {
                match state.dashboards().get(&id).await {
                    None => Err("DashBoard introuvable.".to_string()),
                    Some(dashboard) => state
                        .evaluator()
                        .evaluate(&dashboard)
                        .await
                        .map_err(|error| format!("Impossible de calculer les statistiques : {error}")),
                }
            }
        }
    });

    let title = match &*result.read_unchecked() {
        Some(Ok(evaluated)) if !evaluated.title.trim().is_empty() => evaluated.title.clone(),
        _ => "DashBoard".to_string(),
    };
    let edit_id = dashboard_id.clone();

    rsx! {
        div { class: "screen",
            TopBar {
                title,
                actions: rsx! {
                    button {
                        class: "icon-button",
                        aria_label: "Actualiser",
                        onclick: move |_| reload += 1,
                        "⟳"
                    }
                    button {
                        class: "icon-button",
                        aria_label: "Modifier le DashBoard",
                        onclick: move |_| nav.push(Route::EditDashboard(Some(edit_id.clone()))),
                        "✎"
                    }
                },
            }
            match &*result.read_unchecked() {
                None => rsx! {
                    div { class: "centered", div { class: "spinner" } }
                },
                Some(Err(error)) => rsx! {
                    div { class: "centered error", "{error}" }
                },
                Some(Ok(evaluated)) => rsx! {
                    div { class: "body",
                        if evaluated.run_count == 0 {
                            p {
                                "Aucun run enregistré pour cette activity avec ces filtres. Ajoutez un service BI à la fin de l'activity, lancez-la, puis revenez ici."
                            }
                        }
                        for widget in evaluated.widgets.clone() {
                            WidgetCard { key: "{widget.widget_id}", widget: widget.clone() }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn WidgetCard(widget: WidgetResult) -> Element {
    rsx! {
        div { class: "card column",
            div { class: "title", "{widget.title}" }
            for (index , metric) in widget.metrics.clone().into_iter().enumerate() {
                div { key: "{index}", class: "row between",
                    span { class: "muted", "{metric.label}" }
                    span { style: "font-weight: 700;", "{metric.value}" }
                }
            }
            match widget.chart.clone() {
                Some(chart) => rsx! {
                    SeriesChart { chart }
                },
                None => rsx! {},
            }
            match widget.note.clone() {
                Some(note) => rsx! {
                    div { class: "muted", "{note}" }
                },
                None => rsx! {},
            }
        }
    }
}
