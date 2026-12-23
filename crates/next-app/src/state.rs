//! Everything the screens share: the repositories, the registry, the engine and the run controller.

use std::sync::Arc;

use next_core::bi::{BiRepository, DashboardEvaluator};
use next_core::engine::ActivityEngine;
use next_core::model::SampleActivities;
use next_core::permission::PermissionChecker;
use next_core::registry::ServiceRegistry;
use next_core::time::Clock;
use next_listener::PackLibrary;
use next_platform::paths::AppPaths;
use next_platform::permissions::{default_platform_permissions, PlatformPermissions};
use next_platform::{DocumentPicker, Platform};
use next_runtime::RunController;
use next_services::{all_services, DashboardSource, ListenerDeps, ServiceDeps};
use next_storage::{
    ActivityRepository, BackupManager, DashboardRepository, JsonActivityRepository, JsonDashboardRepository,
};

#[cfg(not(target_arch = "wasm32"))]
use next_listener::{KeywordSpotter, ModelCatalog, ModelStore, SpeechRecognizer, UnavailableRecognizer};
#[cfg(not(target_arch = "wasm32"))]
use next_storage::{NextDatabase, SqliteBiRepository};

/// The application's state. Cloning is cheap (everything behind it is shared), which is what lets it
/// live in a Dioxus context.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    registry: Arc<ServiceRegistry>,
    engine: Arc<ActivityEngine>,
    controller: Arc<RunController>,
    activities: Arc<dyn ActivityRepository>,
    dashboards: Arc<dyn DashboardRepository>,
    evaluator: Arc<DashboardEvaluator>,
    backup: Arc<BackupManager>,
    models: Arc<dyn PackLibrary>,
    permissions: Arc<dyn PermissionChecker>,
    device: Option<Arc<dyn PlatformPermissions>>,
    documents: Option<Arc<dyn DocumentPicker>>,
    paths: AppPaths,
}

impl PartialEq for AppState {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl AppState {
    /// Opens the data of this device and wires the services together. The error is shown to the user
    /// as is, so it is written in French.
    pub async fn load() -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let paths =
                AppPaths::platform_default().map_err(|error| format!("Dossier de données illisible : {error}"))?;
            Self::with_platform(Platform::detect(paths))
        }
        // In a browser there is no directory to open: the data is in the browser's own storage, and
        // the voice, the wake lock and the recognizer are the browser's too.
        #[cfg(target_arch = "wasm32")]
        {
            next_web::logger::install();
            Self::with_platform(next_web::platform())
        }
    }

    /// The same wiring on a given platform: the tests, and the builds without the device features,
    /// pass [`Platform::inert`].
    pub fn with_platform(platform: Platform) -> Result<Self, String> {
        let clock: Arc<dyn Clock> = clock();
        let paths = platform.paths.clone();

        let stores = DataStores::open(&paths)?;
        let DataStores {
            activities,
            dashboards,
            dashboard_source,
            bi,
        } = stores;
        let evaluator = Arc::new(DashboardEvaluator::with_clock(Arc::clone(&bi), Arc::clone(&clock)));

        let listener = Arc::new(listener_deps(&platform, &clock));
        let models = Arc::clone(&listener.models);

        let deps = ServiceDeps {
            clock: Arc::clone(&clock),
            bi: Arc::clone(&bi),
            dashboards: dashboard_source,
            evaluator: Arc::clone(&evaluator),
            speech: Arc::clone(&platform.speech),
            vibration: Arc::clone(&platform.vibration),
            listener,
        };

        let registry = Arc::new(ServiceRegistry::new(all_services(&deps)));
        let engine = Arc::new(ActivityEngine::with_clock(
            Arc::clone(&registry),
            Arc::clone(&platform.permissions),
            Arc::clone(&clock),
        ));
        let controller = RunController::new(
            Arc::clone(&engine),
            Arc::clone(&registry),
            Arc::clone(&platform.background),
        );
        // The persistent notification's "Arrêter" button stops the run, as it did before.
        {
            let controller = Arc::clone(&controller);
            next_platform::background::on_stop_requested(Arc::new(move || controller.stop()));
        }

        let backup = Arc::new(BackupManager::with_clock(
            Arc::clone(&activities),
            Arc::clone(&dashboards),
            Arc::clone(&bi),
            Arc::clone(&clock),
        ));

        Ok(Self {
            inner: Arc::new(Inner {
                registry,
                engine,
                controller,
                activities,
                dashboards,
                evaluator,
                backup,
                models,
                permissions: Arc::clone(&platform.permissions),
                device: default_platform_permissions(),
                documents: platform.documents.clone(),
                paths,
            }),
        })
    }

    pub fn registry(&self) -> &Arc<ServiceRegistry> {
        &self.inner.registry
    }

    pub fn engine(&self) -> &Arc<ActivityEngine> {
        &self.inner.engine
    }

    pub fn controller(&self) -> &Arc<RunController> {
        &self.inner.controller
    }

    pub fn activities(&self) -> &Arc<dyn ActivityRepository> {
        &self.inner.activities
    }

    pub fn dashboards(&self) -> &Arc<dyn DashboardRepository> {
        &self.inner.dashboards
    }

    pub fn evaluator(&self) -> &Arc<DashboardEvaluator> {
        &self.inner.evaluator
    }

    pub fn backup(&self) -> &Arc<BackupManager> {
        &self.inner.backup
    }

    pub fn models(&self) -> &Arc<dyn PackLibrary> {
        &self.inner.models
    }

    pub fn permissions(&self) -> &Arc<dyn PermissionChecker> {
        &self.inner.permissions
    }

    /// What only the platform can answer: asking for a permission, opening the settings. `None` on a
    /// build with no platform behind it, where the screens simply leave those buttons out.
    pub fn device(&self) -> Option<&Arc<dyn PlatformPermissions>> {
        self.inner.device.as_ref()
    }

    /// The device's file browser. `None` where there is none to open; see [`crate::exchange`].
    pub fn documents(&self) -> Option<&Arc<dyn DocumentPicker>> {
        self.inner.documents.as_ref()
    }

    pub fn paths(&self) -> &AppPaths {
        &self.inner.paths
    }
}

