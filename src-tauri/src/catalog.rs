use std::{env, time::Duration};

use jmcomic_core::{
    CoreError,
    catalog::{
        CatalogDetail, CatalogPage, CatalogService, CatalogTransport, HttpCatalogTransport,
        MockCatalogTransport,
    },
};
use tauri::{Manager, State};

use crate::error::CommandError;

const CATALOG_BASE_URL_ENV: &str = "JMCOMIC_CATALOG_BASE_URL";
const CATALOG_TIMEOUT: Duration = Duration::from_secs(10);

pub enum PlatformCatalogTransport {
    Mock(MockCatalogTransport),
    Http(HttpCatalogTransport),
}

impl CatalogTransport for PlatformCatalogTransport {
    async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        match self {
            Self::Mock(transport) => transport.search(query).await,
            Self::Http(transport) => transport.search(query).await,
        }
    }

    async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        match self {
            Self::Mock(transport) => transport.detail(id).await,
            Self::Http(transport) => transport.detail(id).await,
        }
    }
}

pub type PlatformCatalogService = CatalogService<PlatformCatalogTransport>;

pub fn setup(app: &mut tauri::App) -> Result<(), CoreError> {
    let transport = match env::var(CATALOG_BASE_URL_ENV) {
        Ok(base_url) => {
            PlatformCatalogTransport::Http(HttpCatalogTransport::new(&base_url, CATALOG_TIMEOUT)?)
        }
        Err(env::VarError::NotPresent) => PlatformCatalogTransport::Mock(MockCatalogTransport),
        Err(env::VarError::NotUnicode(_)) => {
            return Err(CoreError::InvalidInput(format!(
                "{CATALOG_BASE_URL_ENV} 必须是有效的 UTF-8 地址"
            )));
        }
    };
    app.manage(PlatformCatalogService::new(transport));
    Ok(())
}

#[tauri::command]
pub async fn catalog_search(
    query: String,
    state: State<'_, PlatformCatalogService>,
) -> Result<CatalogPage, CommandError> {
    state.search(&query).await.map_err(Into::into)
}

#[tauri::command]
pub async fn catalog_detail(
    id: String,
    state: State<'_, PlatformCatalogService>,
) -> Result<CatalogDetail, CommandError> {
    state.detail(&id).await.map_err(Into::into)
}
