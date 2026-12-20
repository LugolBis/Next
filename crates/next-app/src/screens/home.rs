//! The frame the two top-level pages share: the Next/Previous header, the backup menu and the messages.

use dioxus::prelude::*;

use crate::components::{Dialog, HomeHeader, Toast};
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

    // Export writes into the app's data directory and names the file it wrote: on a phone there is no
    // file picker to hand the text to, and on Android that directory is reachable over USB.
    let export = {
        let state = state.clone();
        move |_| {
            let state = state.clone();
            spawn(async move {
                let today = chrono::Utc::now().format("%Y-%m-%d");
                let file = state.paths().root().join(format!("next-backup-{today}.json"));
                let text = match state.backup().export().await {
                    Ok(text) => text,
                    Err(error) => {
                        message.set(Some(format!("Échec de l'export : {error}")));
                        return;
                    }
                };
                match tokio::fs::write(&file, text).await {
                    Ok(()) => message.set(Some(format!("Sauvegarde exportée : {}", file.display()))),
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
                backup.set(Backup::Choosing(backup_files(&state).await));
            });
        }
    };

    let restore = {
        let state = state.clone();
        move |name: String| {
            let state = state.clone();
            backup.set(Backup::Idle);
            spawn(async move {
                let file = state.paths().root().join(&name);
                let text = match tokio::fs::read_to_string(&file).await {
                    Ok(text) => text,
                    Err(error) => {
                        message.set(Some(format!("Échec de l'import : {error}")));
                        return;
                    }
                };
                match state.backup().import(&text).await {
                    Ok(report) => message.set(Some(format!(
                        "Sauvegarde importée : {} activity(ies), {} dashboard(s), {} run(s).",
                        report.activities, report.dashboards, report.runs
                    ))),
                    Err(error) => message.set(Some(format!("Échec de l'import : {error}"))),
                }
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

/// The `.json` files sitting in the data directory, newest name first.
async fn backup_files(state: &AppState) -> Vec<String> {
    let root = state.paths().root().to_path_buf();
    let mut names = Vec::new();
    if let Ok(mut entries) = tokio::fs::read_dir(&root).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            // The app's own files are not backups: offering them would restore what is already there.
            if name.ends_with(".json") && name != "activities.json" && name != "dashboards.json" {
                names.push(name);
            }
        }
    }
    names.sort();
    names.reverse();
    names
}
