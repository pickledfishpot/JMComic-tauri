use crate::{CoreError, ImagePayload};

use super::{ReaderChapter, ReaderPrefetchPlan, ReaderTransport};

const FORWARD_PAGES: usize = 8;
const BACKWARD_PAGES: usize = 2;

pub struct ReaderService<T: ReaderTransport> {
    transport: T,
}

impl<T: ReaderTransport> ReaderService<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    pub async fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("章节 ID 不能为空".into()));
        }
        self.transport.chapter(id).await
    }

    pub async fn chapter_with_catalog(
        &self,
        id: &str,
        catalog_id: Option<&str>,
    ) -> Result<ReaderChapter, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("章节 ID 不能为空".into()));
        }
        self.transport.chapter_with_catalog(id, catalog_id).await
    }

    pub async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("图片 ID 不能为空".into()));
        }
        self.transport.image(id).await
    }

    pub async fn prefetch_plan(
        &self,
        id: &str,
        current_page: u32,
        generation: u64,
    ) -> Result<ReaderPrefetchPlan, CoreError> {
        self.prefetch_plan_with_catalog(id, None, current_page, generation)
            .await
    }

    pub async fn prefetch_plan_with_catalog(
        &self,
        id: &str,
        catalog_id: Option<&str>,
        current_page: u32,
        generation: u64,
    ) -> Result<ReaderPrefetchPlan, CoreError> {
        let chapter = self.chapter_with_catalog(id, catalog_id).await?;
        let image_ids = image_ids_for_prefetch(&chapter, current_page)?;
        Ok(ReaderPrefetchPlan {
            chapter_id: chapter.id,
            generation,
            image_ids,
        })
    }
}

pub(crate) fn image_ids_for_prefetch(
    chapter: &ReaderChapter,
    current_page: u32,
) -> Result<Vec<String>, CoreError> {
    let current_index = usize::try_from(current_page)
        .ok()
        .and_then(|page| page.checked_sub(1))
        .filter(|index| *index < chapter.pages.len())
        .ok_or_else(|| CoreError::InvalidInput("预取当前页超出章节范围".into()))?;
    let mut image_ids = vec![chapter.pages[current_index].image_id.clone()];
    for offset in 1..=FORWARD_PAGES {
        if let Some(page) = chapter.pages.get(current_index + offset) {
            image_ids.push(page.image_id.clone());
        }
    }
    for offset in 1..=BACKWARD_PAGES {
        if let Some(index) = current_index.checked_sub(offset)
            && let Some(page) = chapter.pages.get(index)
        {
            image_ids.push(page.image_id.clone());
        }
    }
    Ok(image_ids)
}
