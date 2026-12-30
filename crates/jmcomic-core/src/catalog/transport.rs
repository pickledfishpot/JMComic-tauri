use std::future::Future;

use crate::{CoreError, ImagePayload};

use super::{CatalogDetail, CatalogPage, CatalogSort, CatalogSummary, ChapterSummary};

pub trait CatalogTransport: Send + Sync {
    fn search(&self, query: &str) -> impl Future<Output = Result<CatalogPage, CoreError>> + Send;

    fn search_page(
        &self,
        query: &str,
        _page: u32,
        _sort: CatalogSort,
    ) -> impl Future<Output = Result<CatalogPage, CoreError>> + Send {
        self.search(query)
    }

    fn detail(&self, id: &str) -> impl Future<Output = Result<CatalogDetail, CoreError>> + Send;

    fn cover(&self, id: &str) -> impl Future<Output = Result<ImagePayload, CoreError>> + Send {
        async move { Err(CoreError::UnknownResource(format!("catalog cover {id}"))) }
    }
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

    async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        let summary = fixtures()
            .into_iter()
            .find(|item| item.id == id)
            .ok_or_else(|| CoreError::UnknownResource(format!("catalog item {id}")))?;
        Ok(detail_from_summary(summary))
    }
}

fn detail_from_summary(summary: CatalogSummary) -> CatalogDetail {
    let (description, chapter_titles): (&str, &[&str]) = match summary.id.as_str() {
        "100001" => (
            "用于验证 Rust core、会话和持久化边界的 mock 漫画。",
            &["Core boundaries", "Session restore", "Atomic downloads"],
        ),
        "100002" => (
            "用于验证 Tauri IPC、WebView 与跨端 Transport 的 mock 漫画。",
            &["Typed commands", "Async transports"],
        ),
        _ => ("用于验证空章节状态的 mock 漫画。", &[]),
    };
    let chapters = chapter_titles
        .iter()
        .enumerate()
        .map(|(index, title)| ChapterSummary {
            id: format!("{}-chapter-{:03}", summary.id, index + 1),
            title: (*title).to_owned(),
        })
        .collect();

    CatalogDetail {
        id: summary.id,
        title: summary.title,
        author: summary.author,
        cover_id: summary.cover_id,
        tags: summary.tags,
        description: description.to_owned(),
        chapters,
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
