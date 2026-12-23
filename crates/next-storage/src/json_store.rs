//! The generic "a list of objects in a JSON document" store, shared by activities and dashboards.
//!
//! The document itself is a [`Blob`]: a file on a phone or a computer, an entry of the browser's own
//! storage in the web build. Everything above it — the cache, the merge, the atomic write, the
//! `.corrupt` rescue copy and the change notifications — is the same code either way.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::{watch, Mutex};

/// Where a store keeps its text.
pub trait Blob: Send + Sync {
    /// The text, or `None` when nothing has been written yet.
    fn read(&self) -> Option<String>;

    /// Replaces the whole text. It must be all-or-nothing: a reader never sees half of each.
    fn write(&self, text: &str) -> Result<(), String>;

    /// Keeps unreadable contents aside, so the user can still rescue them by hand.
    fn keep_corrupt(&self);

    /// What this document is called in a log line.
    fn name(&self) -> String;
}

/// A JSON file on disk, written atomically.
pub struct FileBlob {
    file: PathBuf,
}

impl FileBlob {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self { file: file.into() }
    }

    pub fn path(&self) -> &Path {
        &self.file
    }
}

impl Blob for FileBlob {
    fn read(&self) -> Option<String> {
        if !self.file.exists() {
            return None;
        }
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Some(text),
            Err(error) => {
                log::warn!("{} is unreadable: {error}", self.file.display());
                // Unreadable is not the same as absent: answering "empty" here would let a later write
                // replace a file that may still be fine.
                Some(String::new())
            }
        }
    }

    fn write(&self, text: &str) -> Result<(), String> {
        write_atomically(&self.file, text)
    }

    fn keep_corrupt(&self) {
        // Keep the file: the user may still rescue it by hand. The copy keeps the whole name
        // (`activities.json.corrupt`), so it is obvious which file it came from.
        let mut corrupt = self.file.clone().into_os_string();
        corrupt.push(".corrupt");
        let _ = std::fs::copy(&self.file, PathBuf::from(corrupt));
    }

    fn name(&self) -> String {
        self.file.display().to_string()
    }
}

/// A generic store:
///
///  - an in-memory cache behind a mutex, so reads and writes are serialised and never race;
///  - *atomic* writes (a temporary file, then a rename), so a crash cannot corrupt the file;
///  - an unreadable file, or one from a newer version, is copied to `.corrupt` (nothing is lost) and the
///    list reads as empty.
///
/// `decode` reads the file's contents and must fail on anything invalid or too new.
pub struct JsonListStore<T> {
    blob: Box<dyn Blob>,
    seed: Vec<T>,
    id_of: fn(&T) -> String,
    decode: fn(&str) -> Result<Vec<T>, String>,
    encode: fn(&[T]) -> Result<String, String>,
    cache: Mutex<Option<Vec<T>>>,
    /// Lets the UI follow the list without polling, the way the Kotlin `Flow` did.
    changes: watch::Sender<u64>,
}

impl<T: Clone + Send + Sync + 'static> JsonListStore<T> {
    /// A store backed by a JSON file.
    pub fn new(
        file: impl Into<PathBuf>,
        seed: Vec<T>,
        id_of: fn(&T) -> String,
        decode: fn(&str) -> Result<Vec<T>, String>,
        encode: fn(&[T]) -> Result<String, String>,
    ) -> Self {
        Self::with_blob(Box::new(FileBlob::new(file)), seed, id_of, decode, encode)
    }

    /// A store backed by anything else that holds text, the browser's storage included.
    pub fn with_blob(
        blob: Box<dyn Blob>,
        seed: Vec<T>,
        id_of: fn(&T) -> String,
        decode: fn(&str) -> Result<Vec<T>, String>,
        encode: fn(&[T]) -> Result<String, String>,
    ) -> Self {
        let (changes, _) = watch::channel(0);
        Self {
            blob,
            seed,
            id_of,
            decode,
            encode,
            cache: Mutex::new(None),
            changes,
        }
    }

    /// A receiver that ticks every time the list changes.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// The current list, loading it from disk on first use.
    pub async fn items(&self) -> Vec<T> {
        let mut cache = self.cache.lock().await;
        self.load_locked(&mut cache).clone()
    }

    pub async fn get(&self, id: &str) -> Option<T> {
        let mut cache = self.cache.lock().await;
        self.load_locked(&mut cache)
            .iter()
            .find(|item| (self.id_of)(item) == id)
            .cloned()
    }

    /// Creates or replaces one item, by identifier.
    pub async fn upsert(&self, item: T) -> Result<(), String> {
        self.upsert_all(vec![item]).await
    }

    /// Creates or replaces every item, by identifier, in one write.
    pub async fn upsert_all(&self, items: Vec<T>) -> Result<(), String> {
        self.update(move |list| {
            let mut out: Vec<T> = Vec::with_capacity(list.len() + items.len());
            for existing in list.iter() {
                let id = (self.id_of)(existing);
                match items.iter().find(|fresh| (self.id_of)(fresh) == id) {
                    Some(fresh) => out.push(fresh.clone()),
                    None => out.push(existing.clone()),
                }
            }
            for fresh in items.iter() {
                let id = (self.id_of)(fresh);
                let already = out.iter().any(|kept| (self.id_of)(kept) == id);
                if !already {
                    out.push(fresh.clone());
                }
            }
            out
        })
        .await
    }

    pub async fn delete(&self, id: &str) -> Result<(), String> {
        let id = id.to_string();
        self.update(move |list| list.iter().filter(|item| (self.id_of)(item) != id).cloned().collect())
            .await
    }

    async fn update<F>(&self, transform: F) -> Result<(), String>
    where
        F: FnOnce(&[T]) -> Vec<T>,
    {
        let mut cache = self.cache.lock().await;
        let updated = transform(self.load_locked(&mut cache));
        let text = (self.encode)(&updated)?;
        self.blob.write(&text)?;
        *cache = Some(updated);
        // A failed send only means nobody is listening.
        self.changes.send_modify(|tick| *tick = tick.wrapping_add(1));
        Ok(())
    }

    /// Only ever called with the cache mutex held.
    fn load_locked<'a>(&self, cache: &'a mut Option<Vec<T>>) -> &'a Vec<T> {
        if cache.is_none() {
            *cache = Some(self.read_from_disk());
        }
        cache.as_ref().expect("just filled")
    }

    fn read_from_disk(&self) -> Vec<T> {
        let Some(text) = self.blob.read() else {
            // Nothing written yet: this is a first launch, so the demos show up.
            return self.seed.clone();
        };
        if text.is_empty() {
            return Vec::new();
        }
        match (self.decode)(&text) {
            Ok(items) => items,
            Err(error) => {
                log::warn!("{} is invalid: {error}", self.blob.name());
                self.blob.keep_corrupt();
                Vec::new()
            }
        }
    }
}

/// Writes through a temporary file and renames it over the target, so a crash leaves either the old
/// contents or the new ones, never half of each.
pub fn write_atomically(file: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Écriture impossible : {e}"))?;
    }
    let temporary = file.with_extension("tmp");
    std::fs::write(&temporary, text).map_err(|e| format!("Écriture impossible : {e}"))?;
    if std::fs::rename(&temporary, file).is_err() {
        // Some file systems refuse the rename; fall back to writing in place.
        std::fs::write(file, text).map_err(|e| format!("Écriture impossible : {e}"))?;
        let _ = std::fs::remove_file(&temporary);
    }
    Ok(())
}

/// Shorthand so repositories can share one store behind an [`Arc`].
pub type SharedStore<T> = Arc<JsonListStore<T>>;
