//! Downloading an optional resource, with progress and cancellation.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::{NextError, NextResult};

/// Progress of a download, reported as often as the transport allows.
pub type OnProgress = Arc<dyn Fn(u8) + Send + Sync>;

/// Fetches a file over HTTP. Behind a trait so the listener's model manager is testable without a
/// network, and so a host app may route downloads through the platform's own download manager.
#[async_trait]
pub trait Downloader: Send + Sync {
    /// Downloads `url` to `destination`, reporting progress from 0 to 100. It must write atomically:
    /// a partial file is never left where a caller would take it for a complete one.
    async fn download(&self, url: &str, destination: &Path, on_progress: OnProgress) -> NextResult<u64>;
}

/// No network: builds without the `download` feature, and the tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineDownloader;

#[async_trait]
impl Downloader for OfflineDownloader {
    async fn download(&self, _url: &str, _destination: &Path, _on_progress: OnProgress) -> NextResult<u64> {
        Err(NextError::ServiceUnavailable(
            "Téléchargement indisponible dans cette version de l'application.".into(),
        ))
    }
}

/// Copies from the local file system, for tests and for installing a pack from a file the user picked.
#[derive(Debug, Default, Clone, Copy)]
pub struct FileDownloader;

#[async_trait]
impl Downloader for FileDownloader {
    async fn download(&self, url: &str, destination: &Path, on_progress: OnProgress) -> NextResult<u64> {
        let source = PathBuf::from(url.strip_prefix("file://").unwrap_or(url));
        let destination = destination.to_path_buf();
        tokio::task::spawn_blocking(move || {
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent).map_err(io_error)?;
            }
            let written = std::fs::copy(&source, &destination).map_err(io_error)?;
            on_progress(100);
            Ok(written)
        })
        .await
        .map_err(|e| NextError::ServiceUnavailable(format!("Copie interrompue : {e}")))?
    }
}

/// The downloader this build offers.
pub fn default_downloader() -> Arc<dyn Downloader> {
    #[cfg(feature = "download")]
    {
        Arc::new(HttpDownloader)
    }
    #[cfg(not(feature = "download"))]
    {
        Arc::new(OfflineDownloader)
    }
}

fn io_error(e: std::io::Error) -> NextError {
    NextError::ServiceUnavailable(format!("Écriture impossible : {e}"))
}

#[cfg(feature = "download")]
pub use http::HttpDownloader;

/// A stand-in so the type name resolves in builds without the feature.
#[cfg(not(feature = "download"))]
pub type HttpDownloader = OfflineDownloader;

#[cfg(feature = "download")]
mod http {
    //! HTTPS downloads through `ureq` with rustls, which needs no system TLS stack on Android or iOS.

    use std::io::{Read, Write};
    use std::path::Path;

    use async_trait::async_trait;
    use next_core::service::{NextError, NextResult};

    use super::{io_error, Downloader, OnProgress};

    /// Read in chunks this big, so progress moves smoothly without thrashing the channel.
    const CHUNK: usize = 64 * 1024;

    /// Downloads over HTTPS.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct HttpDownloader;

    #[async_trait]
    impl Downloader for HttpDownloader {
        async fn download(&self, url: &str, destination: &Path, on_progress: OnProgress) -> NextResult<u64> {
            let url = url.to_string();
            let destination = destination.to_path_buf();
            // `ureq` is blocking, so it runs off the async runtime; dropping the task's future lets the
            // blocking read finish on its own and the partial file is discarded on the next attempt.
            tokio::task::spawn_blocking(move || {
                let response = ureq::get(&url)
                    .call()
                    .map_err(|e| NextError::ServiceUnavailable(format!("Téléchargement impossible : {e}")))?;
                let total: u64 = response
                    .headers()
                    .get("content-length")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);

                if let Some(parent) = destination.parent() {
                    std::fs::create_dir_all(parent).map_err(io_error)?;
                }
                // Write to a temporary file and rename, so a partial download is never mistaken for a
                // complete one.
                let partial = destination.with_extension("part");
                let mut file = std::fs::File::create(&partial).map_err(io_error)?;
                let mut reader = response.into_body().into_reader();
                let mut buffer = vec![0u8; CHUNK];
                let mut written: u64 = 0;
                let mut last_percent = 0u8;

                loop {
                    let read = reader
                        .read(&mut buffer)
                        .map_err(|e| NextError::ServiceUnavailable(format!("Téléchargement interrompu : {e}")))?;
                    if read == 0 {
                        break;
                    }
                    file.write_all(&buffer[..read]).map_err(io_error)?;
                    written += read as u64;
                    if total > 0 {
                        let percent = ((written * 100) / total).min(100) as u8;
                        if percent != last_percent {
                            last_percent = percent;
                            on_progress(percent);
                        }
                    }
                }

                file.flush().map_err(io_error)?;
                drop(file);
                std::fs::rename(&partial, &destination).map_err(io_error)?;
                on_progress(100);
                Ok(written)
            })
            .await
            .map_err(|e| NextError::ServiceUnavailable(format!("Téléchargement interrompu : {e}")))?
        }
    }
}
