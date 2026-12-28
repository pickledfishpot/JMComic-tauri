use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    CoreError,
    model::{
        CatalogItem, DownloadProgress, DownloadRecord, DownloadStatus, ImagePayload, MockOptions,
        PocSnapshot,
    },
    transport::{MockTransport, Transport},
};

pub struct PocCore<T: Transport> {
    connection: Connection,
    transport: T,
}

impl PocCore<MockTransport> {
    pub fn open_mock(database_path: &Path) -> Result<Self, CoreError> {
        Self::with_transport(database_path, MockTransport::default())
    }

    pub fn set_mock_options(&mut self, options: MockOptions) {
        self.transport.set_options(options);
    }
}

impl<T: Transport> PocCore<T> {
    pub fn with_transport(database_path: &Path, transport: T) -> Result<Self, CoreError> {
        if let Some(parent) = database_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let connection = Connection::open(database_path)?;
        let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > 1 {
            return Err(CoreError::UnsupportedSchema(version));
        }

        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS catalog_item (
               id TEXT PRIMARY KEY,
               title TEXT NOT NULL,
               cover_id TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS download_task (
               task_id TEXT PRIMARY KEY,
               asset_id TEXT NOT NULL,
               status TEXT NOT NULL,
               file_path TEXT
             );",
        )?;
        if version == 0 {
            connection.pragma_update(None, "user_version", 1)?;
        }

        Ok(Self {
            connection,
            transport,
        })
    }

    pub fn refresh_catalog(&self) -> Result<CatalogItem, CoreError> {
        let response = self.transport.get("/catalog/mock")?;
        let item: CatalogItem = serde_json::from_slice(&response.body)?;

        self.connection.execute(
            "INSERT INTO catalog_item (id, title, cover_id)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, cover_id = excluded.cover_id",
            params![item.id, item.title, item.cover_id],
        )?;

        Ok(item)
    }

    pub fn image(&self, cover_id: &str) -> Result<ImagePayload, CoreError> {
        validate_id(cover_id)?;
        let response = self.transport.get(&format!("/images/{cover_id}"))?;

        Ok(ImagePayload {
            bytes: response.body,
            content_type: "image/svg+xml",
        })
    }

