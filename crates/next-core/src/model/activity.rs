//! An activity: an ordered sequence of service calls plus its global variables.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A fresh identifier for an activity, a step, a dashboard or a widget.
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

/// An "activity": an ordered sequence of service calls plus global variables. This is exactly what is
/// persisted in `activities.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    #[serde(default = "new_id")]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Global variables, kept as an ordered list for the editor; names must be unique.
    #[serde(default)]
    pub variables: Vec<Variable>,
    #[serde(default)]
    pub steps: Vec<ServiceCall>,
}

impl Activity {
    /// An empty activity named `name`, with a fresh identifier.
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            name: name.into(),
            description: String::new(),
            variables: Vec::new(),
            steps: Vec::new(),
        }
    }

    /// Global variables as a name-to-value map, which is what the engine starts a run with.
    pub fn globals(&self) -> BTreeMap<String, String> {
        self.variables
            .iter()
            .map(|v| (v.name.clone(), v.value.clone()))
            .collect()
    }
}

impl Default for Activity {
    fn default() -> Self {
        Self::named("")
    }
}

/// A global variable: `WORD = "hello"`, usable as `$WORD` or `${WORD}` inside parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    #[serde(default)]
    pub value: String,
}

impl Variable {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// One service call in the sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceCall {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(rename = "serviceId")]
    pub service_id: String,
    /// Raw parameter values, before resolution, indexed by name.
    #[serde(default)]
    pub params: BTreeMap<String, String>,
    /// When set, the service output is stored in this variable, visible to later steps.
    #[serde(default, rename = "outputVariable", skip_serializing_if = "Option::is_none")]
    pub output_variable: Option<String>,
    /// Nested steps of a "block" service, keyed by slot name (`loop`: `body`, `stopWhen`). Empty for
    /// an ordinary service; older JSON files without this field still load.
    #[serde(default)]
    pub slots: BTreeMap<String, Vec<ServiceCall>>,
}

impl ServiceCall {
    /// A call of `service_id` with a fresh identifier and no parameters.
    pub fn new(service_id: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            service_id: service_id.into(),
            params: BTreeMap::new(),
            output_variable: None,
            slots: BTreeMap::new(),
        }
    }

    /// Builder shorthand: sets one raw parameter.
    pub fn with_param(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(name.into(), value.into());
        self
    }

    /// Builder shorthand: names the variable that receives this step's output.
    pub fn storing(mut self, variable: impl Into<String>) -> Self {
        self.output_variable = Some(variable.into());
        self
    }

    /// Builder shorthand: fills one slot with nested steps.
    pub fn with_slot(mut self, slot: impl Into<String>, steps: Vec<ServiceCall>) -> Self {
        self.slots.insert(slot.into(), steps);
        self
    }

    /// Raw value of `name`, ignoring a blank one (the editor stores empty strings for cleared fields).
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.trim().is_empty())
    }

    /// Nested steps of `slot`, or an empty slice.
    pub fn slot(&self, slot: &str) -> &[ServiceCall] {
        self.slots.get(slot).map(Vec::as_slice).unwrap_or(&[])
    }
}
