use std::{fs, path::PathBuf};

use rusqlite::Connection;

use crate::{
    CoreError, ImagePayload,
    catalog::ChapterSummary,
    download::file_extension,
    reader::{ReaderChapter, ReaderPage},
    storage::open_database,
};

use super::{OfflineChapterSummary, OfflineLibraryPage};

pub struct OfflineService {
    database_path: PathBuf,
    download_dir: PathBuf,
}

impl OfflineService {
    pub fn new(database_path: PathBuf, download_dir: PathBuf) -> Self {
        Self {
            database_path,
            download_dir,
        }
    }

    pub fn search(&self, query: &str) -> Result<OfflineLibraryPage, CoreError> {
        let query = query.trim();
        if query.chars().count() > 50 {
            return Err(CoreError::InvalidInput(
                "搜索关键词不能超过 50 个字符".into(),
            ));
        }
        let normalized = query.to_lowercase();
        let items = self
            .available_records()?
            .into_iter()
            .map(OfflineChapterSummary::from)
            .filter(|item| {
                normalized.is_empty()
                    || item.catalog_title.to_lowercase().contains(&normalized)
                    || item.author.to_lowercase().contains(&normalized)
                    || item.title.to_lowercase().contains(&normalized)
            })
            .collect::<Vec<_>>();

        Ok(OfflineLibraryPage {
            total: u32::try_from(items.len())
                .map_err(|_| CoreError::InvalidData("offline library is too large".into()))?,
            query: query.to_owned(),
            items,
        })
    }

    pub fn first_available_chapter(
        &self,
        catalog_id: &str,
    ) -> Result<Option<ChapterSummary>, CoreError> {
        Ok(self
            .available_records()?
            .iter()
            .find(|record| record.catalog_id == catalog_id)
            .map(chapter_summary))
    }

