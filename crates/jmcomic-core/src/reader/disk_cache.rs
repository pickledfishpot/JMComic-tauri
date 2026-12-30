use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{CoreError, ImagePayload, storage::open_database};

use super::ReaderCacheUsage;

static NEXT_PART_ID: AtomicU64 = AtomicU64::new(1);

pub struct ReaderDiskCache {
    database_path: PathBuf,
    cache_dir: PathBuf,
    max_bytes: i64,
}

struct CacheRecord {
    byte_size: i64,
    checksum: String,
    content_type: String,
}

impl ReaderDiskCache {
    pub fn new(
        database_path: PathBuf,
        cache_dir: PathBuf,
        max_bytes: i64,
    ) -> Result<Self, CoreError> {
        if max_bytes < 0 || cache_dir.file_name().is_none() {
            return Err(CoreError::InvalidInput("阅读缓存目录或容量无效".into()));
        }
        fs::create_dir_all(&cache_dir)?;
        let cache_dir = cache_dir.canonicalize()?;
        Ok(Self {
            database_path,
            cache_dir,
            max_bytes,
        })
    }

    pub fn get(&self, image_id: &str) -> Result<Option<ImagePayload>, CoreError> {
        validate_image_id(image_id)?;
        self.ensure_cache_root()?;
        let connection = self.connection()?;
        let record = connection
            .query_row(
                "SELECT byte_size, checksum, content_type FROM reader_image_cache WHERE image_id = ?1",
                [image_id],
                |row| {
                    Ok(CacheRecord {
                        byte_size: row.get(0)?,
                        checksum: row.get(1)?,
                        content_type: row.get(2)?,
                    })
                },
            )
            .optional()?;
        let Some(record) = record else {
            return Ok(None);
        };
        let Some(bytes) = self.read_validated(image_id, &record)? else {
            self.invalidate(image_id, &record.content_type)?;
            return Ok(None);
        };
        connection.execute(
            "UPDATE reader_image_cache SET access_order = (
               SELECT COALESCE(MAX(access_order), 0) + 1 FROM reader_image_cache
             ) WHERE image_id = ?1",
            [image_id],
        )?;
        Ok(Some(ImagePayload {
            bytes,
            content_type: record.content_type,
        }))
    }

    pub fn insert(&self, image_id: &str, image: &ImagePayload) -> Result<bool, CoreError> {
        validate_image_id(image_id)?;
        self.ensure_cache_root()?;
        if !matches!(
            image.content_type.as_str(),
            "image/svg+xml" | "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        ) || image.bytes.is_empty()
        {
            return Err(CoreError::InvalidData(
                "阅读磁盘缓存只接受受支持的图片格式".into(),
            ));
        }
        let byte_size = i64::try_from(image.bytes.len())
            .map_err(|_| CoreError::InvalidData("阅读图片过大".into()))?;
        if byte_size > self.max_bytes {
            return Ok(false);
        }

        let final_path = self.file_path_for_type(image_id, &image.content_type);
        let part_path = self.part_path(image_id);
        fs::write(&part_path, &image.bytes)?;
        if let Err(error) = replace_file(&part_path, &final_path) {
            let _ = fs::remove_file(&part_path);
            return Err(error.into());
        }
        let evicted = self.index_and_evict(CacheEntry {
            image_id,
            byte_size,
            checksum: &checksum(&image.bytes),
            content_type: &image.content_type,
        })?;
        for (evicted_id, content_type) in evicted {
            match fs::remove_file(self.file_path_for_type(&evicted_id, &content_type)) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(true)
    }

    pub fn usage(&self) -> Result<ReaderCacheUsage, CoreError> {
        let connection = self.connection()?;
        let (image_count, total_bytes): (i64, i64) = connection.query_row(
            "SELECT COUNT(*), COALESCE(SUM(byte_size), 0) FROM reader_image_cache",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let image_count = u32::try_from(image_count)
            .map_err(|_| CoreError::InvalidData("阅读缓存数量无效".into()))?;
        Ok(ReaderCacheUsage {
            image_count,
            total_bytes,
            max_bytes: self.max_bytes,
        })
    }

    pub fn clear(&self) -> Result<(), CoreError> {
        self.connection()?
            .execute("DELETE FROM reader_image_cache", [])?;
        if self.cache_dir.exists() {
            self.ensure_cache_root()?;
            fs::remove_dir_all(&self.cache_dir)?;
        }
        fs::create_dir_all(&self.cache_dir)?;
        Ok(())
    }

    fn ensure_cache_root(&self) -> Result<(), CoreError> {
        if self.cache_dir.canonicalize()? != self.cache_dir {
            return Err(CoreError::InvalidData("阅读缓存目录已失效".into()));
        }
        Ok(())
    }

    fn read_validated(
        &self,
        image_id: &str,
        record: &CacheRecord,
    ) -> Result<Option<Vec<u8>>, CoreError> {
        let path = self.file_path_for_type(image_id, &record.content_type);
        let canonical = match path.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if !canonical.starts_with(&self.cache_dir) {
            return Ok(None);
        }
        let bytes = match fs::read(canonical) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let valid = i64::try_from(bytes.len()).ok() == Some(record.byte_size)
            && checksum(&bytes) == record.checksum;
        Ok(valid.then_some(bytes))
    }

    fn invalidate(&self, image_id: &str, content_type: &str) -> Result<(), CoreError> {
        self.connection()?.execute(
            "DELETE FROM reader_image_cache WHERE image_id = ?1",
            [image_id],
        )?;
        match fs::remove_file(self.file_path_for_type(image_id, content_type)) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(())
    }

    fn index_and_evict(&self, entry: CacheEntry<'_>) -> Result<Vec<(String, String)>, CoreError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let access_order = next_access_order(&transaction)?;
        transaction.execute(
            "INSERT OR REPLACE INTO reader_image_cache (
               image_id, byte_size, checksum, access_order, content_type
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                entry.image_id,
                entry.byte_size,
                entry.checksum,
                access_order,
                entry.content_type
            ],
        )?;
        let mut evicted = Vec::new();
        loop {
            let total: i64 = transaction.query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM reader_image_cache",
                [],
                |row| row.get(0),
            )?;
            if total <= self.max_bytes {
                break;
            }
            let oldest: (String, String) = transaction.query_row(
                "SELECT image_id, content_type FROM reader_image_cache ORDER BY access_order, image_id LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            transaction.execute(
                "DELETE FROM reader_image_cache WHERE image_id = ?1",
                [&oldest.0],
            )?;
            evicted.push(oldest);
        }
        transaction.commit()?;
        Ok(evicted)
    }

    fn file_path(&self, image_id: &str) -> PathBuf {
        self.cache_dir.join(format!("{image_id}.svg"))
    }

    fn file_path_for_type(&self, image_id: &str, content_type: &str) -> PathBuf {
        if content_type == "image/svg+xml" {
            self.file_path(image_id)
        } else {
            self.cache_dir.join(format!("{image_id}.img"))
        }
    }

    fn part_path(&self, image_id: &str) -> PathBuf {
        let sequence = NEXT_PART_ID.fetch_add(1, Ordering::Relaxed);
        self.cache_dir.join(format!(
            ".{image_id}.{}.{}.part",
            std::process::id(),
            sequence
        ))
    }

    fn connection(&self) -> Result<Connection, CoreError> {
        open_database(&self.database_path)
    }
}

