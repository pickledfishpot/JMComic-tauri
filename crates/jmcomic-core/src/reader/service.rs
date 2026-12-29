use crate::CoreError;

use super::{ReaderChapter, ReaderTransport};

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
}