    pub fn snapshot(&self) -> Result<PocSnapshot, CoreError> {
        let mut catalog_statement = self
            .connection
            .prepare("SELECT id, title, cover_id FROM catalog_item ORDER BY id")?;
        let catalog = catalog_statement
            .query_map([], |row| {
                Ok(CatalogItem {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    cover_id: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut download_statement = self.connection.prepare(
            "SELECT task_id, asset_id, status, file_path FROM download_task ORDER BY task_id",
        )?;
        let downloads = download_statement
            .query_map([], |row| {
                let status: String = row.get(2)?;
                Ok(DownloadRecord {
                    task_id: row.get(0)?,
                    asset_id: row.get(1)?,
                    status: parse_status(&status)?,
                    file_path: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(PocSnapshot { catalog, downloads })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn download(
        &self,
        task_id: &str,
        asset_id: &str,
        output_dir: &Path,
        mut progress: impl FnMut(DownloadProgress),
        should_cancel: impl Fn() -> bool,
    ) -> Result<DownloadRecord, CoreError> {
        validate_id(task_id)?;
        validate_id(asset_id)?;
        fs::create_dir_all(output_dir)?;

        self.save_status(task_id, asset_id, DownloadStatus::Queued, None)?;
        progress(make_progress(
            task_id,
            asset_id,
            DownloadStatus::Queued,
            0,
            0,
        ));

        let result =
            self.download_inner(task_id, asset_id, output_dir, &mut progress, &should_cancel);

        match result {
            Ok((file_path, total_bytes)) => {
                let file_path = file_path.to_string_lossy().into_owned();
                self.save_status(
                    task_id,
                    asset_id,
                    DownloadStatus::Completed,
                    Some(&file_path),
                )?;
                progress(make_progress(
                    task_id,
                    asset_id,
                    DownloadStatus::Completed,
                    total_bytes,
                    total_bytes,
                ));
                self.download_record(task_id)
            }
            Err(error) => {
                let status = if matches!(error, CoreError::Cancelled) {
                    DownloadStatus::Cancelled
                } else {
                    DownloadStatus::Failed
                };
                self.save_status(task_id, asset_id, status, None)?;
                progress(make_progress(task_id, asset_id, status, 0, 0));
                Err(error)
            }
        }
    }

    fn download_inner(
        &self,
        task_id: &str,
        asset_id: &str,
        output_dir: &Path,
        progress: &mut impl FnMut(DownloadProgress),
        should_cancel: &impl Fn() -> bool,
    ) -> Result<(PathBuf, u32), CoreError> {
        self.save_status(task_id, asset_id, DownloadStatus::Running, None)?;
        progress(make_progress(
            task_id,
            asset_id,
            DownloadStatus::Running,
            0,
            0,
        ));

        if should_cancel() {
            return Err(CoreError::Cancelled);
        }

        let response = self.transport.get(&format!("/download/{asset_id}"))?;
        let total_bytes = u32::try_from(response.body.len())
            .map_err(|_| CoreError::InvalidData("mock file is too large".into()))?;
        let part_path = output_dir.join(format!("{asset_id}.part"));
        let final_path = output_dir.join(format!("{asset_id}.txt"));
        let mut file = fs::File::create(&part_path)?;
        let chunk_size = (response.body.len() / 4).max(1);
        let mut downloaded_bytes = 0_u32;

        for chunk in response.body.chunks(chunk_size) {
            if should_cancel() {
                return Err(CoreError::Cancelled);
            }

            file.write_all(chunk)?;
            downloaded_bytes += u32::try_from(chunk.len())
                .map_err(|_| CoreError::InvalidData("invalid chunk size".into()))?;
            progress(make_progress(
                task_id,
                asset_id,
                DownloadStatus::Running,
                downloaded_bytes,
                total_bytes,
            ));
            std::thread::sleep(self.transport.chunk_delay());
        }

        file.sync_all()?;
        drop(file);
        fs::rename(part_path, &final_path)?;
        Ok((final_path, total_bytes))
    }

    fn save_status(
        &self,
        task_id: &str,
        asset_id: &str,
        status: DownloadStatus,
        file_path: Option<&str>,
    ) -> Result<(), CoreError> {
        self.connection.execute(
            "INSERT INTO download_task (task_id, asset_id, status, file_path)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(task_id) DO UPDATE SET
               status = excluded.status,
               file_path = excluded.file_path",
            params![task_id, asset_id, status.as_str(), file_path],
        )?;
        Ok(())
    }

    fn download_record(&self, task_id: &str) -> Result<DownloadRecord, CoreError> {
        self.connection
            .query_row(
                "SELECT task_id, asset_id, status, file_path FROM download_task WHERE task_id = ?1",
                [task_id],
                |row| {
                    let status: String = row.get(2)?;
                    Ok(DownloadRecord {
                        task_id: row.get(0)?,
                        asset_id: row.get(1)?,
                        status: parse_status(&status)?,
                        file_path: row.get(3)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| CoreError::InvalidData(format!("missing download task {task_id}")))
    }
}

fn validate_id(value: &str) -> Result<(), CoreError> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(CoreError::InvalidId(value.to_owned()));
    }
    Ok(())
}

fn make_progress(
    task_id: &str,
    asset_id: &str,
    status: DownloadStatus,
    downloaded_bytes: u32,
    total_bytes: u32,
) -> DownloadProgress {
    DownloadProgress {
        task_id: task_id.to_owned(),
        asset_id: asset_id.to_owned(),
        status,
        downloaded_bytes,
        total_bytes,
    }
}

impl DownloadStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

fn parse_status(value: &str) -> Result<DownloadStatus, rusqlite::Error> {
    match value {
        "queued" => Ok(DownloadStatus::Queued),
        "running" => Ok(DownloadStatus::Running),
        "completed" => Ok(DownloadStatus::Completed),
        "cancelled" => Ok(DownloadStatus::Cancelled),
        "failed" => Ok(DownloadStatus::Failed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
