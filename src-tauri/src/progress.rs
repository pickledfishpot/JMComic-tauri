use jmcomic_core::progress::{ReadingProgress, ReadingProgressInput, ReadingService};
use tauri::{Manager, State};

use crate::error::CommandError;

pub struct ReadingState {
    service: ReadingService,
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    app.manage(ReadingState {
        service: ReadingService::new(
            data_dir.join("poc.sqlite"),
            data_dir.join("chapter-downloads"),
        ),
    });
    Ok(())
}

#[tauri::command]
pub fn reading_progress(
    chapter_id: String,
    state: State<'_, ReadingState>,
) -> Result<Option<ReadingProgress>, CommandError> {
    state.service.get(&chapter_id).map_err(Into::into)
}

#[tauri::command]
pub fn save_reading_progress(
    input: ReadingProgressInput,
    state: State<'_, ReadingState>,
) -> Result<ReadingProgress, CommandError> {
    state.service.save(input).map_err(Into::into)
}

#[tauri::command]
pub fn recent_reading(
    state: State<'_, ReadingState>,
) -> Result<Vec<ReadingProgress>, CommandError> {
    state.service.recent().map_err(Into::into)
}
