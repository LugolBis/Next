//! The offline language packs: what exists, what is installed, and how to install one.
//!
//! A pack is a Vosk model: one archive per language, a few tens of megabytes, unpacked under the app's
//! data directory. Nothing here talks to a network directly; it goes through
//! [`next_platform::Downloader`], so the catalogue is testable from local files.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::{NextError, NextResult, ProgressReporter};
use next_platform::download::{Downloader, OnProgress};
use serde::{Deserialize, Serialize};

/// One downloadable language pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguagePack {
    /// The BCP 47 tag the `listener` asks for, e.g. `fr-FR`.
    pub language: String,
    /// Human-readable name, shown in the download pop-up.
    pub display_name: String,
    /// Where the archive lives. Vosk publishes its small models under `alphacephei.com`.
    pub url: String,
    /// The directory the archive unpacks to, which is also the model's name.
    pub directory: String,
    /// Roughly how big the download is, in mebibytes, so the pop-up can say so.
    pub size_mib: u32,
}

impl LanguagePack {
    /// A stable resource key, shared by every step asking for this pack.
    pub fn key(&self) -> String {
        format!("listener:language:{}", normalize_tag(&self.language))
    }

    /// What the download pop-up says about this pack.
    pub fn description(&self) -> String {
        format!(
            "Pack de langue hors-ligne ({}, ~{} Mo) : permet d'écouter sans connexion.",
            self.language, self.size_mib
        )
    }

    /// The pop-up's title.
    pub fn title(&self) -> String {
        format!("Reconnaissance vocale : {}", self.display_name)
    }
}

/// An installed pack on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledModel {
    pub language: String,
    pub path: PathBuf,
}

/// What the check of a language's offline pack concluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackStatus {
    /// Installed: offline recognition works.
    Installed(PathBuf),
    /// Known and downloadable, but not installed yet.
    Downloadable(LanguagePack),
    /// No pack exists for this language in the catalogue.
    Unsupported,
    /// The language tag itself is unreadable.
    InvalidTag,
}

/// The catalogue of packs Next knows how to fetch.
///
/// The entries are the small Vosk models, chosen because they fit on a phone and still spot a keyword
/// reliably. The catalogue ships with the app and can be replaced at build time, so a fork may host the
/// archives itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelCatalog {
    pub packs: Vec<LanguagePack>,
}

impl Default for ModelCatalog {
    fn default() -> Self {
        Self::bundled()
    }
}

impl ModelCatalog {
    /// The catalogue compiled into the app.
    pub fn bundled() -> Self {
        let json = include_str!("../catalog/language-packs.json");
        serde_json::from_str(json).expect("the bundled catalogue is valid JSON")
    }

    /// A catalogue read from JSON, for a fork that hosts its own archives.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// A catalogue built in code, for tests.
    pub fn of(packs: Vec<LanguagePack>) -> Self {
        Self { packs }
    }

    /// The pack for `language`, matching the region only when the tag names one (`fr` matches `fr-FR`).
    pub fn find(&self, language: &str) -> Option<&LanguagePack> {
        let wanted = normalize_tag(language);
        if wanted.is_empty() {
            return None;
        }
        self.packs
            .iter()
            .find(|pack| normalize_tag(&pack.language) == wanted)
            .or_else(|| self.packs.iter().find(|pack| same_language(&pack.language, &wanted)))
    }

    /// Every language the catalogue covers, for the editor's dropdown.
    pub fn languages(&self) -> Vec<&str> {
        self.packs.iter().map(|pack| pack.language.as_str()).collect()
    }
}

/// Where the `listener` service asks whether a language can be listened to, and has its pack
/// installed. A phone answers from the packs on disk ([`ModelStore`]); a web build answers from what
/// the browser's own recognizer supports, with nothing to install.
#[async_trait]
pub trait PackLibrary: Send + Sync {
    /// What this language's pack is: installed, downloadable, unsupported, or an unreadable tag.
    fn status(&self, language: &str) -> PackStatus;

    /// Every language that can be listened to, for the editor's error messages.
    fn languages(&self) -> Vec<String>;

