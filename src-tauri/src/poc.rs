use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use jmcomic_core::{
    CatalogItem, CoreError, DownloadProgress, DownloadStatus, MockOptions, MockTransport, PocCore,
    PocSnapshot,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;
use uuid::Uuid;

pub const DOWNLOAD_EVENT: &str = "poc-download-progress";

type SharedCore = Arc<Mutex<PocCore<MockTransport>>>;

pub struct AppState {
    core: SharedCore,
    download_dir: PathBuf,
    cancel_tokens: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl AppState {
    pub fn new(database_path: PathBuf, download_dir: PathBuf) -> Result<Self, CoreError> {
        Ok(Self {
            core: Arc::new(Mutex::new(PocCore::open_mock(&database_path)?)),
            download_dir,
            cancel_tokens: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    fn lock_core(&self) -> Result<MutexGuard<'_, PocCore<MockTransport>>, CommandError> {
        self.core.lock().map_err(|_| CommandError::state())
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
        }
    }

    fn state() -> Self {
        Self::new("state_unavailable", "应用核心状态不可用")
    }
}

impl From<CoreError> for CommandError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Cancelled => Self::new("cancelled", "下载已取消"),
            CoreError::InvalidId(_) => Self::new("invalid_id", "资源标识不合法"),
            CoreError::UnknownResource(_) => Self::new("not_found", "mock 资源不存在"),
            CoreError::Transport(message) => Self::new("upstream", &message),
            CoreError::Database(_) | CoreError::Io(_) => Self::new("storage", "本地存储操作失败"),
            CoreError::UnsupportedSchema(_) => {
                Self::new("unsupported_schema", "本地数据库版本不受支持")
            }
            CoreError::InvalidData(_) | CoreError::Json(_) => {
                Self::new("invalid_data", "mock 数据格式无效")
            }
        }
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let state = AppState::new(data_dir.join("poc.sqlite"), data_dir.join("downloads"))?;
    app.manage(state);
    Ok(())
}

#[tauri::command]
pub fn refresh_catalog(state: State<'_, AppState>) -> Result<CatalogItem, CommandError> {
    state.lock_core()?.refresh_catalog().map_err(Into::into)
}

#[tauri::command]
pub fn poc_snapshot(state: State<'_, AppState>) -> Result<PocSnapshot, CommandError> {
    state.lock_core()?.snapshot().map_err(Into::into)
}

#[tauri::command]
pub fn start_download(
    asset_id: String,
    options: MockOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    state.lock_core()?.set_mock_options(options);
    let task_id = Uuid::new_v4().to_string();
    let cancel_token = Arc::new(AtomicBool::new(false));
    state
        .cancel_tokens
        .lock()
        .map_err(|_| CommandError::state())?
        .insert(task_id.clone(), Arc::clone(&cancel_token));

    let core = Arc::clone(&state.core);
    let output_dir = state.download_dir.clone();
    let cancel_tokens = Arc::clone(&state.cancel_tokens);
    let task_id_for_worker = task_id.clone();

    tauri::async_runtime::spawn(async move {
        let app_for_worker = app.clone();
        let cancel_token_for_worker = Arc::clone(&cancel_token);
        let task_id_for_result = task_id_for_worker.clone();
        let asset_id_for_result = asset_id.clone();
        let worker_task_id = task_id_for_worker.clone();

        let result = tauri::async_runtime::spawn_blocking(move || {
            let core = core.lock().map_err(|_| CommandError::state())?;
            core.download(
                &worker_task_id,
                &asset_id,
                &output_dir,
                |event| {
                    let _ = app_for_worker.emit(DOWNLOAD_EVENT, event);
                },
                || cancel_token_for_worker.load(Ordering::SeqCst),
            )
            .map(|_| ())
            .map_err(CommandError::from)
        })
        .await;

        if result.is_err() {
            let _ = app.emit(
                DOWNLOAD_EVENT,
                DownloadProgress {
                    task_id: task_id_for_result,
                    asset_id: asset_id_for_result,
                    status: DownloadStatus::Failed,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                },
            );
        }

        if let Ok(mut tokens) = cancel_tokens.lock() {
            tokens.remove(&task_id_for_worker);
        }
    });

    Ok(task_id)
}

#[tauri::command]
pub fn cancel_download(task_id: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let tokens = state
        .cancel_tokens
        .lock()
        .map_err(|_| CommandError::state())?;
    let token = tokens
        .get(&task_id)
        .ok_or_else(|| CommandError::new("not_found", "下载任务不存在或已结束"))?;
    token.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn image_protocol(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let cover_id = request.uri().path().trim_start_matches('/');
    let result = context
        .app_handle()
        .state::<AppState>()
        .lock_core()
        .and_then(|core| core.image(cover_id).map_err(CommandError::from));

    match result {
        Ok(image) => tauri::http::Response::builder()
            .status(200)
            .header("Content-Type", image.content_type)
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(image.bytes),
        Err(error) => tauri::http::Response::builder()
            .status(if error.code == "not_found" { 404 } else { 400 })
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(error.message.into_bytes()),
    }
    .unwrap_or_else(|_| {
        tauri::http::Response::builder()
            .status(500)
            .body(Vec::new())
            .expect("static response must build")
    })
}
