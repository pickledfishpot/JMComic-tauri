use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use jmcomic_core::{
    download::{ChapterDownloadTask, DownloadService},
    reader::MockReaderTransport,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;

use crate::error::CommandError;

pub const CHAPTER_DOWNLOAD_EVENT: &str = "chapter-download-progress";

type PlatformDownloadService = DownloadService<MockReaderTransport>;

struct ActiveDownload {
    task_id: String,
    cancel: Arc<AtomicBool>,
}

pub struct DownloadManager {
    service: Arc<PlatformDownloadService>,
    active: Arc<Mutex<Option<ActiveDownload>>>,
}

impl DownloadManager {
    async fn start(
        &self,
        app: AppHandle,
        chapter_id: String,
    ) -> Result<ChapterDownloadTask, CommandError> {
        let mut active = self.active.lock().await;
        if active.is_some() {
            return Err(CommandError::new(
                "download_busy",
                "已有章节下载进行中，请等待完成或取消后再试",
            ));
        }

        let (task, should_start) = self.service.create_or_retry(&chapter_id).await?;
        if !should_start {
            return Ok(task);
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let task_id = task.task_id.clone();
        *active = Some(ActiveDownload {
            task_id: task_id.clone(),
            cancel: Arc::clone(&cancel),
        });

        let service = Arc::clone(&self.service);
        let active_for_worker = Arc::clone(&self.active);
        tauri::async_runtime::spawn(async move {
            let cancel_for_worker = Arc::clone(&cancel);
            let progress_app = app.clone();
            let task_id_for_worker = task_id.clone();
            let _ = service
                .download(
                    &task_id,
                    move || cancel_for_worker.load(Ordering::SeqCst),
                    move |event| {
                        let _ = progress_app.emit(CHAPTER_DOWNLOAD_EVENT, &event);
                    },
                )
                .await;
            let mut active = active_for_worker.lock().await;
            if active
                .as_ref()
                .is_some_and(|active| active.task_id == task_id_for_worker)
            {
                *active = None;
            }
        });

        Ok(task)
    }

    async fn cancel(&self, task_id: &str) -> Result<(), CommandError> {
        let active = self.active.lock().await;
        let active = active
            .as_ref()
            .ok_or_else(|| CommandError::new("not_found", "当前没有进行中的章节下载"))?;
        if active.task_id != task_id {
            return Err(CommandError::new("not_found", "下载任务不存在或已结束"));
        }
        active.cancel.store(true, Ordering::SeqCst);
        Ok(())
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let service = Arc::new(PlatformDownloadService::new(
        data_dir.join("poc.sqlite"),
        data_dir.join("chapter-downloads"),
        MockReaderTransport::with_delay(Duration::from_millis(200)),
    ));
    service.recover_interrupted()?;
    app.manage(DownloadManager {
        service,
        active: Arc::new(Mutex::new(None)),
    });
    Ok(())
}

#[tauri::command]
pub fn chapter_downloads(
    state: State<'_, DownloadManager>,
) -> Result<Vec<ChapterDownloadTask>, CommandError> {
    state.service.snapshot().map_err(Into::into)
}

#[tauri::command]
pub async fn download_chapter(
    chapter_id: String,
    app: AppHandle,
    state: State<'_, DownloadManager>,
) -> Result<ChapterDownloadTask, CommandError> {
    state.start(app, chapter_id).await
}

#[tauri::command]
pub async fn cancel_chapter_download(
    task_id: String,
    state: State<'_, DownloadManager>,
) -> Result<(), CommandError> {
    state.cancel(&task_id).await
}
