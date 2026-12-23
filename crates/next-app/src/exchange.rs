//! Handing a JSON document to the user, and getting one back.
//!
//! On a phone or a computer this is the app's own data directory: the export writes a file there and
//! names it, the import lists what is in there. On Android that directory is reachable over USB, which
//! is what makes the exported file worth something.
//!
//! In a browser there is no such directory. An export is a download — the file lands wherever the
//! browser puts downloads, and on iOS that is the Files app — and the app also keeps a copy in the
//! browser's own storage, because a page cannot open a file again by itself. The import therefore
//! offers those copies, not the whole device.

use crate::AppState;

/// Writes `text` where the user will find it, and says where that was.
pub async fn save(state: &AppState, name: &str, text: String) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = state.paths().root().join(name);
        match tokio::fs::write(&file, text).await {
            Ok(()) => Ok(file.display().to_string()),
            Err(error) => Err(error.to_string()),
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
        // The copy first: the download may be refused, and a backup the app can still restore from is
        // worth more than one the user has to go and find.
        let kept = next_web::files::keep_backup(name, &text);
        next_web::files::offer_download(name, &text)?;
        match kept {
            Ok(()) => Ok(format!("{name} (téléchargé, et gardé dans ce navigateur)")),
            Err(error) => Ok(format!("{name} (téléchargé ; {error})")),
        }
    }
}

/// The documents the app can open again, newest first.
pub async fn offered(state: &AppState) -> Vec<String> {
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

/// Reads one of them back.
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
