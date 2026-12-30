mod model;
mod service;

pub use model::{ChapterDownloadProgress, ChapterDownloadTask};
pub use service::DownloadService;
pub(crate) use service::file_extension;

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use tempfile::TempDir;

    use super::*;
    use crate::{
        CoreError, DownloadStatus, ImagePayload,
        favorite::{FavoriteInput, FavoriteService},
        offline::OfflineService,
        progress::{ReadingProgressInput, ReadingService},
        reader::{MockReaderTransport, ReaderChapter, ReaderPage, ReaderTransport},
    };

    const CHAPTER_ID: &str = "100002-chapter-001";
    const SECOND_CHAPTER_ID: &str = "100002-chapter-002";

    fn service(temp: &TempDir) -> DownloadService<MockReaderTransport> {
        service_with_transport(temp, MockReaderTransport::default())
    }

    fn service_with_transport(
        temp: &TempDir,
        transport: MockReaderTransport,
    ) -> DownloadService<MockReaderTransport> {
        DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            transport,
        )
    }

    fn page_path(temp: &TempDir, page: u32, part: bool) -> PathBuf {
        let path = temp
            .path()
            .join("downloads/100002")
            .join(CHAPTER_ID)
            .join(format!("{page:04}.svg"));
        if part {
            path.with_extension("svg.part")
        } else {
            path
        }
    }

    struct RealImageTransport;

    impl ReaderTransport for RealImageTransport {
        async fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
            Ok(ReaderChapter {
                id: id.to_owned(),
                catalog_id: "100002".into(),
                catalog_title: "Real image catalog".into(),
                author: "Fixture author".into(),
                title: "Real image chapter".into(),
                pages: vec![ReaderPage {
                    id: format!("{id}-page-001"),
                    image_id: format!("jm-{id}-220980-00001.png"),
                }],
                previous_chapter: None,
                next_chapter: None,
            })
        }

        async fn image(&self, _id: &str) -> Result<ImagePayload, CoreError> {
            Ok(ImagePayload {
                bytes: vec![1, 2, 3],
                content_type: "image/png".into(),
            })
        }
    }

    #[tokio::test]
    async fn real_png_download_is_available_offline_with_content_type() {
        let temp = TempDir::new().unwrap();
        let service = DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            RealImageTransport,
        );
        let (_, should_start) = service
            .create_or_retry_with_catalog("220980", Some("100002"))
            .await
            .unwrap();
        assert!(should_start);
        service.download("220980", || false, |_| {}).await.unwrap();

        let final_path = temp.path().join("downloads/100002/220980/0001.png");
        assert!(final_path.exists());
        assert!(
            !temp
                .path()
                .join("downloads/100002/220980/0001.svg")
                .exists()
        );

        let offline = OfflineService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
        );
        assert_eq!(offline.search("").unwrap().total, 1);
        let chapter = offline.chapter("220980").unwrap();
        let image = offline.image(&chapter.pages[0].image_id).unwrap();
        assert_eq!(image.content_type, "image/png");
        assert_eq!(image.bytes, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn download_completes_atomically_and_is_idempotent() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        let (_, should_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(should_start);
        let (_, duplicate_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(!duplicate_start);

        let task = service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();

        assert_eq!(task.status, DownloadStatus::Completed);
        assert_eq!(task.completed_pages, 3);
        for page in 1..=3 {
            assert!(page_path(&temp, page, false).exists());
            assert!(!page_path(&temp, page, true).exists());
        }
        let (_, completed_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(!completed_start);
        assert_eq!(service.snapshot().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn cancellation_preserves_part_file_and_retry_resumes_completed_pages() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        let checks = AtomicUsize::new(0);

        let error = service
            .download(
                CHAPTER_ID,
                || checks.fetch_add(1, Ordering::SeqCst) + 1 >= 6,
                |_| {},
            )
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::Cancelled));
        let task = service.snapshot().unwrap().remove(0);
        assert_eq!(task.status, DownloadStatus::Cancelled);
        assert_eq!(task.completed_pages, 1);
        assert!(page_path(&temp, 1, false).exists());
        assert!(!page_path(&temp, 2, false).exists());
        assert!(page_path(&temp, 2, true).exists());

        let (_, should_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(should_start);
        let task = service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
        assert_eq!(task.completed_pages, 3);
        assert!(!page_path(&temp, 2, true).exists());
    }

    #[tokio::test]
    async fn injected_failure_is_persistent_and_retryable_after_reopen() {
        let temp = TempDir::new().unwrap();
        let failing = service_with_transport(&temp, MockReaderTransport::with_image_failure());
        failing.create_or_retry(CHAPTER_ID).await.unwrap();

        let error = failing
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::Transport(_)));
        assert_eq!(
            failing.snapshot().unwrap()[0].status,
            DownloadStatus::Failed
        );

        let reopened = service(&temp);
        let (_, should_start) = reopened.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(should_start);
        let task = reopened
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
    }

    #[tokio::test]
    async fn restart_marks_interrupted_work_failed_and_preserves_complete_pages() {
        let temp = TempDir::new().unwrap();
        let initial = service(&temp);
        initial.create_or_retry(CHAPTER_ID).await.unwrap();
        let checks = AtomicUsize::new(0);
        initial
            .download(
                CHAPTER_ID,
                || checks.fetch_add(1, Ordering::SeqCst) + 1 >= 4,
                |_| {},
            )
            .await
            .unwrap_err();
        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute_batch(
                "UPDATE chapter_download_task SET status = 'running';
                 UPDATE chapter_download_page SET status = 'running'
                 WHERE page_index = 2;",
            )
            .unwrap();
        drop(connection);

        let reopened = service(&temp);
        reopened.recover_interrupted().unwrap();
        let task = reopened.snapshot().unwrap().remove(0);
        assert_eq!(task.status, DownloadStatus::Failed);
        assert_eq!(task.completed_pages, 1);

        let (_, should_start) = reopened.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(should_start);
        let task = reopened
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
    }

    #[tokio::test]
    async fn retry_adopts_final_file_from_crash_before_database_commit() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        let checks = AtomicUsize::new(0);
        service
            .download(
                CHAPTER_ID,
                || checks.fetch_add(1, Ordering::SeqCst) + 1 >= 6,
                |_| {},
            )
            .await
            .unwrap_err();
        std::fs::rename(page_path(&temp, 2, true), page_path(&temp, 2, false)).unwrap();

        let (task, should_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();

        assert!(should_start);
        assert_eq!(task.completed_pages, 2);
        let task = service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
        assert_eq!(task.completed_pages, 3);
    }

    #[tokio::test]
    async fn completed_task_with_missing_file_is_repaired() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        std::fs::remove_file(page_path(&temp, 2, false)).unwrap();

        let (task, should_start) = service.create_or_retry(CHAPTER_ID).await.unwrap();

        assert!(should_start);
        assert_eq!(task.status, DownloadStatus::Queued);
        assert_eq!(task.completed_pages, 2);
        let task = service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
        assert!(page_path(&temp, 2, false).exists());
    }

    #[tokio::test]
    async fn queued_tasks_run_in_fifo_order_and_retry_moves_to_back() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service.create_or_retry(SECOND_CHAPTER_ID).await.unwrap();
        let (_, duplicate_start) = service.create_or_retry(SECOND_CHAPTER_ID).await.unwrap();
        assert!(!duplicate_start);

        let queued = service.snapshot().unwrap();
        assert_eq!(queued[0].chapter_id, CHAPTER_ID);
        assert_eq!(queued[1].chapter_id, SECOND_CHAPTER_ID);
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            CHAPTER_ID
        );

        let cancelled = service.cancel_queued(CHAPTER_ID).unwrap().unwrap();
        assert_eq!(cancelled.status, DownloadStatus::Cancelled);
        assert!(service.cancel_queued(CHAPTER_ID).unwrap().is_none());
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );

        let (_, retry) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(retry);
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );
        service
            .download(SECOND_CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            CHAPTER_ID
        );
        service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert!(service.next_queued().unwrap().is_none());
    }

    #[tokio::test]
    async fn restart_preserves_pending_queue_and_only_fails_running_task() {
        let temp = TempDir::new().unwrap();
        let initial = service(&temp);
        initial.create_or_retry(CHAPTER_ID).await.unwrap();
        initial.create_or_retry(SECOND_CHAPTER_ID).await.unwrap();
        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute_batch(
                "UPDATE chapter_download_task SET status = 'running' WHERE task_id = '100002-chapter-001';
                 UPDATE chapter_download_page SET status = 'running'
                 WHERE task_id = '100002-chapter-001' AND page_index = 1;",
            )
            .unwrap();
        drop(connection);

        let reopened = service(&temp);
        reopened.recover_interrupted().unwrap();
        let tasks = reopened.snapshot().unwrap();
        assert_eq!(tasks[0].status, DownloadStatus::Failed);
        assert_eq!(tasks[1].status, DownloadStatus::Queued);
        assert_eq!(
            reopened.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );

        reopened.create_or_retry(CHAPTER_ID).await.unwrap();
        assert_eq!(
            reopened.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );
    }

    #[tokio::test]
    async fn delete_completed_removes_files_and_invalidates_only_offline_availability() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        let database_path = temp.path().join("poc.sqlite");
        let download_dir = temp.path().join("downloads");
        let favorites = FavoriteService::new(database_path.clone(), download_dir.clone());
        favorites
            .add(FavoriteInput {
                catalog_id: "100002".into(),
                catalog_title: "Tauri Field Guide".into(),
                author: "WebView Team".into(),
                cover_id: "mock-cover".into(),
            })
            .unwrap();
        let reading = ReadingService::new(database_path, download_dir);
        reading
            .save(ReadingProgressInput {
                chapter_id: CHAPTER_ID.into(),
                catalog_id: "100002".into(),
                catalog_title: "Tauri Field Guide".into(),
                author: "WebView Team".into(),
                title: "Typed commands".into(),
                page_index: 1,
                page_count: 3,
            })
            .unwrap();
        assert_eq!(
            favorites.get("100002").unwrap().unwrap().offline_chapter_id,
            Some(CHAPTER_ID.into())
        );
        assert!(reading.get(CHAPTER_ID).unwrap().unwrap().offline_available);

        let deleted = service.delete(CHAPTER_ID).await.unwrap().unwrap();

        assert_eq!(deleted.status, DownloadStatus::Completed);
        assert!(service.snapshot().unwrap().is_empty());
        assert!(service.delete(CHAPTER_ID).await.unwrap().is_none());
        assert!(!page_path(&temp, 1, false).exists());
        assert_eq!(
            favorites.get("100002").unwrap().unwrap().offline_chapter_id,
            None
        );
        let progress = reading.get(CHAPTER_ID).unwrap().unwrap();
        assert!(!progress.offline_available);
        assert_eq!(progress.page_index, 1);
    }

    #[tokio::test]
    async fn delete_cancelled_removes_part_files_and_missing_files_do_not_block_cleanup() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        let checks = AtomicUsize::new(0);
        service
            .download(
                CHAPTER_ID,
                || checks.fetch_add(1, Ordering::SeqCst) + 1 >= 6,
                |_| {},
            )
            .await
            .unwrap_err();
        assert!(page_path(&temp, 2, true).exists());

        service.delete(CHAPTER_ID).await.unwrap().unwrap();
        assert!(!page_path(&temp, 2, true).exists());
        assert!(service.snapshot().unwrap().is_empty());

        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        std::fs::remove_dir_all(page_path(&temp, 1, false).parent().unwrap()).unwrap();
        service.delete(CHAPTER_ID).await.unwrap().unwrap();
        assert!(service.snapshot().unwrap().is_empty());
    }

    #[tokio::test]
    async fn active_tasks_and_unsafe_paths_cannot_be_deleted() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();

        let queued = service.delete(CHAPTER_ID).await.unwrap_err();
        assert!(matches!(queued, CoreError::InvalidInput(_)));
        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute(
                "UPDATE chapter_download_task SET status = 'running' WHERE task_id = ?1",
                [CHAPTER_ID],
            )
            .unwrap();
        drop(connection);
        let running = service.delete(CHAPTER_ID).await.unwrap_err();
        assert!(matches!(running, CoreError::InvalidInput(_)));

        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute(
                "UPDATE chapter_download_task SET status = 'completed', catalog_id = '../escape'
                 WHERE task_id = ?1",
                [CHAPTER_ID],
            )
            .unwrap();
        drop(connection);
        let unsafe_path = service.delete(CHAPTER_ID).await.unwrap_err();
        assert!(matches!(unsafe_path, CoreError::InvalidId(_)));
        assert_eq!(service.snapshot().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn queued_pause_is_idempotent_and_resume_moves_to_back() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service.create_or_retry(SECOND_CHAPTER_ID).await.unwrap();

        let paused = service.pause_queued(CHAPTER_ID).unwrap().unwrap();
        assert_eq!(paused.status, DownloadStatus::Paused);
        assert_eq!(
            service.pause_queued(CHAPTER_ID).unwrap().unwrap().status,
            DownloadStatus::Paused
        );
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );

        let (_, resume) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(resume);
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            SECOND_CHAPTER_ID
        );
        service
            .download(SECOND_CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(
            service.next_queued().unwrap().unwrap().chapter_id,
            CHAPTER_ID
        );
    }

    #[tokio::test]
    async fn running_pause_preserves_part_and_restart_keeps_paused_until_resume() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        let checks = AtomicUsize::new(0);

        let error = service
            .download_with_pause(
                CHAPTER_ID,
                || false,
                || checks.fetch_add(1, Ordering::SeqCst) + 1 >= 6,
                |_| {},
            )
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::Paused));
        let task = service.snapshot().unwrap().remove(0);
        assert_eq!(task.status, DownloadStatus::Paused);
        assert_eq!(task.completed_pages, 1);
        assert!(page_path(&temp, 2, true).exists());

        service.recover_interrupted().unwrap();
        assert_eq!(
            service.snapshot().unwrap()[0].status,
            DownloadStatus::Paused
        );
        assert!(service.next_queued().unwrap().is_none());

        let (_, resume) = service.create_or_retry(CHAPTER_ID).await.unwrap();
        assert!(resume);
        let task = service
            .download(CHAPTER_ID, || false, |_| {})
            .await
            .unwrap();
        assert_eq!(task.status, DownloadStatus::Completed);
        assert_eq!(task.completed_pages, 3);
    }

    #[tokio::test]
    async fn paused_task_can_be_deleted_idempotently() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.create_or_retry(CHAPTER_ID).await.unwrap();
        service.pause_queued(CHAPTER_ID).unwrap();

        let deleted = service.delete(CHAPTER_ID).await.unwrap();
        assert_eq!(deleted.unwrap().status, DownloadStatus::Paused);
        assert!(service.delete(CHAPTER_ID).await.unwrap().is_none());
        assert!(service.snapshot().unwrap().is_empty());
    }

    #[tokio::test]
    async fn blank_ids_and_empty_chapters_are_rejected() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);

        let blank = service.create_or_retry(" ").await.unwrap_err();
        let empty = service
            .create_or_retry("100001-chapter-003")
            .await
            .unwrap_err();

        assert!(matches!(blank, CoreError::InvalidInput(_)));
        assert!(matches!(empty, CoreError::InvalidInput(_)));
        assert!(service.snapshot().unwrap().is_empty());
    }
}
