//! Handing a JSON document to the user, and getting one back.
//!
//! On Android the system's own file browser does both: the user picks any folder to export to and any file
//! to import, wherever it is on the device.
//!
//! On a computer, which only ever runs Next to try it out, this is the app's own data directory: the
//! export writes a file there and names it, the import lists what is in there.
//!
//! In a browser there is no such directory. An export is a download — the file lands wherever the
//! browser puts downloads, and on iOS that is the Files app — and the app also keeps a copy in the
//! browser's own storage, because a page cannot open a file again by itself. The import therefore
//! offers those copies, not the whole device.

use crate::AppState;

/// What the user can import.
pub enum Offer {
    /// The text of the file they just picked, or `None` when they gave up.
    Picked(Option<String>),
    /// Nothing to browse files with: the names of the documents the app can open, newest first, to be
    /// read with [`load`].
    Listed(Vec<String>),
}

/// Writes `text` where the user will find it, and says where that was: `None` when they gave up.
pub async fn save(state: &AppState, name: &str, text: String) -> Result<Option<String>, String> {
    if let Some(picker) = state.documents() {
        return picker.save(name, &text).await.map_err(|error| error.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = state.paths().root().join(name);
        match tokio::fs::write(&file, text).await {
            Ok(()) => Ok(Some(file.display().to_string())),
            Err(error) => Err(error.to_string()),
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        // The copy first: the download may be refused, and a backup the app can still restore from is
        // worth more than one the user has to go and find.
        let kept = next_web::files::keep_backup(name, &text);
        next_web::files::offer_download(name, &text)?;
        match kept {
            Ok(()) => Ok(Some(format!("{name} (téléchargé, et gardé dans ce navigateur)"))),
            Err(error) => Ok(Some(format!("{name} (téléchargé ; {error})"))),
        }
    }
}

/// Asks the user for a document, or says which ones there are to choose from.
pub async fn open(state: &AppState) -> Result<Offer, String> {
    match state.documents() {
        Some(picker) => picker
            .open()
            .await
            .map(Offer::Picked)
            .map_err(|error| error.to_string()),
        None => Ok(Offer::Listed(listed(state).await)),
    }
}

async fn listed(state: &AppState) -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut names = Vec::new();
        if let Ok(mut entries) = tokio::fs::read_dir(state.paths().root()).await {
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
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
        next_web::files::kept_backups()
    }
}

/// Reads one of the [`Offer::Listed`] documents.
pub async fn load(state: &AppState, name: &str) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = state.paths().root().join(name);
        tokio::fs::read_to_string(&file)
            .await
            .map_err(|error| error.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
        next_web::files::read_backup(name).ok_or_else(|| "Ce navigateur ne garde plus cette sauvegarde.".to_string())
    }
}

/// Where the user should look for what [`save`] wrote, in the user's own words.
pub fn destination(state: &AppState) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        state.paths().root().display().to_string()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
        "les téléchargements du navigateur".to_string()
    }
}
