use std::future::Future;

use crate::{CoreError, catalog::ChapterSummary};

use super::{ReaderChapter, ReaderPage};

pub trait ReaderTransport: Send + Sync {
    fn chapter(&self, id: &str) -> impl Future<Output = Result<ReaderChapter, CoreError>> + Send;
}

#[derive(Debug, Default)]
pub struct MockReaderTransport;

impl ReaderTransport for MockReaderTransport {
    async fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
        let (index, fixture) = CHAPTERS
            .iter()
            .enumerate()
            .find(|(_, chapter)| chapter.id == id)
            .ok_or_else(|| CoreError::UnknownResource(format!("reader chapter {id}")))?;
        let pages = (1..=fixture.page_count)
            .map(|page| ReaderPage {
                id: format!("{}-page-{page:03}", fixture.id),
                image_id: format!("reader-{}-page-{page:03}", fixture.id),
            })
            .collect();

        Ok(ReaderChapter {
            id: fixture.id.to_owned(),
            catalog_id: fixture.catalog_id.to_owned(),
            title: fixture.title.to_owned(),
            pages,
            previous_chapter: fixture.previous.map(|previous| {
                debug_assert_eq!(previous.checked_add(1), Some(index));
                chapter_summary(previous)
            }),
            next_chapter: fixture.next.map(|next| {
                debug_assert_eq!(next, index + 1);
                chapter_summary(next)
            }),
        })
    }
}

fn chapter_summary(index: usize) -> ChapterSummary {
    let chapter = &CHAPTERS[index];
    ChapterSummary {
        id: chapter.id.to_owned(),
        title: chapter.title.to_owned(),
    }
}

struct MockChapter {
    id: &'static str,
    catalog_id: &'static str,
    title: &'static str,
    page_count: u32,
    previous: Option<usize>,
    next: Option<usize>,
}

const CHAPTERS: &[MockChapter] = &[
    MockChapter {
        id: "100001-chapter-001",
        catalog_id: "100001",
        title: "Core boundaries",
        page_count: 2,
        previous: None,
        next: Some(1),
    },
    MockChapter {
        id: "100001-chapter-002",
        catalog_id: "100001",
        title: "Session restore",
        page_count: 2,
        previous: Some(0),
        next: Some(2),
    },
    MockChapter {
        id: "100001-chapter-003",
        catalog_id: "100001",
        title: "Atomic downloads",
        page_count: 0,
        previous: Some(1),
        next: None,
    },
    MockChapter {
        id: "100002-chapter-001",
        catalog_id: "100002",
        title: "Typed commands",
        page_count: 3,
        previous: None,
        next: Some(4),
    },
    MockChapter {
        id: "100002-chapter-002",
        catalog_id: "100002",
        title: "Async transports",
        page_count: 2,
        previous: Some(3),
        next: None,
    },
];
