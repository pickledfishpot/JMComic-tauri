use std::future::Future;

use crate::CoreError;

use super::{CatalogPage, CatalogSummary};

pub trait CatalogTransport: Send + Sync {
    fn search(&self, query: &str) -> impl Future<Output = Result<CatalogPage, CoreError>> + Send;
}

#[derive(Debug, Default)]
pub struct MockCatalogTransport;

impl CatalogTransport for MockCatalogTransport {
    async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        let query = query.to_lowercase();
        let items = fixtures()
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item.author.to_lowercase().contains(&query)
                    || item
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();

        Ok(CatalogPage {
            total: u32::try_from(items.len())
                .map_err(|_| CoreError::InvalidData("catalog is too large".into()))?,
            query,
            items,
        })
    }
}

fn fixtures() -> Vec<CatalogSummary> {
    vec![
        CatalogSummary {
            id: "100001".to_owned(),
            title: "Rust Core Handbook".to_owned(),
            author: "Ferris".to_owned(),
            cover_id: "mock-cover".to_owned(),
            tags: vec!["rust".to_owned(), "desktop".to_owned()],
        },
        CatalogSummary {
            id: "100002".to_owned(),
            title: "Tauri Field Guide".to_owned(),
            author: "WebView Team".to_owned(),
            cover_id: "mock-cover".to_owned(),
            tags: vec!["tauri".to_owned(), "desktop".to_owned()],
        },
        CatalogSummary {
            id: "100003".to_owned(),
            title: "Offline Reader".to_owned(),
            author: "Library Team".to_owned(),
            cover_id: "mock-cover".to_owned(),
            tags: vec!["reader".to_owned(), "offline".to_owned()],
        },
    ]
}
