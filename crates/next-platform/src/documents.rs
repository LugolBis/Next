//! Files the user picks, anywhere on the device.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::NextResult;

/// The system's own file browser: the user goes where they like, and the app only ever sees the one file
/// they settle on. That is why it takes no permission.
#[async_trait]
pub trait DocumentPicker: Send + Sync {
    /// Lets the user choose a file and returns its text, or `None` when they give up.
    async fn open(&self) -> NextResult<Option<String>>;

    /// Lets the user choose where `text` goes, offering `name`. Returns the name it was saved under, or
    /// `None` when they give up.
    async fn save(&self, name: &str, text: &str) -> NextResult<Option<String>>;
}

/// The picker this build offers, when it has one.
pub fn default_document_picker() -> Option<Arc<dyn DocumentPicker>> {
    #[cfg(target_os = "android")]
    {
        Some(Arc::new(crate::android::AndroidDocuments))
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}
