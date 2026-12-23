//! Dialogs and the short messages at the bottom of the screen.

use dioxus::prelude::*;

use crate::nav::use_back;

/// A modal dialog. Tapping outside calls `on_dismiss`, and so does going back.
#[component]
pub fn Dialog(
    title: String,
    #[props(default)] dismissible: bool,
    on_dismiss: EventHandler<()>,
    children: Element,
    actions: Element,
) -> Element {
    // One that cannot be dismissed still holds the page behind it: going back does nothing.
    let dismiss = move || {
        if dismissible {
            on_dismiss.call(());
        }
    };
    use_back(dismiss);
    rsx! {
        div {
            class: "scrim",
            onclick: move |_| dismiss(),
            div { class: "dialog", onclick: move |event| event.stop_propagation(),
                h2 { "{title}" }
                div { class: "content", {children} }
                div { class: "actions", {actions} }
            }
        }
    }
}

/// The "are you sure?" dialog of a deletion.
#[component]
pub fn Confirm(
    title: String,
    message: String,
    confirm_label: String,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    rsx! {
        Dialog {
            title,
            dismissible: true,
            on_dismiss: move |_| on_cancel.call(()),
            actions: rsx! {
                button { class: "text-button", onclick: move |_| on_cancel.call(()), "Annuler" }
                button { class: "text-button", onclick: move |_| on_confirm.call(()), "{confirm_label}" }
            },
            p { class: "muted", "{message}" }
        }
    }
}

/// A short message at the bottom of the screen (what a snackbar used to say).
#[component]
pub fn Toast(message: String, on_dismiss: EventHandler<()>) -> Element {
    rsx! {
        div { class: "toast", onclick: move |_| on_dismiss.call(()), "{message}" }
    }
}
