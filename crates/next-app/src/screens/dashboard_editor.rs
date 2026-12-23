//! Editing a dashboard: the activity it targets, the filters, and the widgets it shows.

use dioxus::prelude::*;
use next_core::bi::recorded_variables;
use next_core::bi::DashboardValidator;
use next_core::model::{Activity, ChartKind, Dashboard, Widget, WidgetType};

use crate::components::{Dropdown, Glyph, Icon, IconButton, Menu, TextField, Tone, TopBar};
use crate::nav::Nav;
use crate::state::AppState;

#[component]
pub fn DashboardEditorScreen(dashboard_id: Option<String>) -> Element {
    let state = use_context::<AppState>();
    let mut nav = use_context::<Nav>();
    let mut draft = use_signal(|| Option::<Dashboard>::None);
    let mut activities = use_signal(Vec::<Activity>::new);
    let mut issues = use_signal(Vec::<String>::new);
    let mut show_issues = use_signal(|| false);
    let mut add_open = use_signal(|| false);
    let is_new = dashboard_id.is_none();

    // Loads once: the activities (to choose from) and, when editing, the dashboard itself.
    use_future({
        let state = state.clone();
        let id = dashboard_id.clone();
        move || {
            let state = state.clone();
            let id = id.clone();
            async move {
                let list = state.activities().activities().await;
                let existing = match &id {
                    Some(id) => state.dashboards().get(id).await,
                    None => None,
                };
                // A new dashboard preselects the first activity, which saves a tap.
                let started = existing
                    .unwrap_or_else(|| Dashboard::new("", list.first().map(|a| a.id.clone()).unwrap_or_default()));
                activities.set(list);
                draft.set(Some(started));
            }
        }
    });

    let save = {
        let state = state.clone();
        let known_ids: Vec<String> = activities().iter().map(|activity| activity.id.clone()).collect();
        move |_| {
            let Some(mut dashboard) = draft() else { return };
            dashboard.name = dashboard.name.trim().to_string();
            let found = DashboardValidator::validate(&dashboard, &known_ids);
            if !found.is_empty() {
                issues.set(found);
                show_issues.set(true);
                return;
            }
            let state = state.clone();
            spawn(async move {
                if state.dashboards().save(dashboard).await.is_ok() {
                    nav.pop();
                }
            });
        }
    };

    let Some(current) = draft() else {
        return rsx! {
            div { class: "screen",
                TopBar { title: "DashBoard".to_string(), actions: rsx! {} }
                div { class: "centered", div { class: "spinner" } }
            }
        };
    };

    let suggestions: Vec<String> = activities()
        .iter()
        .find(|activity| activity.id == current.activity_id)
        .map(recorded_variables)
        .unwrap_or_default();
    let activity_options: Vec<(String, String)> = activities()
        .iter()
        .map(|activity| (activity.id.clone(), activity.name.clone()))
        .collect();
    let placeholder = if activity_options.is_empty() {
        "Aucune activity : créez-en une d'abord".to_string()
    } else {
        "Choisir…".to_string()
    };

    rsx! {
        div { class: "screen",
            TopBar {
                title: if is_new { "Nouveau DashBoard".to_string() } else { "Modifier le DashBoard".to_string() },
                actions: rsx! {
                    button { class: "text-button", onclick: save, "Enregistrer" }
                },
            }
            div { class: "body column",
                TextField {
                    label: "Nom du DashBoard".to_string(),
                    value: current.name.clone(),
                    on_input: move |value: String| edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| dashboard.name = value.clone()),
                }
                Dropdown {
                    label: "Activity".to_string(),
                    selected: Some(current.activity_id.clone()),
                    options: activity_options,
                    placeholder,
                    on_select: move |value: String| {
                        edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| dashboard.activity_id = value.clone())
                    },
                }
                div { class: "section-title", "Filtres (facultatifs)" }
                div { class: "row",
                    div { class: "grow",
                        TextField {
                            label: "N derniers runs".to_string(),
                            value: current.filters.last_runs.map(|n| n.to_string()).unwrap_or_default(),
                            numeric: true,
                            on_input: move |value: String| {
                                edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| {
                                        dashboard.filters.last_runs = value.parse::<i64>().ok().filter(|n| *n > 0);
                                    },
                                )
                            },
                        }
                    }
                    div { class: "grow",
                        TextField {
                            label: "Depuis N jours".to_string(),
                            value: current.filters.since_days.map(|n| n.to_string()).unwrap_or_default(),
                            numeric: true,
                            on_input: move |value: String| {
                                edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| {
                                        dashboard.filters.since_days = value.parse::<i64>().ok().filter(|n| *n > 0);
                                    },
                                )
                            },
                        }
                    }
                }
                div { class: "section-title", "Métriques affichées" }
                for (index , widget) in current.widgets.iter().cloned().enumerate() {
                    WidgetEditor {
                        key: "{widget.id}",
                        widget: widget.clone(),
                        suggestions: suggestions.clone(),
                        on_change: move |updated: Widget| {
                            edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| {
                                    if let Some(slot) = dashboard.widgets.get_mut(index) {
                                        *slot = updated.clone();
                                    }
                                },
                            )
                        },
                        on_remove: move |_| {
                            edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| {
                                    if index < dashboard.widgets.len() {
                                        dashboard.widgets.remove(index);
                                    }
                                },
                            )
                        },
                    }
                }
                div { class: "menu-anchor",
                    button { class: "filled", onclick: move |_| add_open.toggle(),
                        Icon { glyph: Glyph::Plus }
                        "Ajouter une métrique"
                    }
                    if add_open() {
                        Menu { on_close: move |_| add_open.set(false),
                            for widget_type in WidgetType::ALL {
                                button {
                                    key: "{widget_type:?}",
                                    onclick: move |_| {
                                        add_open.set(false);
                                        edit(draft, issues, show_issues, activities, move |dashboard: &mut Dashboard| dashboard.widgets.push(Widget::of(widget_type)),
                                        );
                                    },
                                    "{widget_type.label()}"
                                }
                            }
                        }
                    }
                }
                if show_issues() {
                    for (index , issue) in issues().into_iter().enumerate() {
                        div { key: "{index}", class: "error", "{issue}" }
                    }
                }
            }
        }
    }
}

