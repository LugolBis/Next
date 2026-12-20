//! Names of the `bi` service, shared with the dashboard editor without depending on the services crate.

use crate::engine::VariableNameList;
use crate::model::{Activity, StepTree};

/// The `bi` service identifier.
pub const BI_SERVICE_ID: &str = "bi";

/// The `bi` parameter holding the variable names to record.
pub const BI_PARAM_VARIABLES: &str = "variables_a_stocker";

/// Variables this activity actually records (those listed in its `bi` steps). Failing that, every known
/// variable (globals plus step outputs): the editor uses them as suggestions.
pub fn recorded_variables(activity: &Activity) -> Vec<String> {
    let all = StepTree::all_steps(&activity.steps);
    let mut recorded: Vec<String> = Vec::new();
    for step in all.iter().filter(|step| step.service_id == BI_SERVICE_ID) {
        for name in VariableNameList::parse(step.params.get(BI_PARAM_VARIABLES).map(String::as_str).unwrap_or("")) {
            if !recorded.contains(&name) {
                recorded.push(name);
            }
        }
    }
    if !recorded.is_empty() {
        return recorded;
    }

    let mut fallback: Vec<String> = Vec::new();
    for name in activity
        .variables
        .iter()
        .map(|variable| variable.name.clone())
        .chain(all.iter().filter_map(|step| step.output_variable.clone()))
    {
        if !name.trim().is_empty() && !fallback.contains(&name) {
            fallback.push(name);
        }
    }
    fallback
}
