use jmcomic_core::{
    ImagePayload,
    offline::{OfflineLibraryPage, OfflineService},
    reader::ReaderChapter,
};
use tauri::{AppHandle, Manager, State};

use crate::error::CommandError;

pub struct OfflineState {
    service: OfflineService,
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    app.manage(OfflineState {
        service: OfflineService::new(
            data_dir.join("poc.sqlite"),
            data_dir.join("chapter-downloads"),
        ),
    });
    Ok(())
}

pub fn image(app: &AppHandle, id: &str) -> Result<ImagePayload, CommandError> {
    app.state::<OfflineState>()
        .service
        .image(id)
        .map_err(Into::into)
}

#[tauri::command]
pub fn offline_search(
    query: String,
    state: State<'_, OfflineState>,
) -> Result<OfflineLibraryPage, CommandError> {
    state.service.search(&query).map_err(Into::into)
}

#[tauri::command]
pub fn offline_chapter(
    id: String,
    state: State<'_, OfflineState>,
) -> Result<ReaderChapter, CommandError> {
    state.service.chapter(&id).map_err(Into::into)
}
