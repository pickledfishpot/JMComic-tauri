mod model;
mod service;

pub use model::{OfflineChapterSummary, OfflineLibraryPage};
pub use service::OfflineService;

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::{CoreError, download::DownloadService, reader::MockReaderTransport};

    const FIRST_CHAPTER: &str = "100002-chapter-001";
    const SECOND_CHAPTER: &str = "100002-chapter-002";

    fn offline(temp: &TempDir) -> OfflineService {
        OfflineService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
        )
    }

    async fn download(temp: &TempDir, chapter_id: &str) {
        let service = DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            MockReaderTransport::default(),
        );
        service.create_or_retry(chapter_id).await.unwrap();
        service
            .download(chapter_id, || false, |_| {})
            .await
            .unwrap();
    }

    fn page_path(temp: &TempDir, chapter_id: &str, page: u32) -> std::path::PathBuf {
        temp.path()
            .join("downloads/100002")
            .join(chapter_id)
            .join(format!("{page:04}.svg"))
    }

    #[tokio::test]
    async fn library_searches_catalog_author_and_chapter_metadata() {
        let temp = TempDir::new().unwrap();
        download(&temp, FIRST_CHAPTER).await;
        download(&temp, SECOND_CHAPTER).await;
        let offline = offline(&temp);

        assert_eq!(offline.search("").unwrap().total, 2);
        assert_eq!(offline.search("webview").unwrap().total, 2);
        assert_eq!(offline.search("tauri field").unwrap().total, 2);
        assert_eq!(offline.search("async").unwrap().total, 1);
        assert_eq!(offline.search("ferris").unwrap().total, 0);
        let item = &offline.search("").unwrap().items[0];
        assert_eq!(item.catalog_title, "Tauri Field Guide");
        assert_eq!(item.cover_image_id, "offline-100002-chapter-001-page-001");
    }

    #[tokio::test]
    async fn offline_chapter_has_local_images_and_chapter_navigation() {
        let temp = TempDir::new().unwrap();
        download(&temp, FIRST_CHAPTER).await;
        download(&temp, SECOND_CHAPTER).await;
        let offline = offline(&temp);

        let first = offline.chapter(FIRST_CHAPTER).unwrap();
        let second = offline.chapter(SECOND_CHAPTER).unwrap();

        assert_eq!(
            first.pages[0].image_id,
            "offline-100002-chapter-001-page-001"
        );
        assert_eq!(first.next_chapter.unwrap().id, SECOND_CHAPTER);
        assert_eq!(second.previous_chapter.unwrap().id, FIRST_CHAPTER);
        assert!(second.next_chapter.is_none());
    }

    #[tokio::test]
    async fn incomplete_or_missing_files_are_not_available_offline() {
        let temp = TempDir::new().unwrap();
        download(&temp, FIRST_CHAPTER).await;
        let service = DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            MockReaderTransport::default(),
        );
        service.create_or_retry(SECOND_CHAPTER).await.unwrap();
        std::fs::remove_file(page_path(&temp, FIRST_CHAPTER, 1)).unwrap();
        let offline = offline(&temp);

        assert_eq!(offline.search("").unwrap().total, 0);
        assert!(matches!(
            offline.chapter(FIRST_CHAPTER),
            Err(CoreError::UnknownResource(_))
        ));
        assert!(matches!(
            offline.chapter(SECOND_CHAPTER),
            Err(CoreError::UnknownResource(_))
        ));
    }

    #[tokio::test]
    async fn image_reads_managed_files_and_rejects_invalid_ids() {
        let temp = TempDir::new().unwrap();
        download(&temp, FIRST_CHAPTER).await;
        let offline = offline(&temp);

        let image = offline
            .image("offline-100002-chapter-001-page-001")
            .unwrap();
        assert!(String::from_utf8(image.bytes).unwrap().contains("<svg"));
        assert!(matches!(
            offline.image("offline-../escape-page-001"),
            Err(CoreError::InvalidId(_))
        ));
        assert!(matches!(
            offline.image("offline-100002-chapter-001-page-000"),
            Err(CoreError::InvalidId(_))
        ));
        assert!(matches!(
            offline.image("offline-100002-chapter-001-page-099"),
            Err(CoreError::UnknownResource(_))
        ));
    }
}
