//! Where the app keeps its data: the single root for the JSON files and the SQLite database.

use std::path::{Path, PathBuf};

/// The *single* location of the app's data (JSON plus the SQLite database).
///
/// On Android the root is the app-specific external files directory when it is mounted
/// (`/storage/emulated/0/Android/data/com.next.app/files`), otherwise the internal files directory. On
/// iOS it is the app's `Library/Application Support`. Guarantees:
///  - updating the app in place keeps the data;
///  - uninstalling, or clearing the app's data, loses it, which is why there is a JSON export/import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    root: PathBuf,
    uses_external_storage: bool,
}

impl AppPaths {
    /// Paths rooted at `root`, creating the directory tree when it is missing.
    pub fn rooted(root: impl Into<PathBuf>) -> std::io::Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(root.join("databases"))?;
        std::fs::create_dir_all(root.join("models"))?;
        Ok(Self {
            root,
            uses_external_storage: false,
        })
    }

    /// Marks the root as living on app-specific external storage (Android), which the UI reports.
    pub fn on_external_storage(mut self, external: bool) -> Self {
        self.uses_external_storage = external;
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// True when the data sits on app-specific external storage, reachable over USB.
    pub fn uses_external_storage(&self) -> bool {
        self.uses_external_storage
    }

    pub fn activities_file(&self) -> PathBuf {
        self.root.join("activities.json")
    }

    pub fn dashboards_file(&self) -> PathBuf {
        self.root.join("dashboards.json")
    }

    pub fn database_file(&self) -> PathBuf {
        self.root.join("databases/next.db")
    }

    /// Where downloaded resources live, e.g. the listener's offline language packs.
    pub fn models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    /// The default root for this platform, when the host has not named one.
    pub fn platform_default() -> std::io::Result<Self> {
        #[cfg(target_os = "android")]
        {
            if let Some(root) = crate::android::files_dir() {
                return Self::rooted(root);
            }
        }
        #[cfg(target_os = "ios")]
        {
            // The sandbox's `Library/Application Support`: kept across updates, excluded from the
            // photo-style backups, and the place iOS expects an app's own data to live.
            if let Some(home) = std::env::var_os("HOME") {
                return Self::rooted(PathBuf::from(home).join("Library/Application Support/Next"));
            }
        }
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::rooted(base.join("next"))
    }
}

/// Takes over a file an earlier version of the app left elsewhere.
pub struct LegacyFiles;

impl LegacyFiles {
    /// Copies `old` to `new` when `old` exists and `new` does not, then renames `old` to
    /// `*.migrated` (a safety copy is kept). Returns true when a migration happened.
    pub fn migrate(old: &Path, new: &Path) -> std::io::Result<bool> {
        if !old.exists() || new.exists() {
            return Ok(false);
        }
        if let Some(parent) = new.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(old, new)?;
        let backup = old.with_file_name(format!(
            "{}.migrated",
            old.file_name().and_then(|n| n.to_str()).unwrap_or("legacy")
        ));
        std::fs::rename(old, backup)?;
        Ok(true)
    }
}
