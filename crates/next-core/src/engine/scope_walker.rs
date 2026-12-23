//! Walks the activity *in execution order*, following the variable scoping rules:
//!
//!  - global variables are visible everywhere, nested blocks included;
//!  - a step's named output (`output_variable`) and the variables it defines itself
//!    ([`NextService::defined_variables`], e.g. the target of a `set`) are visible to every later step,
//!    *inside as well as after* a block;
//!  - a block may declare *local* variables ([`NextService::scoped_variables`], e.g. a loop index):
//!    visible only in its slots, removed on the way out when they did not exist before;
//!  - a block's slots are walked in declaration order, so "Arrêter quand" sees what "Répéter" defines.
//!
//! One implementation serves both validation and the editor's variable suggestions, so the two cannot
//! drift apart.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::variable_resolver::VariableResolver;
use crate::model::{Activity, ServiceCall};
use crate::registry::ServiceRegistry;
use crate::service::NextService;

/// What a visitor is told about one step.
pub struct ScopeVisit<'a> {
    pub step: &'a ServiceCall,
    /// `None` when the service is unknown.
    pub service: Option<&'a Arc<dyn NextService>>,
    /// Variables visible *just before* this step.
    pub visible: &'a BTreeSet<String>,
    pub depth: usize,
}

/// Walks an activity following the scoping rules.
pub struct ScopeWalker;

impl ScopeWalker {
    /// Calls `visitor` on every step, in execution order.
    pub fn walk<F>(activity: &Activity, registry: &ServiceRegistry, mut visitor: F)
    where
        F: FnMut(ScopeVisit<'_>),
    {
        let mut defined: BTreeSet<String> = activity
            .variables
            .iter()
            .filter(|variable| VariableResolver::is_valid_name(&variable.name))
            .map(|variable| variable.name.clone())
            .collect();
        walk_steps(&activity.steps, &mut defined, registry, &mut visitor, 0);
    }

    /// Variables visible just before each step, keyed by step identifier: the editor's suggestions.
    pub fn visible_before(activity: &Activity, registry: &ServiceRegistry) -> BTreeMap<String, Vec<String>> {
        let mut result = BTreeMap::new();
        Self::walk(activity, registry, |visit| {
            result.insert(visit.step.id.clone(), visit.visible.iter().cloned().collect());
        });
        result
    }
}

fn walk_steps<F>(
    steps: &[ServiceCall],
    defined: &mut BTreeSet<String>,
    registry: &ServiceRegistry,
    visitor: &mut F,
    depth: usize,
) where
    F: FnMut(ScopeVisit<'_>),
{
    for step in steps {
        let service = registry.find(&step.service_id);
        {
            let snapshot = defined.clone();
            visitor(ScopeVisit {
                step,
                service: service.as_ref(),
                visible: &snapshot,
                depth,
            });
        }

        if let Some(service) = service.as_ref() {
            let slots = service.slots();
            if !slots.is_empty() {
                let scoped: BTreeSet<String> = service
                    .scoped_variables(step)
                    .into_iter()
                    .filter(|name| VariableResolver::is_valid_name(name))
                    .collect();
                let introduced: Vec<String> = scoped.iter().filter(|name| !defined.contains(*name)).cloned().collect();
                defined.extend(scoped);
                for slot in slots {
                    walk_steps(step.slot(&slot.name), defined, registry, visitor, depth + 1);
                }
                for name in introduced {
                    defined.remove(&name);
                }
            }
            defined.extend(
                service
                    .defined_variables(step)
                    .into_iter()
                    .filter(|name| VariableResolver::is_valid_name(name)),
            );
        }

        if let Some(output) = step.output_variable.as_deref() {
            if VariableResolver::is_valid_name(output) {
                defined.insert(output.to_string());
            }
        }
    }
}
