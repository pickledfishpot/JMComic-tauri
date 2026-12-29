use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{CoreError, offline::OfflineService, storage::open_database};

use super::{ReadingProgress, ReadingProgressInput};

pub struct ReadingService {
    database_path: PathBuf,
    download_dir: PathBuf,
}

impl ReadingService {
    pub fn new(database_path: PathBuf, download_dir: PathBuf) -> Self {
        Self {
            database_path,
            download_dir,
        }
    }

    pub fn save(&self, mut input: ReadingProgressInput) -> Result<ReadingProgress, CoreError> {
        validate_input(&input)?;
        if input.catalog_title.trim().is_empty() {
            input.catalog_title = format!("漫画 {}", input.catalog_id);
        }
        if input.author.trim().is_empty() {
            input.author = "未知作者".into();
        }
        let updated_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| CoreError::InvalidData("系统时间早于 Unix 纪元".into()))?
            .as_millis();
        let updated_at = i64::try_from(updated_at)
            .map_err(|_| CoreError::InvalidData("阅读时间超出范围".into()))?;
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO reading_progress (
               chapter_id, catalog_id, catalog_title, author, title,
               page_index, page_count, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(chapter_id) DO UPDATE SET
               catalog_id = excluded.catalog_id,
               catalog_title = excluded.catalog_title,
               author = excluded.author,
               title = excluded.title,
               page_index = excluded.page_index,
               page_count = excluded.page_count,
               updated_at = excluded.updated_at",
            params![
                input.chapter_id,
                input.catalog_id,
                input.catalog_title,
                input.author,
                input.title,
                input.page_index,
                input.page_count,
                updated_at,
            ],
        )?;
        self.get(&input.chapter_id)?
            .ok_or_else(|| CoreError::InvalidData("阅读进度保存后不可读取".into()))
    }

    pub fn get(&self, chapter_id: &str) -> Result<Option<ReadingProgress>, CoreError> {
        let chapter_id = chapter_id.trim();
        if chapter_id.is_empty() {
            return Err(CoreError::InvalidInput("章节 ID 不能为空".into()));
        }
        let connection = self.connection()?;
        let progress = connection
            .query_row(
                "SELECT chapter_id, catalog_id, catalog_title, author, title,
                        page_index, page_count, updated_at
                 FROM reading_progress WHERE chapter_id = ?1",
                [chapter_id],
                progress_from_row,
            )
            .optional()?;
        Ok(progress.map(|progress| self.with_offline_availability(progress)))
    }

    pub fn recent(&self) -> Result<Vec<ReadingProgress>, CoreError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT chapter_id, catalog_id, catalog_title, author, title,
                    page_index, page_count, updated_at
             FROM reading_progress ORDER BY updated_at DESC, chapter_id DESC LIMIT 20",
        )?;
        let progress = statement
            .query_map([], progress_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(progress
            .into_iter()
            .map(|progress| self.with_offline_availability(progress))
            .collect())
    }

    fn with_offline_availability(&self, mut progress: ReadingProgress) -> ReadingProgress {
        let offline = OfflineService::new(self.database_path.clone(), self.download_dir.clone());
        progress.offline_available = offline.chapter(&progress.chapter_id).is_ok();
        progress
    }

    fn connection(&self) -> Result<Connection, CoreError> {
        open_database(&self.database_path)
    }
}

fn progress_from_row(row: &Row<'_>) -> rusqlite::Result<ReadingProgress> {
    Ok(ReadingProgress {
        chapter_id: row.get(0)?,
        catalog_id: row.get(1)?,
        catalog_title: row.get(2)?,
        author: row.get(3)?,
        title: row.get(4)?,
        page_index: row.get(5)?,
        page_count: row.get(6)?,
        updated_at: row.get(7)?,
        offline_available: false,
    })
}

fn validate_input(input: &ReadingProgressInput) -> Result<(), CoreError> {
    validate_component(&input.chapter_id)?;
    validate_component(&input.catalog_id)?;
    if input.title.trim().is_empty() {
        return Err(CoreError::InvalidInput("章节标题不能为空".into()));
    }
    if input.page_count == 0 || input.page_index == 0 || input.page_index > input.page_count {
        return Err(CoreError::InvalidInput("阅读页码超出章节范围".into()));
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
