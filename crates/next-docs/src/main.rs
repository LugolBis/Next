//! Prints Next's service catalogue as JSON, on stdout.
//!
//! Every fact comes from the services themselves, through [`NextService`]: no source file is parsed,
//! so the catalogue cannot drift from the code. `doc/main.py` turns this JSON into the skill.
//!
//! The services are built with stand-in platform dependencies (no microphone, no voice, no database):
//! nothing here runs a service, it only reads what each one declares.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::bi::{BiRepository, DashboardEvaluator, DeltaSpec, Run, RunFilters, RunSummary, Stats};
use next_core::model::Dashboard;
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextResult, NextService, ParamType};
use next_core::time::SystemClock;
use next_listener::models::{ModelCatalog, ModelStore};
use next_listener::recognizer::UnavailableRecognizer;
use next_listener::KeywordSpotter;
use next_platform::audio::NoAudioCapture;
use next_platform::download::Downloader;
use next_platform::speech::NoSpeech;
use next_platform::vibration::NoVibrator;
use next_services::{all_services, DashboardSource, ListenerDeps, ServiceDeps};
use serde::Serialize;

/// One service, as the documentation needs it.
#[derive(Serialize)]
struct ServiceEntry {
    id: String,
    display_name: String,
    description: String,
    parameters: Vec<ParamEntry>,
    required_permissions: Vec<String>,
    requires_foreground: bool,
    slots: Vec<SlotEntry>,
    /// True when the service returns a value worth storing in `outputVariable`.
    has_output: bool,
}

#[derive(Serialize)]
struct ParamEntry {
    name: String,
    /// The parameter's type, spelled as the editor and the old Kotlin catalogue did.
    #[serde(rename = "type")]
    param_type: String,
    required: bool,
    default: Option<String>,
    description: String,
    /// The value is a list of variable *names*, which the engine does not substitute.
    variable_list: bool,
    /// The value is an expression of Next's little language.
    expression: bool,
}

#[derive(Serialize)]
struct SlotEntry {
    name: String,
    label: String,
    description: String,
    /// The only service identifiers this slot accepts, when it is restricted.
    accepts: Option<Vec<String>>,
}

/// A BI that holds nothing: the catalogue never records a run.
struct NoBi;

#[async_trait]
impl BiRepository for NoBi {
    async fn record_run(&self, _: &str, _: i64, _: BTreeMap<String, String>) -> NextResult<()> {
        Ok(())
    }

    async fn list_runs(&self, _: &str, _: RunFilters) -> NextResult<Vec<Run>> {
        Ok(Vec::new())
    }

    async fn run_summary(&self, _: &str, _: RunFilters) -> NextResult<RunSummary> {
        Ok(RunSummary::default())
    }

    async fn run_stats(&self, activity_id: &str, _: RunFilters, deltas: Vec<DeltaSpec>) -> NextResult<Stats> {
        Ok(next_core::bi::StatsCalculator::compute(activity_id, Vec::new(), deltas))
    }

    async fn delete_run(&self, _: &str, _: i64) -> NextResult<()> {
        Ok(())
    }

    async fn delete_runs(&self, _: &str) -> NextResult<()> {
        Ok(())
    }

    async fn activity_ids(&self) -> NextResult<Vec<String>> {
        Ok(Vec::new())
    }

    async fn export_all(&self) -> NextResult<Vec<Run>> {
        Ok(Vec::new())
    }

    async fn import_all(&self, _: Vec<Run>) -> NextResult<usize> {
        Ok(0)
    }
}

/// No saved dashboard.
struct NoDashboards;

#[async_trait]
impl DashboardSource for NoDashboards {
    async fn find_by_id_or_name(&self, _: &str) -> NextResult<Option<Dashboard>> {
        Ok(None)
    }
}

/// Downloads nothing: the catalogue installs no language pack.
struct NoDownloads;

#[async_trait]
impl Downloader for NoDownloads {
    async fn download(&self, _: &str, _: &Path, _: Arc<dyn Fn(u8) + Send + Sync>) -> NextResult<u64> {
        Err(NextError::ServiceUnavailable("hors ligne".into()))
    }
}

fn type_name(param_type: ParamType) -> &'static str {
    match param_type {
        ParamType::String => "STRING",
        ParamType::Int => "INT",
        ParamType::Decimal => "DECIMAL",
        ParamType::Boolean => "BOOL",
    }
}

/// Every bundled service, built with stand-in platform dependencies.
fn services() -> Vec<Arc<dyn NextService>> {
    let clock = Arc::new(SystemClock);
    let bi: Arc<dyn BiRepository> = Arc::new(NoBi);
    let models = Arc::new(ModelStore::new(
        std::env::temp_dir().join("next-catalog-models"),
        ModelCatalog::bundled(),
        Arc::new(NoDownloads),
    ));
    let deps = ServiceDeps {
        clock: clock.clone(),
        bi: Arc::clone(&bi),
        dashboards: Arc::new(NoDashboards),
        evaluator: Arc::new(DashboardEvaluator::new(bi)),
        speech: Arc::new(NoSpeech),
        vibration: Arc::new(NoVibrator::default()),
        listener: Arc::new(ListenerDeps {
            spotter: Arc::new(KeywordSpotter::new(
                Arc::new(NoAudioCapture),
                Arc::new(UnavailableRecognizer),
                clock,
            )),
            models,
        }),
    };
    all_services(&deps)
}

fn main() {
    // Through the registry, so the catalogue holds exactly what the application registers.
    let registry = ServiceRegistry::new(services());
    let mut entries: Vec<ServiceEntry> = registry
        .all()
        .iter()
        .map(|service| ServiceEntry {
            id: service.id().to_string(),
            display_name: service.display_name().to_string(),
            description: service.description().to_string(),
            parameters: service
                .parameters()
                .into_iter()
                .map(|param| ParamEntry {
                    name: param.name.clone(),
                    param_type: type_name(param.param_type).to_string(),
                    required: param.required,
                    default: param.default_value.clone(),
                    description: param.description.clone(),
                    variable_list: param.variable_list,
                    expression: param.expression,
                })
                .collect(),
            required_permissions: service.required_permissions().into_iter().map(str::to_string).collect(),
            requires_foreground: service.requires_foreground(),
            slots: service
                .slots()
                .into_iter()
                .map(|slot| SlotEntry {
                    name: slot.name,
                    label: slot.label,
                    description: slot.description,
                    accepts: slot.accepts,
                })
                .collect(),
            has_output: service.has_output(),
        })
        .collect();
    entries.sort_by(|left, right| left.id.cmp(&right.id));

    let json = serde_json::to_string_pretty(&entries).expect("un catalogue sérialisable");
    println!("{json}");
}