/// The offline recognition engine of this build. Without the `device` feature, every language reads
/// as unavailable and the `listener` service says so instead of pretending to listen.
#[cfg(not(target_arch = "wasm32"))]
fn recognizer_for(models: &Arc<ModelStore>) -> Arc<dyn SpeechRecognizer> {
    #[cfg(feature = "vosk")]
    {
        return Arc::new(next_listener::vosk_engine::VoskEngine::new(Arc::clone(models)));
    }
    #[cfg(not(feature = "vosk"))]
    {
        let _ = models;
        Arc::new(UnavailableRecognizer)
    }
}

/// Where this build keeps its data: files and SQLite on a device, the browser's own storage on the web.
/// Everything above this — the engine, the services, the backup — is the same code either way.
struct DataStores {
    activities: Arc<dyn ActivityRepository>,
    dashboards: Arc<dyn DashboardRepository>,
    /// The same dashboards, as the `dashboard` service wants them.
    dashboard_source: Arc<dyn DashboardSource>,
    bi: Arc<dyn BiRepository>,
}

impl DataStores {
    #[cfg(not(target_arch = "wasm32"))]
    fn open(paths: &AppPaths) -> Result<Self, String> {
        let activities = Arc::new(JsonActivityRepository::new(
            paths.activities_file(),
            SampleActivities::all(),
        ));
        let dashboards = Arc::new(JsonDashboardRepository::new(paths.dashboards_file()));
        let database = NextDatabase::open(paths.database_file()).map_err(|error| error.to_string())?;
        Ok(Self {
            activities,
            dashboards: Arc::clone(&dashboards) as Arc<dyn DashboardRepository>,
            dashboard_source: dashboards as Arc<dyn DashboardSource>,
            bi: Arc::new(SqliteBiRepository::new(database)),
        })
    }

    /// The browser keeps the very same JSON under its own keys, so a backup written by a phone imports
    /// here and the other way round. The runs, which SQLite holds on a device, are one JSON document.
    #[cfg(target_arch = "wasm32")]
    fn open(_paths: &AppPaths) -> Result<Self, String> {
        use next_web::LocalBlob;

        let activities = Arc::new(JsonActivityRepository::with_blob(
            Box::new(LocalBlob::new("activities.json")),
            SampleActivities::all(),
        ));
        let dashboards = Arc::new(JsonDashboardRepository::with_blob(Box::new(LocalBlob::new(
            "dashboards.json",
        ))));
        Ok(Self {
            activities,
            dashboards: Arc::clone(&dashboards) as Arc<dyn DashboardRepository>,
            dashboard_source: dashboards as Arc<dyn DashboardSource>,
            bi: Arc::new(next_web::BrowserBiRepository::open()),
        })
    }
}

/// The clock: the system's on a device, the browser's own in a page.
fn clock() -> Arc<dyn Clock> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Arc::new(next_core::time::SystemClock)
    }
    #[cfg(target_arch = "wasm32")]
    {
        next_web::clock()
    }
}

/// What the `listener` service listens with: the offline engine and the installed packs on a device,
/// the browser's own recognizer in a page.
#[cfg(not(target_arch = "wasm32"))]
fn listener_deps(platform: &Platform, clock: &Arc<dyn Clock>) -> ListenerDeps {
    let models = Arc::new(ModelStore::new(
        platform.paths.models_dir(),
        ModelCatalog::bundled(),
        Arc::clone(&platform.downloader),
    ));
    let recognizer = recognizer_for(&models);
    ListenerDeps {
        spotter: Arc::new(KeywordSpotter::new(
            Arc::clone(&platform.audio),
            recognizer,
            Arc::clone(clock),
        )),
        models: models as Arc<dyn PackLibrary>,
    }
}

#[cfg(target_arch = "wasm32")]
fn listener_deps(_platform: &Platform, clock: &Arc<dyn Clock>) -> ListenerDeps {
    ListenerDeps {
        spotter: Arc::new(next_web::BrowserListener::new(Arc::clone(clock))),
        models: Arc::new(next_web::BrowserPacks::new()),
    }
}