    /// Installs `pack`, reporting progress from 0 to 100.
    async fn install(&self, pack: &LanguagePack, on_progress: ProgressReporter) -> NextResult<PathBuf>;
}

/// Installs and finds the language packs under the app's data directory.
pub struct ModelStore {
    root: PathBuf,
    catalog: ModelCatalog,
    downloader: Arc<dyn Downloader>,
}

impl ModelStore {
    /// A store rooted at `root` (usually `AppPaths::models_dir`).
    pub fn new(root: impl Into<PathBuf>, catalog: ModelCatalog, downloader: Arc<dyn Downloader>) -> Self {
        Self {
            root: root.into(),
            catalog,
            downloader,
        }
    }

    pub fn catalog(&self) -> &ModelCatalog {
        &self.catalog
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where `pack` is, or would be, installed.
    pub fn path_of(&self, pack: &LanguagePack) -> PathBuf {
        self.root.join(&pack.directory)
    }

    /// True when `pack` is installed. A model directory always holds a `conf` subdirectory, so a
    /// half-unpacked archive does not read as installed.
    pub fn is_installed(&self, pack: &LanguagePack) -> bool {
        let path = self.path_of(pack);
        path.join("conf").is_dir() || path.join("am").is_dir()
    }

    /// What the offline pack of `language` looks like on this device.
    pub fn status(&self, language: &str) -> PackStatus {
        if normalize_tag(language).is_empty() {
            return PackStatus::InvalidTag;
        }
        match self.catalog.find(language) {
            None => PackStatus::Unsupported,
            Some(pack) if self.is_installed(pack) => PackStatus::Installed(self.path_of(pack)),
            Some(pack) => PackStatus::Downloadable(pack.clone()),
        }
    }

    /// The directory of the installed model for `language`, when there is one.
    pub fn installed_path(&self, language: &str) -> Option<PathBuf> {
        match self.status(language) {
            PackStatus::Installed(path) => Some(path),
            _ => None,
        }
    }

    /// Every pack installed on this device.
    pub fn installed(&self) -> Vec<InstalledModel> {
        self.catalog
            .packs
            .iter()
            .filter(|pack| self.is_installed(pack))
            .map(|pack| InstalledModel {
                language: pack.language.clone(),
                path: self.path_of(pack),
            })
            .collect()
    }

    /// Downloads and unpacks `pack`, reporting progress from 0 to 100. Downloading takes the first 90%
    /// and unpacking the rest, so the bar keeps moving while the archive is expanded.
    ///
    /// Already installed means success without touching the network. The download writes to a temporary
    /// file and the unpacking to a temporary directory, both renamed into place at the end, so an
    /// interrupted install never leaves a half-model that would read as installed.
    pub async fn install(&self, pack: &LanguagePack, on_progress: ProgressReporter) -> NextResult<PathBuf> {
        let target = self.path_of(pack);
        if self.is_installed(pack) {
            on_progress(100);
            return Ok(target);
        }

        std::fs::create_dir_all(&self.root)
            .map_err(|e| NextError::ServiceUnavailable(format!("Impossible de créer le dossier des modèles : {e}")))?;

        let archive = self.root.join(format!("{}.zip", pack.directory));
        let download_progress: OnProgress = {
            let on_progress = Arc::clone(&on_progress);
            Arc::new(move |percent| on_progress((percent as u32 * 90 / 100) as u8))
        };
        self.downloader.download(&pack.url, &archive, download_progress).await?;

        on_progress(90);
        let root = self.root.clone();
        let directory = pack.directory.clone();
        let archive_for_task = archive.clone();
        let unpacked = tokio::task::spawn_blocking(move || unpack(&archive_for_task, &root, &directory))
            .await
            .map_err(|e| NextError::ServiceUnavailable(format!("Décompression interrompue : {e}")))?;
        // The archive is dead weight once unpacked, and it is the size of the model again.
        let _ = std::fs::remove_file(&archive);
        let path = unpacked?;
        on_progress(100);
        Ok(path)
    }

    /// Removes an installed pack, freeing its space.
    pub fn uninstall(&self, pack: &LanguagePack) -> NextResult<()> {
        let path = self.path_of(pack);
        if path.exists() {
            std::fs::remove_dir_all(&path)
                .map_err(|e| NextError::ServiceUnavailable(format!("Suppression impossible : {e}")))?;
        }
        Ok(())
    }
}

/// Unpacks `archive` under `root` so the model ends up in `root/directory`.
///
/// Vosk archives hold a single top-level directory, which is usually the model's name. The entries are
/// re-rooted onto `directory` so the layout is the same whatever the archive calls its top level.
fn unpack(archive: &Path, root: &Path, directory: &str) -> NextResult<PathBuf> {
    let file =
        std::fs::File::open(archive).map_err(|e| NextError::ServiceUnavailable(format!("Archive illisible : {e}")))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| NextError::ServiceUnavailable(format!("Archive invalide : {e}")))?;

