mod http;
mod model;
mod service;
mod transport;

pub use http::HttpCatalogTransport;
pub use model::{CatalogPage, CatalogSummary};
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
}
