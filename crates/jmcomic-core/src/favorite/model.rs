use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FavoriteInput {
    pub catalog_id: String,
    pub catalog_title: String,
    pub author: String,
    pub cover_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FavoriteItem {
    pub catalog_id: String,
    pub catalog_title: String,
    pub author: String,
    pub cover_id: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub offline_chapter_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FavoritePage {
    pub items: Vec<FavoriteItem>,
    pub total: u32,
    pub query: String,
}
