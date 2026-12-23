//! Where the app keeps its data: the single root for the JSON files and the SQLite database.

use std::path::{Path, PathBuf};

/// The *single* location of the app's data (JSON plus the SQLite database).
///
/// On Android the root is the app-specific external files directory when it is mounted
/// (`/storage/emulated/0/Android/data/com.next.app/files`), otherwise the internal files directory. On
/// a computer it is the usual data directory. The web build has no root at all: the browser holds the
/// data, and [`AppPaths::named`] only gives the screens something to show. Guarantees:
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

    /// Paths that name a root without touching a file system, for the web build: there the data lives
    /// in the browser's own storage, and these paths are only ever shown, never opened.
    pub fn named(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            uses_external_storage: false,
        }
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

    /// Takes over the data files an older version of the app left in `previous`, when this root does
    /// not have them yet. Every file is kept where it was, under `*.migrated`, so nothing is lost even
    /// if the takeover turns out to be wrong.
    pub fn take_over_from(&self, previous: &Path) {
        for (old, new) in [
            (previous.join("activities.json"), self.activities_file()),
            (previous.join("dashboards.json"), self.dashboards_file()),
            (previous.join("databases/next.db"), self.database_file()),
        ] {
            if let Err(error) = LegacyFiles::migrate(&old, &new) {
                log::warn!("Could not take over {}: {error}", old.display());
            }
        }
    }

    /// The default root for this platform, when the host has not named one.
    ///
    /// The root is the one the app has always used, so installing a new version over an older one
    /// finds the same files: the data belongs to the package, and Android keeps an application's own
    /// directory across an update.
    pub fn platform_default() -> std::io::Result<Self> {
        #[cfg(target_os = "android")]
        {
            if let Some(root) = crate::android::files_dir() {
                let internal = crate::android::internal_files_dir().filter(|internal| *internal != root);
                let paths = Self::rooted(root)?.on_external_storage(internal.is_some());
                if let Some(internal) = internal {
                    // Versions of the app before the external directory kept their data in the internal
                    // one. Take those files over once, so an update never looks at an empty app.
                    paths.take_over_from(&internal);
                }
                return Ok(paths);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A directory of its own for each test, since the data root is a whole tree.
    fn scratch(name: &str) -> PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("next-paths-{}-{name}-{unique}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent directory");
        }
        std::fs::write(path, text).expect("write");
    }

    #[test]
    fn rooted_lays_out_the_whole_tree() {
        let root = scratch("layout");
        let paths = AppPaths::rooted(root.join("data")).expect("paths");

        assert!(paths.root().is_dir());
        assert!(paths.database_file().parent().expect("parent").is_dir());
        assert!(paths.models_dir().is_dir());
        assert_eq!(paths.activities_file(), paths.root().join("activities.json"));
        assert_eq!(paths.dashboards_file(), paths.root().join("dashboards.json"));
        assert!(!paths.uses_external_storage());
    }

    #[test]
    fn rooted_keeps_the_files_of_an_earlier_version() {
        let root = scratch("keeps");
        let paths = AppPaths::rooted(&root).expect("paths");
        write(&paths.activities_file(), "[]");

        // What an update does: the same root, created again by the new version.
        let again = AppPaths::rooted(&root).expect("paths");
        assert_eq!(std::fs::read_to_string(again.activities_file()).expect("read"), "[]");
    }

    #[test]
    fn take_over_moves_the_files_of_an_older_location() {
        let previous = scratch("previous");
        let paths = AppPaths::rooted(scratch("current")).expect("paths");
        write(&previous.join("activities.json"), "[{\"id\":\"a\"}]");
        write(&previous.join("dashboards.json"), "[]");
        write(&previous.join("databases/next.db"), "sqlite");

        paths.take_over_from(&previous);

        assert_eq!(
            std::fs::read_to_string(paths.activities_file()).expect("read"),
            "[{\"id\":\"a\"}]"
        );
        assert_eq!(std::fs::read_to_string(paths.dashboards_file()).expect("read"), "[]");
        assert_eq!(std::fs::read_to_string(paths.database_file()).expect("read"), "sqlite");
        // The old files are kept, renamed, in case the takeover was not wanted.
        assert!(previous.join("activities.json.migrated").exists());
        assert!(!previous.join("activities.json").exists());
    }

    #[test]
    fn take_over_never_overwrites_what_is_already_there() {
        let previous = scratch("previous-kept");
        let paths = AppPaths::rooted(scratch("current-kept")).expect("paths");
        write(&previous.join("activities.json"), "old");
        write(&paths.activities_file(), "current");

        paths.take_over_from(&previous);

        assert_eq!(
            std::fs::read_to_string(paths.activities_file()).expect("read"),
            "current"
        );
        // Nothing was touched, so the old file stays where it is.
        assert_eq!(
            std::fs::read_to_string(previous.join("activities.json")).expect("read"),
            "old"
        );
    }

    #[test]
    fn take_over_from_an_empty_location_does_nothing() {
        let paths = AppPaths::rooted(scratch("current-empty")).expect("paths");
        paths.take_over_from(&scratch("previous-empty"));
        assert!(!paths.activities_file().exists());
    }

    #[test]
    fn migrate_reports_whether_it_happened() {
        let dir = scratch("migrate");
        let old = dir.join("activities.json");
        let new = dir.join("new/activities.json");
        write(&old, "[]");

        assert!(LegacyFiles::migrate(&old, &new).expect("migrate"));
        // A second run has nothing left to do.
        assert!(!LegacyFiles::migrate(&old, &new).expect("migrate"));
        assert!(!LegacyFiles::migrate(&dir.join("absent.json"), &dir.join("elsewhere.json")).expect("migrate"));
    }

    #[test]
    fn external_storage_is_reported() {
        let paths = AppPaths::rooted(scratch("external"))
            .expect("paths")
            .on_external_storage(true);
        assert!(paths.uses_external_storage());
    }
}
