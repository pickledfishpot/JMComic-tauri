use std::{env, sync::Arc, time::Duration};

use jmcomic_core::{
    CoreError, ImagePayload,
    catalog::{
        CatalogDetail, CatalogPage, CatalogService, CatalogSort, CatalogTransport,
        HttpCatalogTransport, JmCatalogTransport, MockCatalogTransport,
    },
};
use tauri::{Manager, State};

use crate::{error::CommandError, reader::ReaderManager, session::PlatformSecureStore};

const CATALOG_MODE_ENV: &str = "JMCOMIC_CATALOG_MODE";
const CATALOG_BASE_URL_ENV: &str = "JMCOMIC_CATALOG_BASE_URL";
const CATALOG_TIMEOUT: Duration = Duration::from_secs(10);

pub enum PlatformCatalogTransport {
    Mock(MockCatalogTransport),
    Http(HttpCatalogTransport),
    Jm(JmCatalogTransport),
}

impl CatalogTransport for PlatformCatalogTransport {
    async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        match self {
            Self::Mock(transport) => transport.search(query).await,
            Self::Http(transport) => transport.search(query).await,
            Self::Jm(transport) => transport.search(query).await,
        }
    }

    async fn search_page(
        &self,
        query: &str,
        page: u32,
        sort: CatalogSort,
    ) -> Result<CatalogPage, CoreError> {
        match self {
            Self::Mock(transport) => transport.search_page(query, page, sort).await,
            Self::Http(transport) => transport.search_page(query, page, sort).await,
            Self::Jm(transport) => transport.search_page(query, page, sort).await,
        }
    }

    async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        match self {
            Self::Mock(transport) => transport.detail(id).await,
            Self::Http(transport) => transport.detail(id).await,
            Self::Jm(transport) => transport.detail(id).await,
        }
    }

    async fn cover(&self, id: &str) -> Result<ImagePayload, CoreError> {
        match self {
            Self::Mock(transport) => transport.cover(id).await,
            Self::Http(transport) => transport.cover(id).await,
            Self::Jm(transport) => transport.cover(id).await,
        }
    }
}

pub type PlatformCatalogService = CatalogService<PlatformCatalogTransport>;

fn optional_env(name: &str) -> Result<Option<String>, CoreError> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(CoreError::InvalidInput(format!(
            "{name} 必须是有效的 UTF-8 配置"
        ))),
    }
}

fn catalog_transport(
    mode: Option<String>,
    base_url: Option<String>,
) -> Result<PlatformCatalogTransport, CoreError> {
    match (mode.as_deref(), base_url) {
        (Some("mock"), None) => Ok(PlatformCatalogTransport::Mock(MockCatalogTransport)),
        (Some("mock"), Some(_)) => Err(CoreError::InvalidInput(format!(
            "{CATALOG_MODE_ENV}=mock 时不能配置 {CATALOG_BASE_URL_ENV}"
        ))),
        (Some("http"), Some(base_url)) | (None, Some(base_url)) => Ok(
            PlatformCatalogTransport::Http(HttpCatalogTransport::new(&base_url, CATALOG_TIMEOUT)?),
        ),
        (Some("http"), None) => Err(CoreError::InvalidInput(format!(
            "{CATALOG_MODE_ENV}=http 时必须配置 {CATALOG_BASE_URL_ENV}"
        ))),
        (None, None) | (Some("jm"), None) => Ok(PlatformCatalogTransport::Jm(
            JmCatalogTransport::production(CATALOG_TIMEOUT, Arc::new(PlatformSecureStore))?,
        )),
        (Some("jm"), Some(_)) => Err(CoreError::InvalidInput(format!(
            "{CATALOG_BASE_URL_ENV} 仅用于本地 HTTP fixture，真实 JM 目录请使用默认或 jm 模式"
        ))),
        (Some(mode), _) => Err(CoreError::InvalidInput(format!(
            "{CATALOG_MODE_ENV} 仅支持 jm、http 或 mock，当前为 {mode}"
        ))),
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), CoreError> {
    let transport = catalog_transport(
        optional_env(CATALOG_MODE_ENV)?,
        optional_env(CATALOG_BASE_URL_ENV)?,
    )?;
    app.manage(PlatformCatalogService::new(transport));
    Ok(())
}

#[tauri::command]
pub async fn catalog_search(
    query: String,
    page: Option<u32>,
    sort: Option<CatalogSort>,
    state: State<'_, PlatformCatalogService>,
) -> Result<CatalogPage, CommandError> {
    state
        .search_page(&query, page.unwrap_or(1), sort.unwrap_or_default())
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn catalog_detail(
    id: String,
    state: State<'_, PlatformCatalogService>,
) -> Result<CatalogDetail, CommandError> {
    state.detail(&id).await.map_err(Into::into)
}

#[tauri::command]
pub async fn load_catalog_cover(
    image_id: String,
    catalog: State<'_, PlatformCatalogService>,
    reader: State<'_, ReaderManager>,
) -> Result<bool, CommandError> {
    reader
        .load_cover(&image_id, &catalog)
        .await
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_defaults_to_real_jm() {
        let transport = catalog_transport(None, None).unwrap();
        assert!(matches!(transport, PlatformCatalogTransport::Jm(_)));
    }

    #[test]
    fn mock_mode_is_explicit_and_rejects_conflicting_url() {
        let transport = catalog_transport(Some("mock".into()), None).unwrap();
        assert!(matches!(transport, PlatformCatalogTransport::Mock(_)));
        assert!(catalog_transport(Some("mock".into()), Some("http://127.0.0.1:1".into())).is_err());
    }

    #[test]
    fn fixture_http_mode_preserves_existing_contract() {
        for mode in [None, Some("http".into())] {
            let transport =
                catalog_transport(mode, Some("http://127.0.0.1:18080/api".into())).unwrap();
            assert!(matches!(transport, PlatformCatalogTransport::Http(_)));
        }
        assert!(catalog_transport(Some("http".into()), None).is_err());
        assert!(catalog_transport(Some("jm".into()), Some("http://127.0.0.1:1".into())).is_err());
    }

    #[test]
    fn invalid_mode_is_rejected() {
        assert!(catalog_transport(Some("unknown".into()), None).is_err());
    }
}
