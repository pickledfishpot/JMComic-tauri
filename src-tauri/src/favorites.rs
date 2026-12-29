use jmcomic_core::favorite::{FavoriteInput, FavoriteItem, FavoritePage, FavoriteService};
use tauri::{Manager, State};

use crate::error::CommandError;

pub struct FavoriteState {
    service: FavoriteService,
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    app.manage(FavoriteState {
        service: FavoriteService::new(
            data_dir.join("poc.sqlite"),
            data_dir.join("chapter-downloads"),
        ),
    });
    Ok(())
}

#[tauri::command]
pub fn favorite_add(
    input: FavoriteInput,
    state: State<'_, FavoriteState>,
) -> Result<FavoriteItem, CommandError> {
    state.service.add(input).map_err(Into::into)
}

#[tauri::command]
pub fn favorite_remove(
    catalog_id: String,
    state: State<'_, FavoriteState>,
) -> Result<bool, CommandError> {
    state.service.remove(&catalog_id).map_err(Into::into)
}

#[tauri::command]
pub fn favorite_get(
    catalog_id: String,
    state: State<'_, FavoriteState>,
) -> Result<Option<FavoriteItem>, CommandError> {
    state.service.get(&catalog_id).map_err(Into::into)
}

#[tauri::command]
pub fn favorite_search(
    query: String,
    state: State<'_, FavoriteState>,
) -> Result<FavoritePage, CommandError> {
    state.service.search(&query).map_err(Into::into)
}
