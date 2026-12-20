//! The directory of available services.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::service::{NextError, NextResult, NextService};

/// The directory of available services. Built once from the list the app registers; adding a service
/// never changes this type.
pub struct ServiceRegistry {
    by_id: BTreeMap<&'static str, Arc<dyn NextService>>,
}

impl ServiceRegistry {
    /// Builds the registry.
    ///
    /// # Panics
    /// If two services share an identifier: that is a programming error, caught at startup, exactly as
    /// the Kotlin version did.
    pub fn new(services: Vec<Arc<dyn NextService>>) -> Self {
        let mut by_id: BTreeMap<&'static str, Arc<dyn NextService>> = BTreeMap::new();
        let mut duplicates: Vec<&'static str> = Vec::new();
        for service in services {
            let id = service.id();
            if by_id.insert(id, service).is_some() {
                duplicates.push(id);
            }
        }
        assert!(
            duplicates.is_empty(),
            "Identifiants de service dupliqués : {duplicates:?}"
        );
        Self { by_id }
    }

    /// Every service, sorted by display name.
    pub fn all(&self) -> Vec<Arc<dyn NextService>> {
        let mut services: Vec<Arc<dyn NextService>> = self.by_id.values().cloned().collect();
        services.sort_by_key(|service| service.display_name().to_lowercase());
        services
    }

    pub fn find(&self, id: &str) -> Option<Arc<dyn NextService>> {
        self.by_id.get(id).cloned()
    }

    /// The service with this identifier, or [`NextError::ServiceNotFound`].
    pub fn require(&self, id: &str) -> NextResult<Arc<dyn NextService>> {
        self.find(id).ok_or_else(|| NextError::ServiceNotFound(id.to_string()))
    }

    /// The display name of a service, falling back to its identifier when it is unknown.
    pub fn name_of(&self, id: &str) -> String {
        self.find(id)
            .map(|service| service.display_name().to_string())
            .unwrap_or_else(|| id.to_string())
    }

    /// Frees the resources of every service; one failing does not stop the others.
    pub fn release_all(&self) {
        for service in self.by_id.values() {
            service.release();
        }
    }
}
