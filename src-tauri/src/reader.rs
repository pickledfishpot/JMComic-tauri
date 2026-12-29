use jmcomic_core::reader::{MockReaderTransport, ReaderChapter, ReaderService};
use tauri::{Manager, State};

use crate::error::CommandError;

pub type PlatformReaderService = ReaderService<MockReaderTransport>;

pub fn setup(app: &mut tauri::App) {
    app.manage(PlatformReaderService::new(MockReaderTransport::default()));
}

#[tauri::command]
pub async fn reader_chapter(
    id: String,
    state: State<'_, PlatformReaderService>,
) -> Result<ReaderChapter, CommandError> {
    state.chapter(&id).await.map_err(Into::into)
}
