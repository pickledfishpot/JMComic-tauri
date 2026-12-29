mod model;
mod service;
mod transport;

pub use model::{ReaderChapter, ReaderPage};
pub use service::ReaderService;
pub(crate) use transport::mock_reader_image;
pub use transport::{MockReaderTransport, ReaderTransport};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;

    #[tokio::test]
    async fn chapter_returns_ordered_pages_and_next_chapter() {
        let service = ReaderService::new(MockReaderTransport::default());

        let chapter = service.chapter(" 100002-chapter-001 ").await.unwrap();

        assert_eq!(chapter.pages.len(), 3);
        assert_eq!(chapter.pages[0].id, "100002-chapter-001-page-001");
        assert_eq!(
            chapter.pages[2].image_id,
            "reader-100002-chapter-001-page-003"
        );
        assert_eq!(
            chapter.next_chapter.unwrap().title,
            "Async transports".to_owned()
        );
        assert!(chapter.previous_chapter.is_none());
    }

    #[tokio::test]
    async fn last_chapter_only_has_previous_chapter() {
        let service = ReaderService::new(MockReaderTransport::default());

        let chapter = service.chapter("100002-chapter-002").await.unwrap();

        assert_eq!(chapter.previous_chapter.unwrap().id, "100002-chapter-001");
        assert!(chapter.next_chapter.is_none());
    }

    #[tokio::test]
    async fn chapter_can_have_no_pages() {
        let service = ReaderService::new(MockReaderTransport::default());

        let chapter = service.chapter("100001-chapter-003").await.unwrap();

        assert!(chapter.pages.is_empty());
        assert_eq!(chapter.previous_chapter.unwrap().id, "100001-chapter-002");
    }

    #[tokio::test]
    async fn chapter_rejects_blank_and_unknown_ids() {
        let service = ReaderService::new(MockReaderTransport::default());

        let blank = service.chapter(" ").await.unwrap_err();
        let unknown = service.chapter("missing").await.unwrap_err();

        assert!(matches!(blank, CoreError::InvalidInput(_)));
        assert!(matches!(unknown, CoreError::UnknownResource(_)));
    }
}