struct CacheEntry<'a> {
    image_id: &'a str,
    byte_size: i64,
    checksum: &'a str,
    content_type: &'a str,
}

fn next_access_order(connection: &Connection) -> Result<i64, CoreError> {
    connection
        .query_row(
            "SELECT COALESCE(MAX(access_order), 0) + 1 FROM reader_image_cache",
            [],
            |row| row.get(0),
        )
        .map_err(Into::into)
}

fn replace_file(part_path: &Path, final_path: &Path) -> std::io::Result<()> {
    match fs::rename(part_path, final_path) {
        Ok(()) => Ok(()),
        Err(_) if final_path.exists() => {
            fs::remove_file(final_path)?;
            fs::rename(part_path, final_path)
        }
        Err(error) => Err(error),
    }
}

fn validate_image_id(image_id: &str) -> Result<(), CoreError> {
    if !(image_id.starts_with("reader-") || image_id.starts_with("jm-"))
        || !image_id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
        })
    {
        return Err(CoreError::InvalidId(image_id.to_owned()));
    }
    Ok(())
}

fn checksum(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn cache(temp: &TempDir, max_bytes: i64) -> ReaderDiskCache {
        ReaderDiskCache::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("reader-cache"),
            max_bytes,
        )
        .unwrap()
    }

    fn image(bytes: &[u8]) -> ImagePayload {
        ImagePayload {
            bytes: bytes.to_vec(),
            content_type: "image/svg+xml".into(),
        }
    }

    #[test]
    fn disk_cache_survives_reopen_and_reports_usage() {
        let temp = TempDir::new().unwrap();
        let initial = cache(&temp, 1024);
        assert!(initial.insert("reader-a", &image(b"abc")).unwrap());

        let reopened = cache(&temp, 1024);
        assert_eq!(reopened.get("reader-a").unwrap(), Some(image(b"abc")));
        let usage = reopened.usage().unwrap();
        assert_eq!(usage.image_count, 1);
        assert_eq!(usage.total_bytes, 3);
        assert_eq!(usage.max_bytes, 1024);
    }

    #[test]
    fn disk_cache_preserves_real_image_content_type_across_reopen() {
        let temp = TempDir::new().unwrap();
        let initial = cache(&temp, 1024);
        let expected = ImagePayload {
            bytes: vec![1, 2, 3],
            content_type: "image/png".into(),
        };
        assert!(
            initial
                .insert("jm-200002-220980-00001.png", &expected)
                .unwrap()
        );

        let reopened = cache(&temp, 1024);
        assert_eq!(
            reopened.get("jm-200002-220980-00001.png").unwrap(),
            Some(expected)
        );
    }

    #[test]
    fn disk_cache_evicts_lru_and_rejects_oversized_images() {
        let temp = TempDir::new().unwrap();
        let cache = cache(&temp, 6);
        cache.insert("reader-a", &image(b"aaa")).unwrap();
        cache.insert("reader-b", &image(b"bbb")).unwrap();
        cache.get("reader-a").unwrap();
        cache.insert("reader-c", &image(b"ccc")).unwrap();

        assert!(cache.get("reader-a").unwrap().is_some());
        assert!(cache.get("reader-b").unwrap().is_none());
        assert!(cache.get("reader-c").unwrap().is_some());
        assert!(!cache.insert("reader-large", &image(b"1234567")).unwrap());
        assert!(!cache.file_path("reader-large").exists());
    }

    #[test]
    fn corrupt_and_missing_files_are_invalidated() {
        let temp = TempDir::new().unwrap();
        let cache = cache(&temp, 1024);
        cache.insert("reader-a", &image(b"abc")).unwrap();
        fs::write(cache.file_path("reader-a"), b"zzz").unwrap();
        assert!(cache.get("reader-a").unwrap().is_none());
        assert_eq!(cache.usage().unwrap().image_count, 0);

        cache.insert("reader-a", &image(b"abc")).unwrap();
        fs::remove_file(cache.file_path("reader-a")).unwrap();
        assert!(cache.get("reader-a").unwrap().is_none());
        assert_eq!(cache.usage().unwrap().image_count, 0);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escapes_are_not_read() {
        let temp = TempDir::new().unwrap();
        let cache = cache(&temp, 1024);
        cache.insert("reader-a", &image(b"abc")).unwrap();
        let outside = temp.path().join("outside.svg");
        fs::write(&outside, b"abc").unwrap();
        fs::remove_file(cache.file_path("reader-a")).unwrap();
        std::os::unix::fs::symlink(&outside, cache.file_path("reader-a")).unwrap();

        assert!(cache.get("reader-a").unwrap().is_none());
        assert_eq!(fs::read(outside).unwrap(), b"abc");
    }

    #[test]
    fn clear_preserves_other_database_and_directory_data() {
        let temp = TempDir::new().unwrap();
        let cache = cache(&temp, 1024);
        cache.insert("reader-a", &image(b"abc")).unwrap();
        cache
            .connection()
            .unwrap()
            .execute(
                "INSERT INTO favorite_catalog VALUES ('catalog', 'Title', 'Author', 'cover', 1)",
                [],
            )
            .unwrap();
        let download = temp.path().join("chapter-downloads/page.svg");
        fs::create_dir_all(download.parent().unwrap()).unwrap();
        fs::write(&download, b"download").unwrap();

        cache.clear().unwrap();

        assert_eq!(cache.usage().unwrap().image_count, 0);
        assert_eq!(cache.cache_dir.read_dir().unwrap().count(), 0);
        assert_eq!(fs::read(download).unwrap(), b"download");
        let favorites: i64 = cache
            .connection()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM favorite_catalog", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(favorites, 1);
    }

    #[test]
    fn cache_ids_cannot_escape_the_cache_directory() {
        let temp = TempDir::new().unwrap();
        let cache = cache(&temp, 1024);

        let error = cache.get("../escape").unwrap_err();
        assert!(matches!(error, CoreError::InvalidId(_)));
    }
}
