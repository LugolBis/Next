//! Getting a backup out of the browser, and finding the ones it kept.
//!
//! A page cannot write where it likes and cannot list what the user has: handing over a file means
//! offering it as a download, and the only backups the app can open again by itself are the ones it
//! kept in the browser's own storage. Both happen on every export, so the user has a file to keep and
//! the app has a copy to restore from.

use wasm_bindgen::{JsCast, JsValue};

/// The prefix of the kept copies.
const BACKUP_PREFIX: &str = "next.backup.";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Offers `text` as a file named `name`, which the browser downloads where it downloads everything.
pub fn offer_download(name: &str, text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("Page sans fenêtre.")?;
    let document = window.document().ok_or("Page sans document.")?;

    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(text));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options)
        .map_err(|_| "Fichier impossible à préparer.".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Téléchargement impossible à préparer.".to_string())?;

    let anchor = document
        .create_element("a")
        .map_err(|_| "Téléchargement impossible à préparer.".to_string())?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "Téléchargement impossible à préparer.".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();

    // The URL holds the whole file in memory until it is given back.
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Keeps a copy the app can restore from later.
pub fn keep_backup(name: &str, text: &str) -> Result<(), String> {
    let storage = storage().ok_or("Le navigateur n'autorise pas le stockage local.")?;
    storage
        .set_item(&format!("{BACKUP_PREFIX}{name}"), text)
        .map_err(|_| "Stockage du navigateur plein : la copie de secours n'a pas pu être gardée.".to_string())
}

/// The kept copies, newest name first.
pub fn kept_backups() -> Vec<String> {
    let Some(storage) = storage() else {
        return Vec::new();
    };
    let count = storage.length().unwrap_or(0);
    let mut names: Vec<String> = (0..count)
        .filter_map(|index| storage.key(index).ok().flatten())
        .filter_map(|key| key.strip_prefix(BACKUP_PREFIX).map(str::to_owned))
        .collect();
    names.sort();
    names.reverse();
    names
}

/// Reads one kept copy back.
pub fn read_backup(name: &str) -> Option<String> {
    storage()?.get_item(&format!("{BACKUP_PREFIX}{name}")).ok().flatten()
}
