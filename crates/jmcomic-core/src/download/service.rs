use std::{io::ErrorKind, path::PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    CoreError, DownloadStatus,
    reader::{ReaderChapter, ReaderTransport},
    storage::open_database,
};

use super::{ChapterDownloadProgress, ChapterDownloadTask};

pub struct DownloadService<T: ReaderTransport> {
    database_path: PathBuf,
    download_dir: PathBuf,
    transport: T,
}

impl<T: ReaderTransport> DownloadService<T> {
    pub fn new(database_path: PathBuf, download_dir: PathBuf, transport: T) -> Self {
        Self {
            database_path,
            download_dir,
            transport,
        }
    }

    pub fn recover_interrupted(&self) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_task SET status = 'failed'
             WHERE status = 'running'",
            [],
        )?;
        connection.execute(
            "UPDATE chapter_download_page SET status = 'failed'
             WHERE status = 'running'",
            [],
        )?;
        recount_all(&connection)?;
        Ok(())
    }

    pub fn snapshot(&self) -> Result<Vec<ChapterDownloadTask>, CoreError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT task_id, catalog_id, chapter_id, title, status, total_pages, completed_pages
             FROM chapter_download_task ORDER BY queue_order, task_id",
        )?;
        let tasks = statement
            .query_map([], task_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tasks)
    }

    pub fn next_queued(&self) -> Result<Option<ChapterDownloadTask>, CoreError> {
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT task_id, catalog_id, chapter_id, title, status, total_pages, completed_pages
                 FROM chapter_download_task WHERE status = 'queued'
                 ORDER BY queue_order, task_id LIMIT 1",
                [],
                task_from_row,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn cancel_queued(&self, task_id: &str) -> Result<Option<ChapterDownloadTask>, CoreError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let changed = transaction.execute(
            "UPDATE chapter_download_task SET status = 'cancelled'
             WHERE task_id = ?1 AND status = 'queued'",
            [task_id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        transaction.execute(
            "UPDATE chapter_download_page SET status = 'cancelled'
             WHERE task_id = ?1 AND status != 'completed'",
            [task_id],
        )?;
        recount(&transaction, task_id)?;
        let task = self.task_from_connection(&transaction, task_id)?;
        transaction.commit()?;
        Ok(Some(task))
    }

    pub fn pause_queued(&self, task_id: &str) -> Result<Option<ChapterDownloadTask>, CoreError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let changed = transaction.execute(
            "UPDATE chapter_download_task SET status = 'paused'
             WHERE task_id = ?1 AND status IN ('queued', 'paused')",
            [task_id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        transaction.execute(
            "UPDATE chapter_download_page SET status = 'paused'
             WHERE task_id = ?1 AND status != 'completed'",
            [task_id],
        )?;
        recount(&transaction, task_id)?;
        let task = self.task_from_connection(&transaction, task_id)?;
        transaction.commit()?;
        Ok(Some(task))
    }

    pub async fn delete(&self, task_id: &str) -> Result<Option<ChapterDownloadTask>, CoreError> {
        let task = match self.task(task_id) {
            Ok(task) => task,
            Err(CoreError::UnknownResource(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        if matches!(
            task.status,
            DownloadStatus::Queued | DownloadStatus::Running
        ) {
            return Err(CoreError::InvalidInput(
                "请先取消下载，再删除任务和文件".into(),
            ));
        }
        validate_component(&task.task_id)?;
        validate_component(&task.catalog_id)?;
        validate_component(&task.chapter_id)?;
        self.remove_chapter_files(&task).await?;

        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let changed = transaction.execute(
            "DELETE FROM chapter_download_task
             WHERE task_id = ?1 AND status NOT IN ('queued', 'running')",
            [task_id],
        )?;
        if changed == 0 {
            return Err(CoreError::InvalidInput(
                "下载状态已变化，请取消后再删除".into(),
            ));
        }
        transaction.commit()?;
        Ok(Some(task))
    }

    pub async fn create_or_retry(
        &self,
        chapter_id: &str,
    ) -> Result<(ChapterDownloadTask, bool), CoreError> {
        self.create_or_retry_with_catalog(chapter_id, None).await
    }

    pub async fn create_or_retry_with_catalog(
        &self,
        chapter_id: &str,
        catalog_id: Option<&str>,
    ) -> Result<(ChapterDownloadTask, bool), CoreError> {
        let chapter_id = chapter_id.trim();
        if chapter_id.is_empty() {
            return Err(CoreError::InvalidInput("章节 ID 不能为空".into()));
        }
        let chapter = self
            .transport
            .chapter_with_catalog(chapter_id, catalog_id)
            .await?;
        validate_chapter(&chapter)?;
        let should_start = self.save_or_retry(&chapter)?;
        Ok((self.task(chapter_id)?, should_start))
    }

    pub async fn download(
        &self,
        task_id: &str,
        should_cancel: impl Fn() -> bool + Send + Sync,
        progress: impl Fn(ChapterDownloadProgress) + Send + Sync,
    ) -> Result<ChapterDownloadTask, CoreError> {
        self.download_with_pause(task_id, should_cancel, || false, progress)
            .await
    }

    pub async fn download_with_pause(
        &self,
        task_id: &str,
        should_cancel: impl Fn() -> bool + Send + Sync,
        should_pause: impl Fn() -> bool + Send + Sync,
        progress: impl Fn(ChapterDownloadProgress) + Send + Sync,
    ) -> Result<ChapterDownloadTask, CoreError> {
        let result = self
            .download_inner(task_id, &should_cancel, &should_pause, &progress)
            .await;
        match result {
            Ok(()) => {
                self.set_task_status(task_id, DownloadStatus::Completed)?;
                self.emit(task_id, None, &progress)?;
                self.task(task_id)
            }
            Err(error) => {
                let status = match &error {
                    CoreError::Cancelled => DownloadStatus::Cancelled,
                    CoreError::Paused => DownloadStatus::Paused,
                    _ => DownloadStatus::Failed,
                };
                self.mark_interrupted(task_id, status)?;
                self.emit(task_id, None, &progress)?;
                Err(error)
            }
        }
    }

    async fn download_inner(
        &self,
        task_id: &str,
        should_cancel: &(impl Fn() -> bool + Send + Sync),
        should_pause: &(impl Fn() -> bool + Send + Sync),
        progress: &(impl Fn(ChapterDownloadProgress) + Send + Sync),
    ) -> Result<(), CoreError> {
        let task = self.task(task_id)?;
        let pages = self.pages(task_id)?;
        self.set_task_status(task_id, DownloadStatus::Running)?;
        self.emit(task_id, None, progress)?;

        for page in pages {
            let final_path = self
                .page_path(&task, page.page_index, &page.content_type)
                .ok();
            if final_path.as_ref().is_some_and(|path| path.exists()) {
                self.mark_page_completed(task_id, &page.page_id)?;
                self.emit(task_id, Some(&page.page_id), progress)?;
                continue;
            }
            if should_cancel() {
                return Err(CoreError::Cancelled);
            }
            if should_pause() {
                return Err(CoreError::Paused);
            }

            self.set_page_status(task_id, &page.page_id, DownloadStatus::Running)?;
            let image = self.transport.image(&page.image_id).await?;
            if image.bytes.is_empty() || file_extension(&image.content_type).is_none() {
                return Err(CoreError::InvalidData(
                    "下载图片格式不受支持或内容为空".into(),
                ));
            }
            if should_cancel() {
                return Err(CoreError::Cancelled);
            }
            if should_pause() {
                return Err(CoreError::Paused);
            }

            let final_path = self.page_path(&task, page.page_index, &image.content_type)?;
            self.set_page_content_type(task_id, &page.page_id, &image.content_type)?;
            let parent = final_path
                .parent()
                .ok_or_else(|| CoreError::InvalidData("下载文件路径无效".into()))?;
            tokio::fs::create_dir_all(parent).await?;
            let part_path = final_path.with_extension(format!(
                "{}.part",
                file_extension(&image.content_type)
                    .ok_or_else(|| CoreError::InvalidData("下载图片格式不受支持".into()))?
            ));
            tokio::fs::write(&part_path, image.bytes).await?;
            if should_cancel() {
                return Err(CoreError::Cancelled);
            }
            if should_pause() {
                return Err(CoreError::Paused);
            }
            tokio::fs::rename(part_path, final_path).await?;
            self.mark_page_completed(task_id, &page.page_id)?;
            self.emit(task_id, Some(&page.page_id), progress)?;
        }
        Ok(())
    }

    fn save_or_retry(&self, chapter: &ReaderChapter) -> Result<bool, CoreError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let existing_status: Option<String> = transaction
            .query_row(
                "SELECT status FROM chapter_download_task WHERE task_id = ?1",
                [&chapter.id],
                |row| row.get(0),
            )
            .optional()?;

        let should_start = match existing_status.as_deref() {
            None => {
                let queue_order = next_queue_order(&transaction)?;
                transaction.execute(
                    "INSERT INTO chapter_download_task (
                       task_id, catalog_id, chapter_id, title, status, total_pages, completed_pages,
                       catalog_title, author, queue_order
                     ) VALUES (?1, ?2, ?3, ?4, 'queued', ?5, 0, ?6, ?7, ?8)",
                    params![
                        chapter.id,
                        chapter.catalog_id,
                        chapter.id,
                        chapter.title,
                        chapter.pages.len() as u32,
                        chapter.catalog_title,
                        chapter.author,
                        queue_order,
                    ],
                )?;
                for (index, page) in chapter.pages.iter().enumerate() {
                    transaction.execute(
                        "INSERT INTO chapter_download_page (
                           task_id, page_id, page_index, image_id, status, content_type
                         ) VALUES (?1, ?2, ?3, ?4, 'queued', '')",
                        params![chapter.id, page.id, index as u32 + 1, page.image_id],
                    )?;
                }
                true
            }
            Some(status) => {
                self.validate_saved_manifest(&transaction, chapter)?;
                transaction.execute(
                    "UPDATE chapter_download_task
                     SET catalog_title = ?2, author = ?3, title = ?4 WHERE task_id = ?1",
                    params![
                        chapter.id,
                        chapter.catalog_title,
                        chapter.author,
                        chapter.title
                    ],
                )?;
                let status = parse_status(status)?;
                let task = self.task_from_connection(&transaction, &chapter.id)?;
                let should_start = match status {
                    DownloadStatus::Completed => self
                        .pages_from_connection(&transaction, &chapter.id)?
                        .iter()
                        .any(|page| {
                            !self
                                .page_path(&task, page.page_index, &page.content_type)
                                .is_ok_and(|path| path.exists())
                        }),
                    DownloadStatus::Failed | DownloadStatus::Cancelled | DownloadStatus::Paused => {
                        true
                    }
                    DownloadStatus::Queued | DownloadStatus::Running => false,
                };
                if should_start {
                    for page in self.pages_from_connection(&transaction, &chapter.id)? {
                        let final_path = self.page_path(&task, page.page_index, &page.content_type);
                        let next_status = if final_path.is_ok_and(|path| path.exists()) {
                            DownloadStatus::Completed
                        } else {
                            DownloadStatus::Queued
                        };
                        transaction.execute(
                            "UPDATE chapter_download_page SET status = ?3
                             WHERE task_id = ?1 AND page_id = ?2",
                            params![chapter.id, page.page_id, status_str(next_status)],
                        )?;
                    }
                    let queue_order = next_queue_order(&transaction)?;
                    transaction.execute(
                        "UPDATE chapter_download_task
                         SET status = 'queued', queue_order = ?2 WHERE task_id = ?1",
                        params![chapter.id, queue_order],
                    )?;
                }
                should_start
            }
        };
        recount(&transaction, &chapter.id)?;
        transaction.commit()?;
        Ok(should_start)
    }

    fn validate_saved_manifest(
        &self,
        connection: &Connection,
        chapter: &ReaderChapter,
    ) -> Result<(), CoreError> {
        let pages = self.pages_from_connection(connection, &chapter.id)?;
        let matches = pages.len() == chapter.pages.len()
            && pages.iter().zip(chapter.pages.iter().enumerate()).all(
                |(saved, (index, current))| {
                    saved.page_id == current.id
                        && saved.image_id == current.image_id
                        && usize::try_from(saved.page_index).ok() == Some(index + 1)
                },
            );
        if !matches {
            return Err(CoreError::InvalidData(
                "下载章节清单与已保存清单不一致".into(),
            ));
        }
        Ok(())
    }

    fn mark_interrupted(&self, task_id: &str, status: DownloadStatus) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_page SET status = ?2
             WHERE task_id = ?1 AND status = 'running'",
            params![task_id, status_str(status)],
        )?;
        connection.execute(
            "UPDATE chapter_download_task SET status = ?2 WHERE task_id = ?1",
            params![task_id, status_str(status)],
        )?;
        recount(&connection, task_id)?;
        Ok(())
    }

    fn set_task_status(&self, task_id: &str, status: DownloadStatus) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_task SET status = ?2 WHERE task_id = ?1",
            params![task_id, status_str(status)],
        )?;
        Ok(())
    }

    fn set_page_status(
        &self,
        task_id: &str,
        page_id: &str,
        status: DownloadStatus,
    ) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_page SET status = ?3 WHERE task_id = ?1 AND page_id = ?2",
            params![task_id, page_id, status_str(status)],
        )?;
        Ok(())
    }

    fn set_page_content_type(
        &self,
        task_id: &str,
        page_id: &str,
        content_type: &str,
    ) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_page SET content_type = ?3
             WHERE task_id = ?1 AND page_id = ?2",
            params![task_id, page_id, content_type],
        )?;
        Ok(())
    }

    fn mark_page_completed(&self, task_id: &str, page_id: &str) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE chapter_download_page SET status = 'completed'
             WHERE task_id = ?1 AND page_id = ?2",
            params![task_id, page_id],
        )?;
        recount(&connection, task_id)?;
        Ok(())
    }

    fn emit(
        &self,
        task_id: &str,
        current_page_id: Option<&str>,
        progress: &impl Fn(ChapterDownloadProgress),
    ) -> Result<(), CoreError> {
        let task = self.task(task_id)?;
        let mut event = ChapterDownloadProgress::from(&task);
        event.current_page_id = current_page_id.map(str::to_owned);
        progress(event);
        Ok(())
    }

    fn task(&self, task_id: &str) -> Result<ChapterDownloadTask, CoreError> {
        let connection = self.connection()?;
        self.task_from_connection(&connection, task_id)
    }

    fn task_from_connection(
        &self,
        connection: &Connection,
        task_id: &str,
    ) -> Result<ChapterDownloadTask, CoreError> {
        connection
            .query_row(
                "SELECT task_id, catalog_id, chapter_id, title, status, total_pages, completed_pages
                 FROM chapter_download_task WHERE task_id = ?1",
                [task_id],
                task_from_row,
            )
            .optional()?
            .ok_or_else(|| CoreError::UnknownResource(format!("chapter download {task_id}")))
    }

    fn pages(&self, task_id: &str) -> Result<Vec<PageRecord>, CoreError> {
        let connection = self.connection()?;
        self.pages_from_connection(&connection, task_id)
    }

    fn pages_from_connection(
        &self,
        connection: &Connection,
        task_id: &str,
    ) -> Result<Vec<PageRecord>, CoreError> {
        let mut statement = connection.prepare(
            "SELECT page_id, page_index, image_id, content_type FROM chapter_download_page
             WHERE task_id = ?1 ORDER BY page_index",
        )?;
        let pages = statement
            .query_map([task_id], |row| {
                Ok(PageRecord {
                    page_id: row.get(0)?,
                    page_index: row.get(1)?,
                    image_id: row.get(2)?,
                    content_type: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(pages)
    }

    async fn remove_chapter_files(&self, task: &ChapterDownloadTask) -> Result<(), CoreError> {
        tokio::fs::create_dir_all(&self.download_dir).await?;
        let download_root = tokio::fs::canonicalize(&self.download_dir).await?;
        let chapter_path = self.chapter_path(task);
        match tokio::fs::canonicalize(&chapter_path).await {
            Ok(canonical) => {
                if !canonical.starts_with(&download_root) {
                    return Err(CoreError::InvalidData("下载目录越界".into()));
                }
                tokio::fs::remove_dir_all(&chapter_path).await?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        if let Some(parent) = chapter_path.parent() {
            let _ = tokio::fs::remove_dir(parent).await;
        }
        Ok(())
    }

    fn chapter_path(&self, task: &ChapterDownloadTask) -> PathBuf {
        self.download_dir
            .join(&task.catalog_id)
            .join(&task.chapter_id)
    }

    fn page_path(
        &self,
        task: &ChapterDownloadTask,
        page_index: u32,
        content_type: &str,
    ) -> Result<PathBuf, CoreError> {
        let extension = file_extension(content_type)
            .ok_or_else(|| CoreError::InvalidData("下载页 Content-Type 尚未确定".into()))?;
        Ok(self
            .chapter_path(task)
            .join(format!("{page_index:04}.{extension}")))
    }

    fn connection(&self) -> Result<Connection, CoreError> {
        open_database(&self.database_path)
    }
}

#[derive(Debug)]
struct PageRecord {
    page_id: String,
    page_index: u32,
    image_id: String,
    content_type: String,
}

fn validate_chapter(chapter: &ReaderChapter) -> Result<(), CoreError> {
    if chapter.pages.is_empty() {
        return Err(CoreError::InvalidInput("空章节不能下载".into()));
    }
    validate_component(&chapter.id)?;
    validate_component(&chapter.catalog_id)?;
    for page in &chapter.pages {
        validate_component(&page.id)?;
        validate_component(&page.image_id)?;
    }
    Ok(())
}

pub(crate) fn file_extension(content_type: &str) -> Option<&'static str> {
    match content_type {
        "image/svg+xml" => Some("svg"),
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        _ => None,
    }
}

fn validate_component(value: &str) -> Result<(), CoreError> {
    if value.is_empty()
        || matches!(value, "." | "..")
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
        })
    {
        return Err(CoreError::InvalidId(value.to_owned()));
    }
    Ok(())
}

fn task_from_row(row: &Row<'_>) -> rusqlite::Result<ChapterDownloadTask> {
    let status: String = row.get(4)?;
    Ok(ChapterDownloadTask {
        task_id: row.get(0)?,
        catalog_id: row.get(1)?,
        chapter_id: row.get(2)?,
        title: row.get(3)?,
        status: parse_status_sql(&status)?,
        total_pages: row.get(5)?,
        completed_pages: row.get(6)?,
    })
}

fn next_queue_order(connection: &Connection) -> Result<i64, CoreError> {
    connection
        .query_row(
            "SELECT COALESCE(MAX(queue_order), 0) + 1 FROM chapter_download_task",
            [],
            |row| row.get(0),
        )
        .map_err(Into::into)
}

fn recount(connection: &Connection, task_id: &str) -> Result<(), CoreError> {
    connection.execute(
        "UPDATE chapter_download_task SET completed_pages = (
           SELECT COUNT(*) FROM chapter_download_page
           WHERE task_id = ?1 AND status = 'completed'
         ) WHERE task_id = ?1",
        [task_id],
    )?;
    Ok(())
}

fn recount_all(connection: &Connection) -> Result<(), CoreError> {
    connection.execute(
        "UPDATE chapter_download_task SET completed_pages = (
           SELECT COUNT(*) FROM chapter_download_page
           WHERE chapter_download_page.task_id = chapter_download_task.task_id
             AND chapter_download_page.status = 'completed'
         )",
        [],
    )?;
    Ok(())
}