#[component]
fn WidgetEditor(
    widget: Widget,
    suggestions: Vec<String>,
    on_change: EventHandler<Widget>,
    on_remove: EventHandler<()>,
) -> Element {
    let kind = widget.widget_type;
    let charted = matches!(kind, WidgetType::Delta | WidgetType::Intervals | WidgetType::Variable);

    rsx! {
        div { class: "card column",
            div { class: "row",
                div { class: "subtitle grow", "{kind.label()}" }
                IconButton {
                    glyph: Glyph::Delete,
                    tone: Tone::Danger,
                    label: "Supprimer la métrique",
                    on_click: move |_| on_remove.call(()),
                }
            }
            TextField {
                label: "Titre (facultatif)".to_string(),
                value: widget.title.clone(),
                on_input: {
                    let widget = widget.clone();
                    move |value: String| {
                        let mut updated = widget.clone();
                        updated.title = value;
                        on_change.call(updated);
                    }
                },
            }
            match kind {
                WidgetType::Delta => rsx! {
                    VariableField {
                        label: "Variable de départ (ex. T0)".to_string(),
                        value: widget.from_variable.clone().unwrap_or_default(),
                        suggestions: suggestions.clone(),
                        on_value: {
                            let widget = widget.clone();
                            move |value: String| {
                                let mut updated = widget.clone();
                                updated.from_variable = Some(value);
                                on_change.call(updated);
                            }
                        },
                    }
                    VariableField {
                        label: "Variable d'arrivée (ex. T_DETECT)".to_string(),
                        value: widget.to_variable.clone().unwrap_or_default(),
                        suggestions: suggestions.clone(),
                        on_value: {
                            let widget = widget.clone();
                            move |value: String| {
                                let mut updated = widget.clone();
                                updated.to_variable = Some(value);
                                on_change.call(updated);
                            }
                        },
                    }
                },
                WidgetType::Variable => rsx! {
                    VariableField {
                        label: "Variable à analyser".to_string(),
                        value: widget.variable.clone().unwrap_or_default(),
                        suggestions: suggestions.clone(),
                        on_value: {
                            let widget = widget.clone();
                            move |value: String| {
                                let mut updated = widget.clone();
                                updated.variable = Some(value);
                                on_change.call(updated);
                            }
                        },
                    }
                },
                _ => rsx! {},
            }
            if charted {
                Dropdown {
                    label: "Graphique".to_string(),
                    selected: Some(chart_id(widget.chart).to_string()),
                    options: ChartKind::ALL
                        .iter()
                        .map(|kind| (chart_id(*kind).to_string(), kind.label().to_string()))
                        .collect::<Vec<_>>(),
                    on_select: {
                        let widget = widget.clone();
                        move |value: String| {
                            let mut updated = widget.clone();
                            updated.chart = chart_of(&value);
                            on_change.call(updated);
                        }
                    },
                }
            }
        }
    }
}

/// A variable name field (no `$`), with tappable suggestions taken from the targeted activity.
#[component]
fn VariableField(label: String, value: String, suggestions: Vec<String>, on_value: EventHandler<String>) -> Element {
    rsx! {
        TextField {
            label,
            value,
            on_input: move |text: String| on_value.call(text.trim().trim_start_matches('$').to_string()),
        }
        if !suggestions.is_empty() {
            div { class: "chips",
                for (index , name) in suggestions.into_iter().enumerate() {
                    button {
                        key: "{index}",
                        class: "chip",
                        onclick: {
                            let name = name.clone();
                            move |_| on_value.call(name.clone())
                        },
                        "{name}"
                    }
                }
            }
        }
    }
}

/// The stable identifier of a chart kind, used by the drop-down (the JSON spelling).
fn chart_id(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::None => "NONE",
        ChartKind::Line => "LINE",
        ChartKind::Bars => "BARS",
    }
}

fn chart_of(id: &str) -> ChartKind {
    match id {
        "LINE" => ChartKind::Line,
        "BARS" => ChartKind::Bars,
        _ => ChartKind::None,
    }
}

/// Every edit of the draft goes through here, so the issues stay in step once they are shown. The
/// signals are `Copy`, so each handler may call it without capturing anything of its own.
fn edit(
    mut draft: Signal<Option<Dashboard>>,
    mut issues: Signal<Vec<String>>,
    show_issues: Signal<bool>,
    activities: Signal<Vec<Activity>>,
    change: impl FnOnce(&mut Dashboard),
) {
    let mut current = draft.write();
    let Some(dashboard) = current.as_mut() else {
        return;
    };
    change(dashboard);
    if show_issues() {
        let known: Vec<String> = activities.read().iter().map(|activity| activity.id.clone()).collect();
        issues.set(DashboardValidator::validate(dashboard, &known));
    }
}
