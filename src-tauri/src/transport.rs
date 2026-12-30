use std::{env, sync::Arc, time::Duration};

use jmcomic_core::{
    CoreError, ImagePayload,
    reader::{
        HttpReaderTransport, JmReaderTransport, MockReaderTransport, ReaderChapter, ReaderTransport,
    },
};

use crate::session::PlatformSecureStore;

pub const READER_MODE_ENV: &str = "JMCOMIC_READER_MODE";
pub const READER_BASE_URL_ENV: &str = "JMCOMIC_READER_BASE_URL";
const READER_TIMEOUT: Duration = Duration::from_secs(10);

pub enum PlatformReaderTransport {
    Mock(MockReaderTransport),
    Http(HttpReaderTransport),
    Jm(Box<JmReaderTransport>),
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
            Self::Jm(transport) => transport.chapter(id).await,
        }
    }

    async fn chapter_with_catalog(
        &self,
        id: &str,
        catalog_id: Option<&str>,
    ) -> Result<ReaderChapter, CoreError> {
        match self {
            Self::Mock(transport) => transport.chapter_with_catalog(id, catalog_id).await,
            Self::Http(transport) => transport.chapter_with_catalog(id, catalog_id).await,
            Self::Jm(transport) => transport.chapter_with_catalog(id, catalog_id).await,
        }
    }

    async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        match self {
            Self::Mock(transport) => transport.image(id).await,
            Self::Http(transport) => transport.image(id).await,
            Self::Jm(transport) => transport.image(id).await,
        }
    }
}

fn optional_env(name: &str) -> Result<Option<String>, CoreError> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(CoreError::InvalidInput(format!(
            "{name} 必须是有效的 UTF-8 配置"
        ))),
    }
}

fn reader_transport_from(
    mode: Option<String>,
    base_url: Option<String>,
    mock_delay: Duration,
) -> Result<PlatformReaderTransport, CoreError> {
    match (mode.as_deref(), base_url) {
        (Some("mock"), None) => Ok(PlatformReaderTransport::Mock(
            MockReaderTransport::with_delay(mock_delay),
        )),
        (Some("mock"), Some(_)) => Err(CoreError::InvalidInput(format!(
            "{READER_MODE_ENV}=mock 时不能配置 {READER_BASE_URL_ENV}"
        ))),
        (Some("http"), Some(base_url)) | (None, Some(base_url)) => Ok(
            PlatformReaderTransport::Http(HttpReaderTransport::new(&base_url, READER_TIMEOUT)?),
        ),
        (Some("http"), None) => Err(CoreError::InvalidInput(format!(
            "{READER_MODE_ENV}=http 时必须配置 {READER_BASE_URL_ENV}"
        ))),
        (None, None) | (Some("jm"), None) => Ok(PlatformReaderTransport::Jm(Box::new(
            JmReaderTransport::production(Arc::new(PlatformSecureStore))?,
        ))),
        (Some("jm"), Some(_)) => Err(CoreError::InvalidInput(format!(
            "{READER_BASE_URL_ENV} 仅用于本地 HTTP fixture，真实 JM 阅读请使用默认或 jm 模式"
        ))),
        (Some(mode), _) => Err(CoreError::InvalidInput(format!(
            "{READER_MODE_ENV} 仅支持 jm、http 或 mock，当前为 {mode}"
        ))),
    }
}

pub fn reader_transport(mock_delay: Duration) -> Result<PlatformReaderTransport, CoreError> {
    reader_transport_from(
        optional_env(READER_MODE_ENV)?,
        optional_env(READER_BASE_URL_ENV)?,
        mock_delay,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_defaults_to_real_jm() {
        let transport = reader_transport_from(None, None, Duration::ZERO).unwrap();
        assert!(matches!(transport, PlatformReaderTransport::Jm(_)));
    }

    #[test]
    fn mock_mode_is_explicit_and_rejects_conflicting_url() {
        let transport = reader_transport_from(Some("mock".into()), None, Duration::ZERO).unwrap();
        assert!(matches!(transport, PlatformReaderTransport::Mock(_)));
        assert!(
            reader_transport_from(
                Some("mock".into()),
                Some("http://127.0.0.1:1".into()),
                Duration::ZERO,
            )
            .is_err()
        );
    }

    #[test]
    fn fixture_http_mode_preserves_existing_contract() {
        for mode in [None, Some("http".into())] {
            let transport = reader_transport_from(
                mode,
                Some("http://127.0.0.1:18080/api".into()),
                Duration::ZERO,
            )
            .unwrap();
            assert!(matches!(transport, PlatformReaderTransport::Http(_)));
        }
        assert!(reader_transport_from(Some("http".into()), None, Duration::ZERO).is_err());
        assert!(
            reader_transport_from(
                Some("jm".into()),
                Some("http://127.0.0.1:1".into()),
                Duration::ZERO,
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_mode_is_rejected() {
        assert!(reader_transport_from(Some("unknown".into()), None, Duration::ZERO).is_err());
    }
}
