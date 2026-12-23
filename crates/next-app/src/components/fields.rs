//! The two form controls every screen uses.

use dioxus::prelude::*;

/// A labelled text field. `error` turns the border red and shows the message under it; without one,
/// `help` is shown instead.
#[component]
pub fn TextField(
    label: String,
    value: String,
    on_input: EventHandler<String>,
    #[props(default)] placeholder: String,
    #[props(default)] help: String,
    #[props(default)] error: Option<String>,
    #[props(default)] numeric: bool,
    #[props(default)] multiline: bool,
) -> Element {
    let invalid = if error.is_some() { "invalid" } else { "" };
    rsx! {
        label { class: "field",
            span { "{label}" }
            if multiline {
                textarea {
                    class: "{invalid}",
                    value: "{value}",
                    placeholder: "{placeholder}",
                    oninput: move |event| on_input.call(event.value()),
                }
            } else {
                input {
                    class: "{invalid}",
                    r#type: if numeric { "number" } else { "text" },
                    inputmode: if numeric { "numeric" } else { "text" },
                    value: "{value}",
                    placeholder: "{placeholder}",
                    oninput: move |event| on_input.call(event.value()),
                }
            }
            match error {
                Some(message) => rsx! { span { class: "error", "{message}" } },
                None if !help.is_empty() => rsx! { span { class: "muted", "{help}" } },
                None => rsx! {},
            }
        }
    }
}

/// A drop-down list: `options` holds (identifier, label shown) pairs.
#[component]
pub fn Dropdown(
    label: String,
    selected: Option<String>,
    options: Vec<(String, String)>,
    on_select: EventHandler<String>,
    #[props(default = String::from("Choisir…"))] placeholder: String,
) -> Element {
    let current = selected.clone().unwrap_or_default();
    rsx! {
        label { class: "field",
            span { "{label}" }
            select {
                onchange: move |event| on_select.call(event.value()),
                if !options.iter().any(|(id, _)| *id == current) {
                    option { value: "", selected: true, disabled: true, "{placeholder}" }
                }
                for (id , text) in options.iter() {
                    option { key: "{id}", value: "{id}", selected: *id == current, "{text}" }
                }
            }
        }
    }
}
