use crate::CoreError;

use super::{CatalogPage, CatalogTransport};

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
}
