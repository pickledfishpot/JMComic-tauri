pub mod catalog;
mod core;
pub mod download;
pub mod favorite;
mod model;
pub mod offline;
pub mod progress;
pub mod reader;
pub mod session;
mod storage;
mod transport;
mod upstream;

pub use core::PocCore;
pub use model::{
    CatalogItem, DownloadProgress, DownloadRecord, DownloadStatus, ImagePayload, MockOptions,
    PocSnapshot,
};
pub use transport::{MockTransport, Transport, TransportResponse};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("unknown mock resource: {0}")]
    UnknownResource(String),
    #[error("transport error: {0}")]
    Transport(String),
    #[error("invalid identifier: {0}")]
    InvalidId(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("unauthorized")]
    Unauthorized,
    #[error("secure store error: {0}")]
    SecureStore(String),
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("unsupported database schema version: {0}")]
    UnsupportedSchema(u32),
    #[error("download cancelled")]
    Cancelled,
    #[error("download paused")]
    Paused,
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use tempfile::TempDir;

    use super::*;

    fn database_path(temp: &TempDir) -> std::path::PathBuf {
        temp.path().join("poc.sqlite")
    }

    #[test]
    fn catalog_and_image_survive_reopen() {
        let temp = TempDir::new().unwrap();
        let path = database_path(&temp);

        let item = {
            let core = PocCore::open_mock(&path).unwrap();
            core.refresh_catalog().unwrap()
        };
        assert_eq!(item.id, "mock-item");

        let core = PocCore::open_mock(&path).unwrap();
        let snapshot = core.snapshot().unwrap();
        assert_eq!(snapshot.catalog, vec![item]);

        let image = core.image("mock-cover").unwrap();
        assert_eq!(image.content_type, "image/svg+xml");
        assert!(
            String::from_utf8(image.bytes)
                .unwrap()
                .contains("Mock image protocol")
        );
    }

    #[test]
    fn reader_images_are_distinct_svg_pages() {
        let temp = TempDir::new().unwrap();
        let core = PocCore::open_mock(&database_path(&temp)).unwrap();

        let first = core.image("reader-100002-chapter-001-page-001").unwrap();
        let second = core.image("reader-100002-chapter-001-page-002").unwrap();

        assert_eq!(first.content_type, "image/svg+xml");
        assert!(
            String::from_utf8(first.bytes.clone())
                .unwrap()
                .contains("Reader mock page 1")
        );
        assert_ne!(first.bytes, second.bytes);
    }

    #[test]
    fn download_commits_atomically_and_persists_completion() {
        let temp = TempDir::new().unwrap();
        let path = database_path(&temp);
        let output = temp.path().join("downloads");
        let mut events = Vec::new();

        let record = {
            let core = PocCore::open_mock(&path).unwrap();
            core.download(
                "task-complete",
                "mock-item",
                &output,
                |event| events.push(event),
                || false,
            )
            .unwrap()
        };

        assert_eq!(record.status, DownloadStatus::Completed);
        assert!(!output.join("mock-item.part").exists());
        assert!(output.join("mock-item.txt").exists());
        assert_eq!(events.first().unwrap().status, DownloadStatus::Queued);
        assert_eq!(events.last().unwrap().status, DownloadStatus::Completed);
        assert_eq!(
            events.last().unwrap().downloaded_bytes,
            events.last().unwrap().total_bytes
        );

        let reopened = PocCore::open_mock(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap().downloads, vec![record]);
    }

    #[test]
    fn download_cancellation_preserves_part_file_and_state() {
        let temp = TempDir::new().unwrap();
        let path = database_path(&temp);
        let output = temp.path().join("downloads");
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_in_callback = Arc::clone(&cancelled);
        let should_cancel = Arc::clone(&cancelled);

        let core = PocCore::open_mock(&path).unwrap();
        let error = core
            .download(
                "task-cancel",
                "mock-item",
                &output,
                move |event| {
                    if event.downloaded_bytes > 0 {
                        cancel_in_callback.store(true, Ordering::SeqCst);
                    }
                },
                move || should_cancel.load(Ordering::SeqCst),
            )
            .unwrap_err();

        assert!(matches!(error, CoreError::Cancelled));
        assert!(output.join("mock-item.part").exists());
        assert!(!output.join("mock-item.txt").exists());

        let reopened = PocCore::open_mock(&path).unwrap();
        let downloads = reopened.snapshot().unwrap().downloads;
        assert_eq!(downloads.len(), 1);
        assert_eq!(downloads[0].status, DownloadStatus::Cancelled);
    }

    #[test]
    fn injected_failure_is_persisted() {
        let temp = TempDir::new().unwrap();
        let path = database_path(&temp);
        let output = temp.path().join("downloads");
        let mut core = PocCore::open_mock(&path).unwrap();
        core.set_mock_options(MockOptions {
            delay_ms: 0,
            fail_download: true,
        });

        let error = core
            .download("task-failure", "mock-item", &output, |_| {}, || false)
            .unwrap_err();

        assert!(matches!(error, CoreError::Transport(_)));
        assert!(!output.join("mock-item.part").exists());
        assert!(!output.join("mock-item.txt").exists());

        let reopened = PocCore::open_mock(&path).unwrap();
        let downloads = reopened.snapshot().unwrap().downloads;
        assert_eq!(downloads.len(), 1);
        assert_eq!(downloads[0].status, DownloadStatus::Failed);
    }

    #[test]
    fn unsupported_schema_is_rejected_before_migration() {
        let temp = TempDir::new().unwrap();
        let path = database_path(&temp);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 10).unwrap();
        drop(connection);

        let error = match PocCore::open_mock(&path) {
            Ok(_) => panic!("schema v10 must be rejected"),
            Err(error) => error,
        };

        assert!(matches!(error, CoreError::UnsupportedSchema(10)));
    }

    #[test]
    fn identifiers_cannot_escape_output_directory() {
        let temp = TempDir::new().unwrap();
        let core = PocCore::open_mock(&database_path(&temp)).unwrap();

        let error = core
            .download("task-safe", "../escape", temp.path(), |_| {}, || false)
            .unwrap_err();

        assert!(matches!(error, CoreError::InvalidId(_)));
    }
}
