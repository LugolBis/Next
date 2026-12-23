//! The `bi` service: records the chosen variables of the current run.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::bi::{BiRepository, BI_PARAM_VARIABLES, BI_SERVICE_ID};
use next_core::engine::VariableNameList;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams,
};

/// Service `bi`: stores the chosen variables of the current run in SQLite (the `runs` table).
///
/// The `variables_a_stocker` parameter holds variable **names** (`["$T0", "$T_DETECT"]` or
/// `T0, T_DETECT`): the engine does not substitute them (`variable_list`), and the service reads their
/// values from the execution context. A run's key is (activity id, run start instant); several `bi`
/// steps in one execution merge their variables into the same row.
///
/// Output: the run's start instant (epoch millis), which is the key of the row written.
pub struct BiService {
    bi: Arc<dyn BiRepository>,
}

impl BiService {
    pub fn new(bi: Arc<dyn BiRepository>) -> Self {
        Self { bi }
    }
}

#[async_trait]
impl NextService for BiService {
    fn id(&self) -> &'static str {
        BI_SERVICE_ID
    }

    fn display_name(&self) -> &'static str {
        "BI"
    }

    fn description(&self) -> &'static str {
        "Enregistre dans la base locale les variables choisies pour ce run (statistiques : DashBoards)."
    }

    /// Renvoie la clé du run (son instant de démarrage).
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new(
            BI_PARAM_VARIABLES,
            "Noms des variables à stocker : [\"$T0\", \"$T_DETECT\"] ou T0, T_DETECT",
        )
        .as_variable_list()]
    }

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let names = VariableNameList::parse(params.string(BI_PARAM_VARIABLES)?);
        if names.is_empty() {
            return Err(NextError::invalid_parameter(
                BI_PARAM_VARIABLES,
                "indiquez au moins un nom de variable",
            ));
        }
        let mut values = BTreeMap::new();
        for name in names {
            let value = context
                .variables
                .get(&name)
                .ok_or_else(|| NextError::UnresolvedVariable(name.clone()))?;
            values.insert(name, value.clone());
        }
        self.bi
            .record_run(&context.activity_id, context.run_started_at_millis, values)
            .await?;
        Ok(ServiceOutput::value(context.run_started_at_millis.to_string()))
    }
}
