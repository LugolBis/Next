//! The application's header, and the top bar of the screens opened on top of it.

use dioxus::prelude::*;

use crate::nav::{Nav, Section};

/// The header: "Next" (the activities) on the left, "Previous" (the dashboards) on the right, **one
/// component, one height, one vertical alignment**. The current page is highlighted (a coloured pill,
/// bold and underlined) and announced to accessibility as the selected tab.
#[component]
pub fn HomeHeader(section: Section, on_export: EventHandler<()>, on_import: EventHandler<()>) -> Element {
    let mut nav = use_context::<Nav>();
    let mut menu_open = use_signal(|| false);

    rsx! {
        header { class: "header",
            button {
                class: "tab",
                role: "tab",
                aria_selected: section == Section::Next,
                onclick: move |_| nav.switch(Section::Next),
                "Next"
            }
            div { class: "spacer" }
            button {
                class: "tab",
                role: "tab",
                aria_selected: section == Section::Previous,
                onclick: move |_| nav.switch(Section::Previous),
                "Previous"
            }
            div { class: "menu-anchor",
                button {
                    class: "icon-button",
                    aria_label: "Sauvegarde",
                    onclick: move |_| menu_open.toggle(),
                    "⋮"
                }
                if menu_open() {
                    div { class: "menu",
                        button {
                            onclick: move |_| {
                                menu_open.set(false);
                                on_export.call(());
                            },
                            "Exporter une sauvegarde"
                        }
                        button {
                            onclick: move |_| {
                                menu_open.set(false);
                                on_import.call(());
                            },
                            "Importer une sauvegarde"
                        }
                    }
                }
            }
        }
    }
}

/// The top bar of a screen opened on top of a page: a back arrow, a title, and the screen's actions.
#[component]
pub fn TopBar(title: String, actions: Element) -> Element {
    let mut nav = use_context::<Nav>();
    rsx! {
        div { class: "topbar",
            button {
                class: "icon-button",
                aria_label: "Retour",
                onclick: move |_| nav.pop(),
                "←"
            }
            h1 { "{title}" }
            {actions}
        }
    }
}
