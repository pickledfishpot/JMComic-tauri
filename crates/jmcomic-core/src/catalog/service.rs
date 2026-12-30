use crate::{CoreError, ImagePayload};

use super::{CatalogDetail, CatalogPage, CatalogSort, CatalogTransport};

pub struct CatalogService<T: CatalogTransport> {
    transport: T,
}

impl<T: CatalogTransport> CatalogService<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    pub async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        let query = query.trim();
        if query.chars().count() > 50 {
            return Err(CoreError::InvalidInput(
                "搜索关键词不能超过 50 个字符".into(),
            ));
        }
        self.transport.search(query).await
    }

    pub async fn search_page(
        &self,
        query: &str,
        page: u32,
        sort: CatalogSort,
    ) -> Result<CatalogPage, CoreError> {
        let query = query.trim();
        if query.chars().count() > 50 {
            return Err(CoreError::InvalidInput(
                "搜索关键词不能超过 50 个字符".into(),
            ));
        }
        if page == 0 {
            return Err(CoreError::InvalidInput("页码必须从 1 开始".into()));
        }
        self.transport.search_page(query, page, sort).await
    }

    pub async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("漫画 ID 不能为空".into()));
        }
        self.transport.detail(id).await
    }

    pub async fn cover(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("封面 ID 不能为空".into()));
        }
        self.transport.cover(id).await
    }
}
