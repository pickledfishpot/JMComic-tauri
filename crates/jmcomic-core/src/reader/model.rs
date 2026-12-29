use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalog::ChapterSummary;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReaderPage {
    pub id: String,
    pub image_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReaderChapter {
    pub id: String,
    pub catalog_id: String,
    pub catalog_title: String,
    pub author: String,
    pub title: String,
    pub pages: Vec<ReaderPage>,
    pub previous_chapter: Option<ChapterSummary>,
    pub next_chapter: Option<ChapterSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReaderPrefetchPlan {
    pub chapter_id: String,
    #[ts(type = "number")]
    pub generation: u64,
    pub image_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReaderCacheUsage {
    pub image_count: u32,
    #[ts(type = "number")]
    pub total_bytes: i64,
    #[ts(type = "number")]
    pub max_bytes: i64,
}
