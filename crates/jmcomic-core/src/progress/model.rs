use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadingProgressInput {
    pub chapter_id: String,
    pub catalog_id: String,
    pub catalog_title: String,
    pub author: String,
    pub title: String,
    pub page_index: u32,
    pub page_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadingProgress {
    pub chapter_id: String,
    pub catalog_id: String,
    pub catalog_title: String,
    pub author: String,
    pub title: String,
    pub page_index: u32,
    pub page_count: u32,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub offline_available: bool,
}
