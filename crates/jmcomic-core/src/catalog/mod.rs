mod http;
mod jm;
mod model;
mod service;
mod transport;

pub use http::HttpCatalogTransport;
pub use jm::JmCatalogTransport;
pub use model::{CatalogDetail, CatalogPage, CatalogSort, CatalogSummary, ChapterSummary};
pub use service::CatalogService;
pub use transport::{CatalogTransport, MockCatalogTransport};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;

    #[tokio::test]
    async fn empty_query_returns_all_fixtures() {
        let service = CatalogService::new(MockCatalogTransport);

        let page = service.search("").await.unwrap();

        assert_eq!(page.total, 3);
        assert_eq!(page.items[0].id, "100001");
    }

    #[tokio::test]
    async fn search_matches_title_author_and_tags() {
        let service = CatalogService::new(MockCatalogTransport);

        assert_eq!(service.search("tauri").await.unwrap().total, 1);
        assert_eq!(service.search("Ferris").await.unwrap().total, 1);
        assert_eq!(service.search("offline").await.unwrap().total, 1);
        assert_eq!(service.search("missing").await.unwrap().total, 0);
    }

    #[tokio::test]
    async fn query_length_is_validated() {
        let service = CatalogService::new(MockCatalogTransport);

        let error = service.search(&"x".repeat(51)).await.unwrap_err();

        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn page_zero_is_rejected() {
        let service = CatalogService::new(MockCatalogTransport);

        let error = service
            .search_page("tauri", 0, CatalogSort::Latest)
            .await
            .unwrap_err();

        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn detail_contains_ordered_chapters_with_string_ids() {
        let service = CatalogService::new(MockCatalogTransport);

        let detail = service.detail(" 100002 ").await.unwrap();

        assert_eq!(detail.title, "Tauri Field Guide");
        assert_eq!(detail.chapters.len(), 2);
        assert_eq!(detail.chapters[0].id, "100002-chapter-001");
        assert_eq!(detail.chapters[1].title, "Async transports");
    }

    #[tokio::test]
    async fn detail_can_have_no_chapters() {
        let service = CatalogService::new(MockCatalogTransport);

        let detail = service.detail("100003").await.unwrap();

        assert!(detail.chapters.is_empty());
    }

    #[tokio::test]
    async fn detail_rejects_blank_and_unknown_ids() {
        let service = CatalogService::new(MockCatalogTransport);

        let blank = service.detail("  ").await.unwrap_err();
        let unknown = service.detail("missing").await.unwrap_err();

        assert!(matches!(blank, CoreError::InvalidInput(_)));
        assert!(matches!(unknown, CoreError::UnknownResource(_)));
    }
}
