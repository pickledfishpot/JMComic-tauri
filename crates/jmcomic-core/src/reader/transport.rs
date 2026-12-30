use std::{future::Future, time::Duration};

use crate::{CoreError, ImagePayload, catalog::ChapterSummary};

use super::{ReaderChapter, ReaderPage};

pub trait ReaderTransport: Send + Sync {
    fn chapter(&self, id: &str) -> impl Future<Output = Result<ReaderChapter, CoreError>> + Send;

    fn chapter_with_catalog(
        &self,
        id: &str,
        _catalog_id: Option<&str>,
    ) -> impl Future<Output = Result<ReaderChapter, CoreError>> + Send {
        self.chapter(id)
    }

    fn image(&self, id: &str) -> impl Future<Output = Result<ImagePayload, CoreError>> + Send;
}

#[derive(Debug, Default)]
pub struct MockReaderTransport {
    delay: Duration,
    fail_image: bool,
}

impl MockReaderTransport {
    pub fn with_delay(delay: Duration) -> Self {
        Self {
            delay,
            fail_image: false,
        }
    }

    pub fn with_image_failure() -> Self {
        Self {
            delay: Duration::ZERO,
            fail_image: true,
        }
    }
}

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
        let (catalog_title, author) = catalog_metadata(fixture.catalog_id);

        Ok(ReaderChapter {
            id: fixture.id.to_owned(),
            catalog_id: fixture.catalog_id.to_owned(),
            catalog_title: catalog_title.to_owned(),
            author: author.to_owned(),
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

    async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        tokio::time::sleep(self.delay).await;
        if self.fail_image {
            return Err(CoreError::Transport(
                "mock reader image failure injected".into(),
            ));
        }
        mock_reader_image(id).ok_or_else(|| CoreError::UnknownResource(format!("image {id}")))
    }
}

pub fn mock_reader_image(id: &str) -> Option<ImagePayload> {
    let image_id = id.strip_prefix("reader-")?;
    let (_, page) = image_id.rsplit_once("-page-")?;
    let page = page.parse::<u32>().ok()?;
    if page == 0 {
        return None;
    }
    let hue = page * 53 % 360;
    let body = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="720" height="960" viewBox="0 0 720 960">
  <rect width="720" height="960" rx="24" fill="hsl({hue} 35% 24%)"/>
  <circle cx="540" cy="220" r="150" fill="hsl({hue} 55% 55%)" opacity=".45"/>
  <text x="64" y="450" fill="#e8eaf0" font-family="system-ui" font-size="52" font-weight="700">JMComic Tauri</text>
  <text x="64" y="525" fill="#a6acb9" font-family="system-ui" font-size="32">Reader mock page {page}</text>
</svg>"##
    );
    Some(ImagePayload {
        bytes: body.into_bytes(),
        content_type: "image/svg+xml".into(),
    })
}

fn catalog_metadata(catalog_id: &str) -> (&'static str, &'static str) {
    match catalog_id {
        "100001" => ("Rust Core Handbook", "Ferris"),
        "100002" => ("Tauri Field Guide", "WebView Team"),
        _ => ("Offline Reader", "Library Team"),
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
