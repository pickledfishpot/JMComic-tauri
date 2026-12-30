mod cache;
mod deslice;
mod disk_cache;
mod http;
mod jm;
mod model;
mod service;
mod transport;

pub use cache::ReaderImageCache;
pub(crate) use deslice::normalize_image_payload;
pub use disk_cache::ReaderDiskCache;
pub use http::HttpReaderTransport;
pub use jm::JmReaderTransport;
pub use model::{ReaderCacheUsage, ReaderChapter, ReaderPage, ReaderPrefetchPlan};
pub use service::ReaderService;
pub use transport::mock_reader_image;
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

    #[test]
    fn prefetch_plan_prioritizes_current_forward_and_backward_pages() {
        let chapter = ReaderChapter {
            id: "chapter".into(),
            catalog_id: "catalog".into(),
            catalog_title: "Catalog".into(),
            author: "Author".into(),
            title: "Chapter".into(),
            pages: (1..=15)
                .map(|page| ReaderPage {
                    id: format!("page-{page}"),
                    image_id: format!("image-{page}"),
                })
                .collect(),
            previous_chapter: None,
            next_chapter: None,
        };

        let image_ids = super::service::image_ids_for_prefetch(&chapter, 5).unwrap();

        let expected: Vec<String> = [5, 6, 7, 8, 9, 10, 11, 12, 13, 4, 3]
            .map(|page| format!("image-{page}"))
            .into_iter()
            .collect();
        assert_eq!(image_ids, expected);
        assert_eq!(
            super::service::image_ids_for_prefetch(&chapter, 15).unwrap(),
            vec!["image-15", "image-14", "image-13"]
        );
    }

    #[tokio::test]
    async fn prefetch_plan_validates_page_bounds_and_preserves_generation() {
        let service = ReaderService::new(MockReaderTransport::default());

        let plan = service
            .prefetch_plan("100002-chapter-001", 1, 42)
            .await
            .unwrap();
        assert_eq!(plan.generation, 42);
        assert_eq!(plan.image_ids.len(), 3);
        assert_eq!(plan.image_ids[0], "reader-100002-chapter-001-page-001");

        for page in [0, 4] {
            let error = service
                .prefetch_plan("100002-chapter-001", page, 43)
                .await
                .unwrap_err();
            assert!(matches!(error, CoreError::InvalidInput(_)));
        }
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
