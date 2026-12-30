use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use jmcomic_core::download::{ChapterDownloadProgress, ChapterDownloadTask, DownloadService};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;

use crate::{
    error::CommandError,
    transport::{PlatformReaderTransport, reader_transport},
};

pub const CHAPTER_DOWNLOAD_EVENT: &str = "chapter-download-progress";

type PlatformDownloadService = DownloadService<PlatformReaderTransport>;

struct ActiveDownload {
    task_id: String,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
}

struct QueueState {
    active: Option<ActiveDownload>,
    worker_running: bool,
}

pub struct DownloadManager {
    service: Arc<PlatformDownloadService>,
    queue: Arc<Mutex<QueueState>>,
    submission: Mutex<()>,
}

impl DownloadManager {
    async fn start(
        &self,
        app: AppHandle,
        chapter_id: String,
        catalog_id: Option<String>,
    ) -> Result<ChapterDownloadTask, CommandError> {
        let (task, should_start) = {
            let _submission = self.submission.lock().await;
            self.service
                .create_or_retry_with_catalog(&chapter_id, catalog_id.as_deref())
                .await?
        };
        if should_start {
            self.ensure_worker(app).await;
        }
        Ok(task)
    }

    async fn ensure_worker(&self, app: AppHandle) {
        let mut queue = self.queue.lock().await;
        if queue.worker_running {
            return;
        }
        queue.worker_running = true;

        let service = Arc::clone(&self.service);
        let queue_for_worker = Arc::clone(&self.queue);
        tauri::async_runtime::spawn(async move {
            run_queue(service, queue_for_worker, app).await;
        });
    }

    async fn cancel(&self, app: AppHandle, task_id: &str) -> Result<(), CommandError> {
        let queue = self.queue.lock().await;
        if let Some(active) = queue.active.as_ref()
            && active.task_id == task_id
        {
            active.cancel.store(true, Ordering::SeqCst);
            return Ok(());
        }

        if let Some(task) = self.service.cancel_queued(task_id)? {
            let _ = app.emit(CHAPTER_DOWNLOAD_EVENT, ChapterDownloadProgress::from(&task));
            return Ok(());
        }
        Err(CommandError::new("not_found", "下载任务不存在或已结束"))
    }

    async fn pause(&self, app: AppHandle, task_id: &str) -> Result<(), CommandError> {
        let queue = self.queue.lock().await;
        if let Some(active) = queue.active.as_ref()
            && active.task_id == task_id
        {
            active.pause.store(true, Ordering::SeqCst);
            return Ok(());
        }

        if let Some(task) = self.service.pause_queued(task_id)? {
            let _ = app.emit(CHAPTER_DOWNLOAD_EVENT, ChapterDownloadProgress::from(&task));
            return Ok(());
        }
        Err(CommandError::new("not_found", "下载任务不存在或已完成"))
    }

    async fn delete(&self, task_id: &str) -> Result<Option<ChapterDownloadTask>, CommandError> {
        let _submission = self.submission.lock().await;
        let queue = self.queue.lock().await;
        if queue
            .active
            .as_ref()
            .is_some_and(|active| active.task_id == task_id)
        {
            return Err(CommandError::new(
                "download_active",
                "请先取消下载，再删除任务和文件",
            ));
        }
        self.service.delete(task_id).await.map_err(Into::into)
    }
}

async fn run_queue(
    service: Arc<PlatformDownloadService>,
    queue: Arc<Mutex<QueueState>>,
    app: AppHandle,
) {
    loop {
        let next = {
            let mut queue = queue.lock().await;
            match service.next_queued() {
                Ok(Some(task)) => {
                    let cancel = Arc::new(AtomicBool::new(false));
                    let pause = Arc::new(AtomicBool::new(false));
                    let task_id = task.task_id.clone();
                    queue.active = Some(ActiveDownload {
                        task_id: task_id.clone(),
                        cancel: Arc::clone(&cancel),
                        pause: Arc::clone(&pause),
                    });
                    Some((task_id, cancel, pause))
                }
                Ok(None) => {
                    queue.active = None;
                    queue.worker_running = false;
                    None
                }
                Err(error) => {
                    queue.active = None;
                    queue.worker_running = false;
                    eprintln!("chapter download queue stopped: {error}");
                    None
                }
            }
        };
        let Some((task_id, cancel, pause)) = next else {
            break;
        };

        let progress_app = app.clone();
        let _ = service
            .download_with_pause(
                &task_id,
                move || cancel.load(Ordering::SeqCst),
                move || pause.load(Ordering::SeqCst),
                move |event| {
                    let _ = progress_app.emit(CHAPTER_DOWNLOAD_EVENT, &event);
                },
            )
            .await;

        let mut queue = queue.lock().await;
        if queue
            .active
            .as_ref()
            .is_some_and(|active| active.task_id == task_id)
        {
            queue.active = None;
        }
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let service = Arc::new(PlatformDownloadService::new(
        data_dir.join("poc.sqlite"),
        data_dir.join("chapter-downloads"),
        reader_transport(Duration::from_secs(1))?,
    ));
    service.recover_interrupted()?;
    app.manage(DownloadManager {
        service,
        queue: Arc::new(Mutex::new(QueueState {
            active: None,
            worker_running: false,
        })),
        submission: Mutex::new(()),
    });

    let app_handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let manager = app_handle.state::<DownloadManager>();
        manager.ensure_worker(app_handle.clone()).await;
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
    catalog_id: Option<String>,
    app: AppHandle,
    state: State<'_, DownloadManager>,
) -> Result<ChapterDownloadTask, CommandError> {
    state.start(app, chapter_id, catalog_id).await
}

#[tauri::command]
pub async fn cancel_chapter_download(
    task_id: String,
    app: AppHandle,
    state: State<'_, DownloadManager>,
) -> Result<(), CommandError> {
    state.cancel(app, &task_id).await
}

#[tauri::command]
pub async fn pause_chapter_download(
    task_id: String,
    app: AppHandle,
    state: State<'_, DownloadManager>,
) -> Result<(), CommandError> {
    state.pause(app, &task_id).await
}

#[tauri::command]
pub async fn resume_chapter_download(
    chapter_id: String,
    catalog_id: Option<String>,
    app: AppHandle,
    state: State<'_, DownloadManager>,
) -> Result<ChapterDownloadTask, CommandError> {
    state.start(app, chapter_id, catalog_id).await
}

#[tauri::command]
pub async fn delete_chapter_download(
    task_id: String,
    state: State<'_, DownloadManager>,
) -> Result<Option<ChapterDownloadTask>, CommandError> {
    state.delete(&task_id).await
}
