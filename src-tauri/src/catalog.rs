use jmcomic_core::catalog::{CatalogPage, CatalogService, MockCatalogTransport};
use tauri::{Manager, State};

use crate::error::CommandError;

pub type PlatformCatalogService = CatalogService<MockCatalogTransport>;

pub fn setup(app: &mut tauri::App) {
    app.manage(PlatformCatalogService::new(MockCatalogTransport));
}

#[tauri::command]
pub fn catalog_search(
    query: String,
    state: State<'_, PlatformCatalogService>,
) -> Result<CatalogPage, CommandError> {
    state.search(&query).map_err(Into::into)
}
