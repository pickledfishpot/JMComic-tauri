mod model;
mod service;

pub use model::{ReadingProgress, ReadingProgressInput};
pub use service::ReadingService;

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::{CoreError, download::DownloadService, reader::MockReaderTransport};

    const CHAPTER_ID: &str = "100002-chapter-001";

    fn service(temp: &TempDir) -> ReadingService {
        ReadingService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
        )
    }

    fn input(chapter_id: &str, page_index: u32) -> ReadingProgressInput {
        ReadingProgressInput {
            chapter_id: chapter_id.to_owned(),
            catalog_id: "100002".into(),
            catalog_title: "Tauri Field Guide".into(),
            author: "WebView Team".into(),
            title: if chapter_id == CHAPTER_ID {
                "Typed commands".into()
            } else {
                "Async transports".into()
            },
            page_index,
            page_count: 3,
        }
    }

    #[test]
    fn progress_survives_reopen_and_upserts_chapter() {
        let temp = TempDir::new().unwrap();
        let initial = service(&temp);
        initial.save(input(CHAPTER_ID, 2)).unwrap();
        initial.save(input(CHAPTER_ID, 1)).unwrap();

        let reopened = service(&temp);
        let progress = reopened.get(CHAPTER_ID).unwrap().unwrap();

        assert_eq!(progress.page_index, 1);
        assert_eq!(progress.catalog_title, "Tauri Field Guide");
        assert!(!progress.offline_available);
        assert_eq!(reopened.recent().unwrap().len(), 1);
    }

    #[test]
    fn recent_reading_is_sorted_by_update_time() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.save(input(CHAPTER_ID, 1)).unwrap();
        service.save(input("100002-chapter-002", 2)).unwrap();
        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute_batch(
                "UPDATE reading_progress SET updated_at = 100 WHERE chapter_id = '100002-chapter-001';
                 UPDATE reading_progress SET updated_at = 200 WHERE chapter_id = '100002-chapter-002';",
            )
            .unwrap();
        drop(connection);

        let recent = service.recent().unwrap();

        assert_eq!(recent[0].chapter_id, "100002-chapter-002");
        assert_eq!(recent[1].chapter_id, CHAPTER_ID);
    }

    #[test]
    fn invalid_pages_and_ids_are_rejected() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);

        let zero = service.save(input(CHAPTER_ID, 0)).unwrap_err();
        let beyond = service.save(input(CHAPTER_ID, 4)).unwrap_err();
        let invalid_id = service.save(input("../escape", 1)).unwrap_err();

        assert!(matches!(zero, CoreError::InvalidInput(_)));
        assert!(matches!(beyond, CoreError::InvalidInput(_)));
        assert!(matches!(invalid_id, CoreError::InvalidId(_)));
    }

    #[tokio::test]
    async fn offline_availability_tracks_complete_local_files() {
        let temp = TempDir::new().unwrap();
        let downloads = DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            MockReaderTransport::default(),
        );
        downloads.create_or_retry(CHAPTER_ID).await.unwrap();
        downloads
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        let service = service(&temp);
        service.save(input(CHAPTER_ID, 2)).unwrap();

        assert!(service.get(CHAPTER_ID).unwrap().unwrap().offline_available);
        std::fs::remove_file(
            temp.path()
                .join("downloads/100002")
                .join(CHAPTER_ID)
                .join("0001.svg"),
        )
        .unwrap();
        assert!(!service.get(CHAPTER_ID).unwrap().unwrap().offline_available);
    }
}
