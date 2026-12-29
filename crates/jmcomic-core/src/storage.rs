use std::{fs, path::Path};

use rusqlite::Connection;

use crate::CoreError;

const SCHEMA_VERSION: u32 = 2;

pub(crate) fn open_database(path: &Path) -> Result<Connection, CoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchema(version));
    }

    if version < SCHEMA_VERSION {
        let transaction = connection.transaction()?;
        transaction.execute_batch(
            "CREATE TABLE IF NOT EXISTS catalog_item (
               id TEXT PRIMARY KEY,
               title TEXT NOT NULL,
               cover_id TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS download_task (
               task_id TEXT PRIMARY KEY,
               asset_id TEXT NOT NULL,
               status TEXT NOT NULL,
               file_path TEXT
             );
             CREATE TABLE IF NOT EXISTS chapter_download_task (
               task_id TEXT PRIMARY KEY,
               catalog_id TEXT NOT NULL,
               chapter_id TEXT NOT NULL UNIQUE,
               title TEXT NOT NULL,
               status TEXT NOT NULL,
               total_pages INTEGER NOT NULL,
               completed_pages INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS chapter_download_page (
               task_id TEXT NOT NULL,
               page_id TEXT NOT NULL,
               page_index INTEGER NOT NULL,
               image_id TEXT NOT NULL,
               status TEXT NOT NULL,
               PRIMARY KEY (task_id, page_id),
               FOREIGN KEY (task_id) REFERENCES chapter_download_task(task_id) ON DELETE CASCADE
             );",
        )?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        transaction.commit()?;
    }

    Ok(connection)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn schema_v1_is_upgraded_without_losing_poc_data() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE catalog_item (
                   id TEXT PRIMARY KEY,
                   title TEXT NOT NULL,
                   cover_id TEXT NOT NULL
                 );
                 INSERT INTO catalog_item VALUES ('mock-item', 'Mock item', 'mock-cover');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();

        let version: u32 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let title: String = connection
            .query_row(
                "SELECT title FROM catalog_item WHERE id = 'mock-item'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(title, "Mock item");
    }
}
