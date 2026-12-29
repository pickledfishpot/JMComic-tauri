use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{CoreError, offline::OfflineService, storage::open_database};

use super::{FavoriteInput, FavoriteItem, FavoritePage};

pub struct FavoriteService {
    database_path: PathBuf,
    download_dir: PathBuf,
}

impl FavoriteService {
    pub fn new(database_path: PathBuf, download_dir: PathBuf) -> Self {
        Self {
            database_path,
            download_dir,
        }
    }

    pub fn add(&self, mut input: FavoriteInput) -> Result<FavoriteItem, CoreError> {
        validate_input(&input)?;
        if input.author.trim().is_empty() {
            input.author = "未知作者".into();
        }
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| CoreError::InvalidData("系统时间早于 Unix 纪元".into()))?
            .as_millis();
        let created_at = i64::try_from(created_at)
            .map_err(|_| CoreError::InvalidData("收藏时间超出范围".into()))?;
        let connection = self.connection()?;
        connection.execute(
            "INSERT OR IGNORE INTO favorite_catalog (
               catalog_id, catalog_title, author, cover_id, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                input.catalog_id,
                input.catalog_title,
                input.author,
                input.cover_id,
                created_at
            ],
        )?;
        connection.execute(
            "UPDATE favorite_catalog
             SET catalog_title = ?2, author = ?3, cover_id = ?4 WHERE catalog_id = ?1",
            params![
                input.catalog_id,
                input.catalog_title,
                input.author,
                input.cover_id
            ],
        )?;
        self.get(&input.catalog_id)?
            .ok_or_else(|| CoreError::InvalidData("收藏保存后不可读取".into()))
    }

    pub fn remove(&self, catalog_id: &str) -> Result<bool, CoreError> {
        validate_component(catalog_id.trim())?;
        let connection = self.connection()?;
        let removed = connection.execute(
            "DELETE FROM favorite_catalog WHERE catalog_id = ?1",
            [catalog_id.trim()],
        )?;
        Ok(removed > 0)
    }

    pub fn get(&self, catalog_id: &str) -> Result<Option<FavoriteItem>, CoreError> {
        validate_component(catalog_id.trim())?;
        let connection = self.connection()?;
        let favorite = connection
            .query_row(
                "SELECT catalog_id, catalog_title, author, cover_id, created_at
                 FROM favorite_catalog WHERE catalog_id = ?1",
                [catalog_id.trim()],
                favorite_from_row,
            )
            .optional()?;
        Ok(favorite.map(|favorite| self.with_offline_chapter(favorite)))
    }

    pub fn search(&self, query: &str) -> Result<FavoritePage, CoreError> {
        let query = query.trim();
        if query.chars().count() > 50 {
            return Err(CoreError::InvalidInput(
                "搜索关键词不能超过 50 个字符".into(),
            ));
        }
        let normalized = query.to_lowercase();
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT catalog_id, catalog_title, author, cover_id, created_at
             FROM favorite_catalog ORDER BY created_at DESC, catalog_id DESC",
        )?;
        let items = statement
            .query_map([], favorite_from_row)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|item| {
                normalized.is_empty()
                    || item.catalog_title.to_lowercase().contains(&normalized)
                    || item.author.to_lowercase().contains(&normalized)
            })
            .map(|favorite| self.with_offline_chapter(favorite))
            .collect::<Vec<_>>();

        Ok(FavoritePage {
            total: u32::try_from(items.len())
                .map_err(|_| CoreError::InvalidData("favorite list is too large".into()))?,
            query: query.to_owned(),
            items,
        })
    }

    fn with_offline_chapter(&self, mut favorite: FavoriteItem) -> FavoriteItem {
        let offline = OfflineService::new(self.database_path.clone(), self.download_dir.clone());
        favorite.offline_chapter_id = offline
            .first_available_chapter(&favorite.catalog_id)
            .ok()
            .flatten()
            .map(|chapter| chapter.id);
        favorite
    }

    fn connection(&self) -> Result<Connection, CoreError> {
        open_database(&self.database_path)
    }
}

fn favorite_from_row(row: &Row<'_>) -> rusqlite::Result<FavoriteItem> {
    Ok(FavoriteItem {
        catalog_id: row.get(0)?,
        catalog_title: row.get(1)?,
        author: row.get(2)?,
        cover_id: row.get(3)?,
        created_at: row.get(4)?,
        offline_chapter_id: None,
    })
}

fn validate_input(input: &FavoriteInput) -> Result<(), CoreError> {
    validate_component(&input.catalog_id)?;
    validate_component(&input.cover_id)?;
    if input.catalog_title.trim().is_empty() {
        return Err(CoreError::InvalidInput("漫画标题不能为空".into()));
    }
    Ok(())
}

fn validate_component(value: &str) -> Result<(), CoreError> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(CoreError::InvalidId(value.to_owned()));
    }
    Ok(())
}