    pub fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(CoreError::InvalidInput("章节 ID 不能为空".into()));
        }
        let records = self.available_records()?;
        let index = records
            .iter()
            .position(|record| record.chapter_id == id)
            .ok_or_else(|| CoreError::UnknownResource(format!("offline chapter {id}")))?;
        let record = records[index].clone();
        let previous_chapter = index
            .checked_sub(1)
            .and_then(|previous| records.get(previous))
            .filter(|previous| previous.catalog_id == record.catalog_id)
            .map(chapter_summary);
        let next_chapter = records
            .get(index + 1)
            .filter(|next| next.catalog_id == record.catalog_id)
            .map(chapter_summary);
        Ok(reader_chapter(record, previous_chapter, next_chapter))
    }

    pub fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let (chapter_id, page_index) = parse_image_id(id)?;
        let record = self
            .available_records()?
            .into_iter()
            .find(|record| record.chapter_id == chapter_id)
            .ok_or_else(|| CoreError::UnknownResource(format!("offline chapter {chapter_id}")))?;
        let page = record
            .pages
            .iter()
            .find(|page| page.page_index == page_index)
            .ok_or_else(|| CoreError::UnknownResource(format!("offline image {id}")))?;
        let path = self
            .managed_path(&record, page_index, &page.content_type)
            .ok_or_else(|| CoreError::UnknownResource(format!("offline image {id}")))?;
        Ok(ImagePayload {
            bytes: fs::read(path)?,
            content_type: page.content_type.clone(),
        })
    }

    fn available_records(&self) -> Result<Vec<OfflineRecord>, CoreError> {
        let connection = open_database(&self.database_path)?;
        let mut statement = connection.prepare(
            "SELECT chapter_id, catalog_id, catalog_title, author, title, total_pages
             FROM chapter_download_task
             WHERE status = 'completed' AND total_pages > 0
               AND completed_pages = total_pages
             ORDER BY catalog_id, chapter_id",
        )?;
        let records = statement
            .query_map([], |row| {
                let chapter_id: String = row.get(0)?;
                let catalog_id: String = row.get(1)?;
                let catalog_title: String = row.get(2)?;
                let author: String = row.get(3)?;
                Ok(OfflineRecord {
                    chapter_id,
                    catalog_id: catalog_id.clone(),
                    catalog_title: if catalog_title.is_empty() {
                        format!("漫画 {catalog_id}")
                    } else {
                        catalog_title
                    },
                    author: if author.is_empty() {
                        "未知作者".into()
                    } else {
                        author
                    },
                    title: row.get(4)?,
                    page_count: row.get(5)?,
                    pages: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);

        let mut available = Vec::new();
        for mut record in records {
            if validate_component(&record.chapter_id).is_err()
                || validate_component(&record.catalog_id).is_err()
            {
                continue;
            }
            record.pages = completed_pages(&connection, &record.chapter_id)?;
            let complete = usize::try_from(record.page_count).ok() == Some(record.pages.len())
                && record.pages.iter().enumerate().all(|(index, page)| {
                    usize::try_from(page.page_index).ok() == Some(index + 1)
                        && self
                            .managed_path(&record, page.page_index, &page.content_type)
                            .is_some()
                });
            if complete {
                available.push(record);
            }
        }
        Ok(available)
    }

    fn managed_path(
        &self,
        record: &OfflineRecord,
        page_index: u32,
        content_type: &str,
    ) -> Option<PathBuf> {
        let extension = file_extension(content_type)?;
        let root = self.download_dir.canonicalize().ok()?;
        let path = root
            .join(&record.catalog_id)
            .join(&record.chapter_id)
            .join(format!("{page_index:04}.{extension}"))
            .canonicalize()
            .ok()?;
        if path.starts_with(&root) && path.is_file() {
            Some(path)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
struct OfflineRecord {
    chapter_id: String,
    catalog_id: String,
    catalog_title: String,
    author: String,
    title: String,
    page_count: u32,
    pages: Vec<OfflinePageRecord>,
}

#[derive(Debug, Clone)]
struct OfflinePageRecord {
    page_id: String,
    page_index: u32,
    content_type: String,
}

impl From<OfflineRecord> for OfflineChapterSummary {
    fn from(record: OfflineRecord) -> Self {
        Self {
            cover_image_id: format!("offline-{}-page-001", record.chapter_id),
            chapter_id: record.chapter_id,
            catalog_id: record.catalog_id,
            catalog_title: record.catalog_title,
            author: record.author,
            title: record.title,
            page_count: record.page_count,
        }
    }
}

fn reader_chapter(
    record: OfflineRecord,
    previous_chapter: Option<ChapterSummary>,
    next_chapter: Option<ChapterSummary>,
) -> ReaderChapter {
    let pages = record
        .pages
        .iter()
        .map(|page| ReaderPage {
            id: page.page_id.clone(),
            image_id: format!("offline-{}-page-{:03}", record.chapter_id, page.page_index),
        })
        .collect();
    ReaderChapter {
        id: record.chapter_id,
        catalog_id: record.catalog_id,
        catalog_title: record.catalog_title,
        author: record.author,
        title: record.title,
        pages,
        previous_chapter,
        next_chapter,
    }
}

fn chapter_summary(record: &OfflineRecord) -> ChapterSummary {
    ChapterSummary {
        id: record.chapter_id.clone(),
        title: record.title.clone(),
    }
}

fn completed_pages(
    connection: &Connection,
    chapter_id: &str,
) -> Result<Vec<OfflinePageRecord>, CoreError> {
    let mut statement = connection.prepare(
        "SELECT page_id, page_index, content_type FROM chapter_download_page
         WHERE task_id = ?1 AND status = 'completed' ORDER BY page_index",
    )?;
    let pages = statement
        .query_map([chapter_id], |row| {
            Ok(OfflinePageRecord {
                page_id: row.get(0)?,
                page_index: row.get(1)?,
                content_type: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(pages)
}

fn parse_image_id(id: &str) -> Result<(&str, u32), CoreError> {
    let remainder = id
        .strip_prefix("offline-")
        .ok_or_else(|| CoreError::InvalidId(id.to_owned()))?;
    let (chapter_id, page_index) = remainder
        .rsplit_once("-page-")
        .ok_or_else(|| CoreError::InvalidId(id.to_owned()))?;
    validate_component(chapter_id)?;
    let page_index = page_index
        .parse::<u32>()
        .ok()
        .filter(|index| *index > 0)
        .ok_or_else(|| CoreError::InvalidId(id.to_owned()))?;
    Ok((chapter_id, page_index))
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
