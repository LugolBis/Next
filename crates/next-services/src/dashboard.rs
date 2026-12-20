//! The `dashboard` service: evaluates a saved dashboard and returns its text summary.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::bi::DashboardEvaluator;
use next_core::model::Dashboard;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams,
};

/// Where the service looks a dashboard up. Implemented by the dashboard repository, so this crate does
/// not depend on storage.
#[async_trait]
pub trait DashboardSource: Send + Sync {
    /// Finds a dashboard by identifier **or** by name (case insensitively).
    async fn find_by_id_or_name(&self, query: &str) -> NextResult<Option<Dashboard>>;
}

/// Service `dashboard`: evaluates a saved dashboard (through the BI API) and returns its **text
/// summary** as output (e.g. "Temps de réaction: Mesures 12, Moyenne 842 ms, …"), reusable by a
/// `speaker` step (`$SUMMARY`). The graphical rendering is the app's "Previous" screen.
pub struct DashBoardService {
    dashboards: Arc<dyn DashboardSource>,
    evaluator: Arc<DashboardEvaluator>,
}

impl DashBoardService {
    pub fn new(dashboards: Arc<dyn DashboardSource>, evaluator: Arc<DashboardEvaluator>) -> Self {
        Self { dashboards, evaluator }
    }
}

#[async_trait]
impl NextService for DashBoardService {
    fn id(&self) -> &'static str {
        "dashboard"
    }

    fn display_name(&self) -> &'static str {
        "DashBoard"
    }

    fn description(&self) -> &'static str {
        "Évalue un DashBoard et renvoie son résumé texte (à stocker dans une variable)."
    }

    /// Renvoie le résumé texte du tableau de bord.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new(
            "dashboard",
            "Nom (ou identifiant) du DashBoard à évaluer",
        )]
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let query = params.string("dashboard")?;
        let dashboard =
            self.dashboards.find_by_id_or_name(query).await?.ok_or_else(|| {
                NextError::invalid_parameter("dashboard", format!("aucun DashBoard nommé « {query} »"))
            })?;
        let result = self.evaluator.evaluate(&dashboard).await?;
        Ok(ServiceOutput::value(result.summary_text()))
    }
}
