use std::{env, time::Duration};

use jmcomic_core::{
    CoreError, ImagePayload,
    reader::{HttpReaderTransport, MockReaderTransport, ReaderChapter, ReaderTransport},
};

pub const READER_BASE_URL_ENV: &str = "JMCOMIC_READER_BASE_URL";
const READER_TIMEOUT: Duration = Duration::from_secs(10);

pub enum PlatformReaderTransport {
    Mock(MockReaderTransport),
    Http(HttpReaderTransport),
}

impl PlatformReaderTransport {
    pub fn is_mock(&self) -> bool {
        matches!(self, Self::Mock(_))
    }
}

impl ReaderTransport for PlatformReaderTransport {
    async fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
        match self {
            Self::Mock(transport) => transport.chapter(id).await,
            Self::Http(transport) => transport.chapter(id).await,
        }
    }

    async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        match self {
            Self::Mock(transport) => transport.image(id).await,
            Self::Http(transport) => transport.image(id).await,
        }
    }
}

pub fn reader_transport(mock_delay: Duration) -> Result<PlatformReaderTransport, CoreError> {
    match env::var(READER_BASE_URL_ENV) {
        Ok(base_url) => Ok(PlatformReaderTransport::Http(HttpReaderTransport::new(
            &base_url,
            READER_TIMEOUT,
        )?)),
        Err(env::VarError::NotPresent) => Ok(PlatformReaderTransport::Mock(
            MockReaderTransport::with_delay(mock_delay),
        )),
        Err(env::VarError::NotUnicode(_)) => Err(CoreError::InvalidInput(format!(
            "{READER_BASE_URL_ENV} 必须是有效的 UTF-8 地址"
        ))),
    }
}
