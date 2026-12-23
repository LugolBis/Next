//! The small lists that open under a button.

use dioxus::prelude::*;

use crate::nav::use_back;

/// An open menu, placed under the `menu-anchor` around it. Touching anywhere else closes it, and so
/// does going back.
#[component]
pub fn Menu(on_close: EventHandler<()>, children: Element) -> Element {
    use_back(move || on_close.call(()));
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "menu", {children} }
    }
}
