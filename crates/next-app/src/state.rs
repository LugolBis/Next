//! Everything the screens share: the repositories, the registry, the engine and the run controller.

use std::sync::Arc;

use next_core::bi::{BiRepository, DashboardEvaluator};
use next_core::engine::ActivityEngine;
use next_core::model::SampleActivities;
use next_core::permission::PermissionChecker;
use next_core::registry::ServiceRegistry;
use next_core::time::{Clock, SystemClock};
use next_listener::{KeywordSpotter, ModelCatalog, ModelStore, SpeechRecognizer, UnavailableRecognizer};
use next_platform::paths::AppPaths;
use next_platform::permissions::{default_platform_permissions, PlatformPermissions};
use next_platform::Platform;
use next_runtime::RunController;
use next_services::{all_services, ListenerDeps, ServiceDeps};
use next_storage::{
    ActivityRepository, BackupManager, DashboardRepository, JsonActivityRepository, JsonDashboardRepository,
    NextDatabase, SqliteBiRepository,
};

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
    models: Arc<ModelStore>,
    permissions: Arc<dyn PermissionChecker>,
    device: Option<Arc<dyn PlatformPermissions>>,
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
        let paths = AppPaths::platform_default().map_err(|error| format!("Dossier de données illisible : {error}"))?;
        Self::with_platform(Platform::detect(paths))
    }

    /// The same wiring on a given platform: the tests, and the builds without the device features,
    /// pass [`Platform::inert`].
    pub fn with_platform(platform: Platform) -> Result<Self, String> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let paths = platform.paths.clone();

        let activities: Arc<dyn ActivityRepository> = Arc::new(JsonActivityRepository::new(
            paths.activities_file(),
            SampleActivities::all(),
        ));
        let dashboard_repository = Arc::new(JsonDashboardRepository::new(paths.dashboards_file()));
        let dashboards: Arc<dyn DashboardRepository> =
            Arc::clone(&dashboard_repository) as Arc<dyn DashboardRepository>;

        let database = NextDatabase::open(paths.database_file()).map_err(|error| error.to_string())?;
        let bi: Arc<dyn BiRepository> = Arc::new(SqliteBiRepository::new(database));
        let evaluator = Arc::new(DashboardEvaluator::with_clock(Arc::clone(&bi), Arc::clone(&clock)));

        let models = Arc::new(ModelStore::new(
            paths.models_dir(),
            ModelCatalog::bundled(),
            Arc::clone(&platform.downloader),
        ));
        let recognizer = recognizer_for(&models);
        let spotter = KeywordSpotter::new(Arc::clone(&platform.audio), recognizer, Arc::clone(&clock));

        let deps = ServiceDeps {
            clock: Arc::clone(&clock),
            bi: Arc::clone(&bi),
            dashboards: Arc::clone(&dashboard_repository) as Arc<dyn next_services::DashboardSource>,
            evaluator: Arc::clone(&evaluator),
            speech: Arc::clone(&platform.speech),
            vibration: Arc::clone(&platform.vibration),
            listener: Arc::new(ListenerDeps {
                spotter,
                models: Arc::clone(&models),
            }),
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

    pub fn models(&self) -> &Arc<ModelStore> {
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

    pub fn paths(&self) -> &AppPaths {
        &self.inner.paths
    }
}

/// The offline recognition engine of this build. Without the `device` feature, every language reads
/// as unavailable and the `listener` service says so instead of pretending to listen.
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
