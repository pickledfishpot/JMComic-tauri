use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::DownloadStatus;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChapterDownloadTask {
    pub task_id: String,
    pub catalog_id: String,
    pub chapter_id: String,
    pub title: String,
    pub status: DownloadStatus,
    pub total_pages: u32,
    pub completed_pages: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChapterDownloadProgress {
    pub task_id: String,
    pub chapter_id: String,
    pub status: DownloadStatus,
    pub total_pages: u32,
    pub completed_pages: u32,
    pub current_page_id: Option<String>,
}

impl From<&ChapterDownloadTask> for ChapterDownloadProgress {
    fn from(task: &ChapterDownloadTask) -> Self {
        Self {
            task_id: task.task_id.clone(),
            chapter_id: task.chapter_id.clone(),
            status: task.status,
            total_pages: task.total_pages,
            completed_pages: task.completed_pages,
            current_page_id: None,
        }
    }
}