fn status_str(status: DownloadStatus) -> &'static str {
    match status {
        DownloadStatus::Queued => "queued",
        DownloadStatus::Running => "running",
        DownloadStatus::Completed => "completed",
        DownloadStatus::Cancelled => "cancelled",
        DownloadStatus::Failed => "failed",
        DownloadStatus::Paused => "paused",
    }
}

fn parse_status(value: &str) -> Result<DownloadStatus, CoreError> {
    match value {
        "queued" => Ok(DownloadStatus::Queued),
        "running" => Ok(DownloadStatus::Running),
        "completed" => Ok(DownloadStatus::Completed),
        "cancelled" => Ok(DownloadStatus::Cancelled),
        "failed" => Ok(DownloadStatus::Failed),
        "paused" => Ok(DownloadStatus::Paused),
        _ => Err(CoreError::InvalidData(format!(
            "unknown download status {value}"
        ))),
    }
}

fn parse_status_sql(value: &str) -> rusqlite::Result<DownloadStatus> {
    match value {
        "queued" => Ok(DownloadStatus::Queued),
        "running" => Ok(DownloadStatus::Running),
        "completed" => Ok(DownloadStatus::Completed),
        "cancelled" => Ok(DownloadStatus::Cancelled),
        "failed" => Ok(DownloadStatus::Failed),
        "paused" => Ok(DownloadStatus::Paused),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
