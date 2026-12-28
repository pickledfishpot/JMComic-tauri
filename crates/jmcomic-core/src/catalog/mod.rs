mod model;
mod service;
mod transport;

pub use model::{CatalogPage, CatalogSummary};
pub use service::CatalogService;
pub use transport::{CatalogTransport, MockCatalogTransport};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;

    #[test]
    fn empty_query_returns_all_fixtures() {
        let service = CatalogService::new(MockCatalogTransport);

        let page = service.search("").unwrap();

        assert_eq!(page.total, 3);
        assert_eq!(page.items[0].id, "100001");
    }

    #[test]
    fn search_matches_title_author_and_tags() {
        let service = CatalogService::new(MockCatalogTransport);

        assert_eq!(service.search("tauri").unwrap().total, 1);
        assert_eq!(service.search("Ferris").unwrap().total, 1);
        assert_eq!(service.search("offline").unwrap().total, 1);
        assert_eq!(service.search("missing").unwrap().total, 0);
    }

    #[test]
    fn query_length_is_validated() {
        let service = CatalogService::new(MockCatalogTransport);

        let error = service.search(&"x".repeat(51)).unwrap_err();

        assert!(matches!(error, CoreError::InvalidInput(_)));
    }
}
