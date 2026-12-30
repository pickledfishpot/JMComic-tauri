use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CatalogSort {
    #[default]
    Latest,
    MostViewed,
    MostImages,
    MostLiked,
}

impl CatalogSort {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Latest => "mr",
            Self::MostViewed => "mv",
            Self::MostImages => "mp",
            Self::MostLiked => "tf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogSummary {
    pub id: String,
    pub title: String,
    pub author: String,
    pub cover_id: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogPage {
    pub items: Vec<CatalogSummary>,
    pub total: u32,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChapterSummary {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogDetail {
    pub id: String,
    pub title: String,
    pub author: String,
    pub cover_id: String,
    pub tags: Vec<String>,
    pub description: String,
    pub chapters: Vec<ChapterSummary>,
}