    let staging = root.join(format!(".{directory}.unpacking"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)
        .map_err(|e| NextError::ServiceUnavailable(format!("Décompression impossible : {e}")))?;

    // Everything in the archive hangs off one top-level directory; strip it.
    let top = top_level_prefix(&mut zip);

    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| NextError::ServiceUnavailable(format!("Archive illisible : {e}")))?;
        // `enclosed_name` refuses `..` and absolute paths, so a crafted archive cannot escape.
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let relative = match top.as_deref() {
            Some(prefix) => match name.strip_prefix(prefix) {
                Ok(stripped) => stripped.to_path_buf(),
                Err(_) => name.clone(),
            },
            None => name.clone(),
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        let out = staging.join(&relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)
                .map_err(|e| NextError::ServiceUnavailable(format!("Décompression impossible : {e}")))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| NextError::ServiceUnavailable(format!("Décompression impossible : {e}")))?;
        }
        let mut target = std::fs::File::create(&out)
            .map_err(|e| NextError::ServiceUnavailable(format!("Décompression impossible : {e}")))?;
        std::io::copy(&mut entry, &mut target)
            .map_err(|e| NextError::ServiceUnavailable(format!("Décompression impossible : {e}")))?;
    }

    let target = root.join(directory);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&staging, &target)
        .map_err(|e| NextError::ServiceUnavailable(format!("Installation impossible : {e}")))?;
    Ok(target)
}

/// The single top-level directory every entry sits under, when there is one.
fn top_level_prefix<R: std::io::Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>) -> Option<PathBuf> {
    let mut prefix: Option<PathBuf> = None;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).ok()?;
        let name = entry.enclosed_name()?;
        let first = name.components().next()?;
        let candidate = PathBuf::from(first.as_os_str());
        match &prefix {
            None => prefix = Some(candidate),
            Some(seen) if seen == &candidate => {}
            // More than one top level: keep the entries where they are.
            Some(_) => return None,
        }
    }
    prefix
}

/// `fr_fr`, `FR-fr` and `fr-FR` name the same language: compare on a canonical lower-case BCP 47 tag.
pub fn normalize_tag(tag: &str) -> String {
    let cleaned = tag.trim().replace('_', "-").to_lowercase();
    if cleaned.is_empty() || !cleaned.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return String::new();
    }
    cleaned
}

/// Same language, the region compared only when `wanted` names one (`fr` matches `fr-FR` and `fr-CA`).
pub fn same_language(listed: &str, wanted: &str) -> bool {
    let listed = normalize_tag(listed);
    let wanted = normalize_tag(wanted);
    let listed_lang = listed.split('-').next().unwrap_or_default();
    let wanted_lang = wanted.split('-').next().unwrap_or_default();
    let wanted_region = wanted.split('-').nth(1);
    listed_lang == wanted_lang && wanted_region.is_none_or(|region| listed.split('-').nth(1) == Some(region))
}

#[async_trait]
impl PackLibrary for ModelStore {
    fn status(&self, language: &str) -> PackStatus {
        ModelStore::status(self, language)
    }

    fn languages(&self) -> Vec<String> {
        self.catalog().languages().into_iter().map(str::to_owned).collect()
    }

    async fn install(&self, pack: &LanguagePack, on_progress: ProgressReporter) -> NextResult<PathBuf> {
        ModelStore::install(self, pack, on_progress).await
    }
}
