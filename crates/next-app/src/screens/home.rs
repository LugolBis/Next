//! The frame the two top-level pages share: the Next/Previous header, the backup menu and the messages.

use dioxus::prelude::*;

use crate::components::{Dialog, HomeHeader, Toast};
use crate::exchange::Offer;
use crate::nav::Section;
use crate::state::AppState;

/// What the backup menu is doing.
#[derive(Clone, PartialEq)]
enum Backup {
    Idle,
    /// The files of the data directory the user may restore from.
    Choosing(Vec<String>),
}

/// The shared frame: header, backup, message, then the page's own content.
#[component]
pub fn Home(section: Section, children: Element) -> Element {
    let state = use_context::<AppState>();
    let mut message = use_signal(|| Option::<String>::None);
    let mut backup = use_signal(|| Backup::Idle);

    let export = {
        let state = state.clone();
        move |_| {
            let state = state.clone();
            spawn(async move {
                let today = chrono::Utc::now().format("%Y-%m-%d");
                let name = format!("next-backup-{today}.json");
                let text = match state.backup().export().await {
                    Ok(text) => text,
                    Err(error) => {
                        message.set(Some(format!("Échec de l'export : {error}")));
                        return;
                    }
                };
                match crate::exchange::save(&state, &name, text).await {
                    Ok(Some(where_it_went)) => message.set(Some(format!("Sauvegarde exportée : {where_it_went}"))),
                    // The user closed the file browser: they know nothing was written.
                    Ok(None) => {}
                    Err(error) => message.set(Some(format!("Échec de l'export : {error}"))),
                }
            });
        }
    };

    let import = {
        let state = state.clone();
        move |_| {
            let state = state.clone();
            spawn(async move {
                match crate::exchange::open(&state).await {
                    Ok(Offer::Picked(Some(text))) => message.set(Some(restored(&state, &text).await)),
                    Ok(Offer::Picked(None)) => {}
                    Ok(Offer::Listed(names)) => backup.set(Backup::Choosing(names)),
                    Err(error) => message.set(Some(format!("Échec de l'import : {error}"))),
                }
            });
        }
    };

    let restore = {
        let state = state.clone();
        move |name: String| {
            let state = state.clone();
            backup.set(Backup::Idle);
            spawn(async move {
                let outcome = match crate::exchange::load(&state, &name).await {
                    Ok(text) => restored(&state, &text).await,
                    Err(error) => format!("Échec de l'import : {error}"),
                };
                message.set(Some(outcome));
            });
        }
    };

    rsx! {
        div { class: "screen",
            HomeHeader { section, on_export: export, on_import: import }
            {children}
        }
        match backup() {
            Backup::Choosing(files) if files.is_empty() => rsx! {
                Dialog {
                    title: "Importer une sauvegarde".to_string(),
                    dismissible: true,
                    on_dismiss: move |_| backup.set(Backup::Idle),
                    actions: rsx! {
                        button { class: "text-button", onclick: move |_| backup.set(Backup::Idle), "Fermer" }
                    },
                    p { class: "muted",
                        "Aucun fichier .json trouvé dans le dossier de données de Next. Copiez-y la sauvegarde à restaurer, puis réessayez."
                    }
                    p { class: "muted", "Dossier : {state.paths().root().display()}" }
                }
            },
            Backup::Choosing(files) => rsx! {
                Dialog {
                    title: "Importer une sauvegarde".to_string(),
                    dismissible: true,
                    on_dismiss: move |_| backup.set(Backup::Idle),
                    actions: rsx! {
                        button { class: "text-button", onclick: move |_| backup.set(Backup::Idle), "Annuler" }
                    },
                    p { class: "muted", "L'import complète les données existantes ; il n'efface rien." }
                    for name in files {
                        button {
                            key: "{name}",
                            class: "outlined",
                            onclick: {
                                let name = name.clone();
                                let mut restore = restore.clone();
                                move |_| restore(name.clone())
                            },
                            "{name}"
                        }
                    }
                }
            },
            Backup::Idle => rsx! {},
        }
        match message() {
            Some(text) => rsx! {
                Toast { message: text, on_dismiss: move |_| message.set(None) }
            },
            None => rsx! {},
        }
    }
}

/// Imports a backup, and says what came of it.
async fn restored(state: &AppState, text: &str) -> String {
    match state.backup().import(text).await {
        Ok(report) => format!(
            "Sauvegarde importée : {} activity(ies), {} dashboard(s), {} run(s).",
            report.activities, report.dashboards, report.runs
        ),
        Err(error) => format!("Échec de l'import : {error}"),
    }
}
