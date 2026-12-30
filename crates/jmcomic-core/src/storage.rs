use std::{fs, path::Path, time::Duration};

use rusqlite::Connection;

use crate::CoreError;

const SCHEMA_VERSION: u32 = 9;

pub(crate) fn open_database(path: &Path) -> Result<Connection, CoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(5))?;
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
               completed_pages INTEGER NOT NULL,
               catalog_title TEXT NOT NULL DEFAULT '',
               author TEXT NOT NULL DEFAULT '',
               queue_order INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS chapter_download_page (
               task_id TEXT NOT NULL,
               page_id TEXT NOT NULL,
               page_index INTEGER NOT NULL,
               image_id TEXT NOT NULL,
               status TEXT NOT NULL,
               content_type TEXT NOT NULL DEFAULT 'image/svg+xml',
               PRIMARY KEY (task_id, page_id),
               FOREIGN KEY (task_id) REFERENCES chapter_download_task(task_id) ON DELETE CASCADE
             );
             CREATE TABLE IF NOT EXISTS reading_progress (
               chapter_id TEXT PRIMARY KEY,
               catalog_id TEXT NOT NULL,
               catalog_title TEXT NOT NULL,
               author TEXT NOT NULL,
               title TEXT NOT NULL,
               page_index INTEGER NOT NULL,
               page_count INTEGER NOT NULL,
               updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS favorite_catalog (
               catalog_id TEXT PRIMARY KEY,
               catalog_title TEXT NOT NULL,
               author TEXT NOT NULL,
               cover_id TEXT NOT NULL,
               created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS reader_image_cache (
               image_id TEXT PRIMARY KEY,
               byte_size INTEGER NOT NULL,
               checksum TEXT NOT NULL,
               access_order INTEGER NOT NULL,
               content_type TEXT NOT NULL DEFAULT 'image/svg+xml'
             );",
        )?;
        if version == 2 {
            transaction.execute_batch(
                "ALTER TABLE chapter_download_task
                   ADD COLUMN catalog_title TEXT NOT NULL DEFAULT '';
                 ALTER TABLE chapter_download_task
                   ADD COLUMN author TEXT NOT NULL DEFAULT '';",
            )?;
        }
        if (2..6).contains(&version) {
            transaction.execute_batch(
                "ALTER TABLE chapter_download_task
                   ADD COLUMN queue_order INTEGER NOT NULL DEFAULT 0;
                 UPDATE chapter_download_task SET queue_order = rowid;",
            )?;
        }
        if version == 7 {
            transaction.execute_batch(
                "ALTER TABLE reader_image_cache
                   ADD COLUMN content_type TEXT NOT NULL DEFAULT 'image/svg+xml';",
            )?;
        }
        if version == 8 {
            transaction.execute_batch(
                "ALTER TABLE chapter_download_page
                   ADD COLUMN content_type TEXT NOT NULL DEFAULT 'image/svg+xml';",
            )?;
        }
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
        let busy_timeout: i64 = connection
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .unwrap();
        assert_eq!(busy_timeout, 5000);
    }

    #[test]
    fn schema_v2_adds_offline_metadata_columns() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE chapter_download_task (
                   task_id TEXT PRIMARY KEY,
                   catalog_id TEXT NOT NULL,
                   chapter_id TEXT NOT NULL UNIQUE,
                   title TEXT NOT NULL,
                   status TEXT NOT NULL,
                   total_pages INTEGER NOT NULL,
                   completed_pages INTEGER NOT NULL
                 );
                 INSERT INTO chapter_download_task VALUES (
                   '100002-chapter-001', '100002', '100002-chapter-001',
                   'Typed commands', 'completed', 1, 1
                 );
                 PRAGMA user_version = 2;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();

        let (catalog_title, author, queue_order): (String, String, i64) = connection
            .query_row(
                "SELECT catalog_title, author, queue_order FROM chapter_download_task WHERE task_id = '100002-chapter-001'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(catalog_title, "");
        assert_eq!(author, "");
        assert!(queue_order > 0);
    }

    #[test]
    fn schema_v5_preserves_download_queue_order() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE chapter_download_task (
                   task_id TEXT PRIMARY KEY,
                   catalog_id TEXT NOT NULL,
                   chapter_id TEXT NOT NULL UNIQUE,
                   title TEXT NOT NULL,
                   status TEXT NOT NULL,
                   total_pages INTEGER NOT NULL,
                   completed_pages INTEGER NOT NULL,
                   catalog_title TEXT NOT NULL DEFAULT '',
                   author TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO chapter_download_task VALUES (
                   'chapter-b', 'catalog', 'chapter-b', 'B', 'queued', 1, 0, 'Catalog', 'Author'
                 );
                 INSERT INTO chapter_download_task VALUES (
                   'chapter-a', 'catalog', 'chapter-a', 'A', 'queued', 1, 0, 'Catalog', 'Author'
                 );
                 PRAGMA user_version = 5;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();

        let version: u32 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let queue_order: Vec<(String, i64)> = connection
            .prepare("SELECT task_id, queue_order FROM chapter_download_task ORDER BY queue_order")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(queue_order[0].0, "chapter-b");
        assert_eq!(queue_order[1].0, "chapter-a");
        assert!(queue_order[0].1 < queue_order[1].1);
    }

    #[test]
    fn schema_v6_preserves_queue_and_adds_reader_cache_index() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE chapter_download_task (
                   task_id TEXT PRIMARY KEY,
                   catalog_id TEXT NOT NULL,
                   chapter_id TEXT NOT NULL UNIQUE,
                   title TEXT NOT NULL,
                   status TEXT NOT NULL,
                   total_pages INTEGER NOT NULL,
                   completed_pages INTEGER NOT NULL,
                   catalog_title TEXT NOT NULL DEFAULT '',
                   author TEXT NOT NULL DEFAULT '',
                   queue_order INTEGER NOT NULL DEFAULT 0
                 );
                 INSERT INTO chapter_download_task VALUES (
                   'chapter-a', 'catalog', 'chapter-a', 'A', 'queued', 1, 0,
                   'Catalog', 'Author', 42
                 );
                 PRAGMA user_version = 6;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();

        let version: u32 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let queue_order: i64 = connection
            .query_row(
                "SELECT queue_order FROM chapter_download_task WHERE task_id = 'chapter-a'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let cache_tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'reader_image_cache'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(queue_order, 42);
        assert_eq!(cache_tables, 1);
    }

    #[test]
    fn schema_v7_preserves_reader_cache_and_adds_content_type() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE reader_image_cache (
                   image_id TEXT PRIMARY KEY,
                   byte_size INTEGER NOT NULL,
                   checksum TEXT NOT NULL,
                   access_order INTEGER NOT NULL
                 );
                 INSERT INTO reader_image_cache VALUES ('reader-a', 3, 'checksum', 7);
                 PRAGMA user_version = 7;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();
        let version: u32 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let content_type: String = connection
            .query_row(
                "SELECT content_type FROM reader_image_cache WHERE image_id = 'reader-a'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(content_type, "image/svg+xml");
    }

    #[test]
    fn schema_v8_preserves_download_pages_and_adds_content_type() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("poc.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE chapter_download_page (
                   task_id TEXT NOT NULL,
                   page_id TEXT NOT NULL,
                   page_index INTEGER NOT NULL,
                   image_id TEXT NOT NULL,
                   status TEXT NOT NULL,
                   PRIMARY KEY (task_id, page_id)
                 );
                 INSERT INTO chapter_download_page VALUES (
                   'chapter-a', 'chapter-a-page-001', 1, 'reader-a', 'completed'
                 );
                 PRAGMA user_version = 8;",
            )
            .unwrap();
        drop(connection);

        let connection = open_database(&path).unwrap();
        let version: u32 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let content_type: String = connection
            .query_row(
                "SELECT content_type FROM chapter_download_page WHERE task_id = 'chapter-a'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(content_type, "image/svg+xml");
    }
}
