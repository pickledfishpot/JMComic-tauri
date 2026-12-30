use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use jmcomic_core::{
    CoreError, ImagePayload,
    reader::{
        ReaderCacheUsage, ReaderChapter, ReaderDiskCache, ReaderImageCache, ReaderPrefetchPlan,
        ReaderService, mock_reader_image,
    },
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::Semaphore;

use crate::{
    catalog::PlatformCatalogService,
    error::CommandError,
    transport::{PlatformReaderTransport, reader_transport},
};

pub type PlatformReaderService = ReaderService<PlatformReaderTransport>;
const DISK_CACHE_MAX_BYTES: i64 = 256 * 1024 * 1024;

struct PrefetchGeneration {
    generation: u64,
    image_ids: HashSet<String>,
}

pub struct ReaderManager {
    service: PlatformReaderService,
    mock_images: bool,
    cache: ReaderImageCache,
    disk: Arc<ReaderDiskCache>,
    disk_operations: Arc<Mutex<()>>,
    cache_epoch: Arc<AtomicU64>,
    generations: Mutex<HashMap<String, PrefetchGeneration>>,
    inflight: Mutex<HashSet<String>>,
    prefetch_slots: Semaphore,
}

impl ReaderManager {
    fn new(
        transport: PlatformReaderTransport,
        database_path: PathBuf,
        cache_dir: PathBuf,
    ) -> Result<Self, CoreError> {
        let mock_images = transport.is_mock();
        Ok(Self {
            service: ReaderService::new(transport),
            mock_images,
            cache: ReaderImageCache::default(),
            disk: Arc::new(ReaderDiskCache::new(
                database_path,
                cache_dir,
                DISK_CACHE_MAX_BYTES,
            )?),
            disk_operations: Arc::new(Mutex::new(())),
            cache_epoch: Arc::new(AtomicU64::new(0)),
            generations: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            prefetch_slots: Semaphore::new(2),
        })
    }

    async fn plan_with_catalog(
        &self,
        chapter_id: &str,
        catalog_id: Option<&str>,
        current_page: u32,
        generation: u64,
    ) -> Result<ReaderPrefetchPlan, CoreError> {
        let mut plan = self
            .service
            .prefetch_plan_with_catalog(chapter_id, catalog_id, current_page, generation)
            .await?;
        if !self.register_generation(&plan) {
            plan.image_ids.clear();
        }
        Ok(plan)
    }

    fn register_generation(&self, plan: &ReaderPrefetchPlan) -> bool {
        let mut generations = self
            .generations
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if generations
            .get(&plan.chapter_id)
            .is_some_and(|current| current.generation >= plan.generation)
        {
            return false;
        }
        generations.insert(
            plan.chapter_id.clone(),
            PrefetchGeneration {
                generation: plan.generation,
                image_ids: plan.image_ids.iter().cloned().collect(),
            },
        );
        true
    }

    fn is_current(&self, chapter_id: &str, generation: u64, image_id: &str) -> bool {
        self.generations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(chapter_id)
            .is_some_and(|current| {
                current.generation == generation && current.image_ids.contains(image_id)
            })
    }

    async fn prefetch(
        &self,
        chapter_id: &str,
        generation: u64,
        image_id: &str,
    ) -> Result<bool, CoreError> {
        if !self.is_current(chapter_id, generation, image_id) {
            return Ok(false);
        }
        if self.cache.contains(image_id) {
            return Ok(true);
        }
        let cache_epoch = self.cache_epoch.load(Ordering::SeqCst);
        {
            let mut inflight = self.inflight.lock().unwrap_or_else(PoisonError::into_inner);
            if !inflight.insert(image_id.to_owned()) {
                return Ok(false);
            }
        }
        let _guard = InflightGuard {
            image_id,
            inflight: &self.inflight,
        };
        if let Some(image) = self.disk_get(image_id, cache_epoch).await? {
            if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
                self.cache.insert(image_id, image);
            }
            return Ok(self.is_current(chapter_id, generation, image_id));
        }

        let permit = self
            .prefetch_slots
            .acquire()
            .await
            .map_err(|_| CoreError::InvalidData("阅读预取并发槽已关闭".into()))?;
        if !self.is_current(chapter_id, generation, image_id)
            || self.cache_epoch.load(Ordering::SeqCst) != cache_epoch
        {
            return Ok(false);
        }
        let image = self.service.image(image_id).await?;
        drop(permit);
        self.disk_insert(image_id, &image, cache_epoch).await?;
        if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
            self.cache.insert(image_id, image);
        }
        Ok(self.is_current(chapter_id, generation, image_id))
    }

    async fn load_visible(&self, image_id: &str) -> Result<bool, CoreError> {
        if self.cache.contains(image_id) {
            return Ok(true);
        }
        let cache_epoch = self.cache_epoch.load(Ordering::SeqCst);
        if let Some(image) = self.disk_get(image_id, cache_epoch).await? {
            if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
                self.cache.insert(image_id, image);
            }
            return Ok(true);
        }

        let permit = self
            .prefetch_slots
            .acquire()
            .await
            .map_err(|_| CoreError::InvalidData("阅读预取并发槽已关闭".into()))?;
        if self.cache_epoch.load(Ordering::SeqCst) != cache_epoch {
            return Ok(false);
        }
        let image = self.service.image(image_id).await?;
        drop(permit);
        self.disk_insert(image_id, &image, cache_epoch).await?;
        if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
            self.cache.insert(image_id, image);
        }
        Ok(self.cache_epoch.load(Ordering::SeqCst) == cache_epoch)
    }

    pub(crate) async fn load_cover(
        &self,
        image_id: &str,
        catalog: &PlatformCatalogService,
    ) -> Result<bool, CoreError> {
        if self.cache.contains(image_id) {
            return Ok(true);
        }
        let cache_epoch = self.cache_epoch.load(Ordering::SeqCst);
        if let Some(image) = self.disk_get(image_id, cache_epoch).await? {
            if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
                self.cache.insert(image_id, image);
            }
            return Ok(true);
        }

        let permit = self
            .prefetch_slots
            .acquire()
            .await
            .map_err(|_| CoreError::InvalidData("封面加载并发槽已关闭".into()))?;
        if self.cache_epoch.load(Ordering::SeqCst) != cache_epoch {
            return Ok(false);
        }
        let image = catalog.cover(image_id).await?;
        drop(permit);
        self.disk_insert(image_id, &image, cache_epoch).await?;
        if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
            self.cache.insert(image_id, image);
        }
        Ok(self.cache_epoch.load(Ordering::SeqCst) == cache_epoch)
    }

    fn image(&self, image_id: &str) -> Result<ImagePayload, CoreError> {
        if let Some(image) = self.cache.get(image_id) {
            return Ok(image);
        }
        let cache_epoch = self.cache_epoch.load(Ordering::SeqCst);
        if let Some(image) = self.disk_get_sync(image_id, cache_epoch)? {
            if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
                self.cache.insert(image_id, image.clone());
            }
            return Ok(image);
        }
        if !self.mock_images {
            return Err(CoreError::Transport("阅读图片尚未异步加载".into()));
        }
        let image = mock_reader_image(image_id)
            .ok_or_else(|| CoreError::UnknownResource(format!("image {image_id}")))?;
        self.disk_insert_sync(image_id, &image, cache_epoch)?;
        if self.cache_epoch.load(Ordering::SeqCst) == cache_epoch {
            self.cache.insert(image_id, image.clone());
        }
        Ok(image)
    }

    async fn cache_usage(&self) -> Result<ReaderCacheUsage, CoreError> {
        let disk = Arc::clone(&self.disk);
        let operations = Arc::clone(&self.disk_operations);
        spawn_cache_task(move || {
            let _guard = lock(&operations);
            disk.usage()
        })
        .await
    }

    async fn clear_cached_images(&self) -> Result<ReaderCacheUsage, CoreError> {
        self.cache_epoch.fetch_add(1, Ordering::SeqCst);
        self.generations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.cache.clear();
        let disk = Arc::clone(&self.disk);
        let operations = Arc::clone(&self.disk_operations);
        spawn_cache_task(move || {
            let _guard = lock(&operations);
            disk.clear()?;
            disk.usage()
        })
        .await
    }

    async fn disk_get(
        &self,
        image_id: &str,
        cache_epoch: u64,
    ) -> Result<Option<ImagePayload>, CoreError> {
        let disk = Arc::clone(&self.disk);
        let operations = Arc::clone(&self.disk_operations);
        let epoch = Arc::clone(&self.cache_epoch);
        let image_id = image_id.to_owned();
        spawn_cache_task(move || {
            let _guard = lock(&operations);
            if epoch.load(Ordering::SeqCst) != cache_epoch {
                return Ok(None);
            }
            disk.get(&image_id)
        })
        .await
    }

    fn disk_get_sync(
        &self,
        image_id: &str,
        cache_epoch: u64,
    ) -> Result<Option<ImagePayload>, CoreError> {
        let _guard = lock(&self.disk_operations);
        if self.cache_epoch.load(Ordering::SeqCst) != cache_epoch {
            return Ok(None);
        }
        self.disk.get(image_id)
    }

    async fn disk_insert(
        &self,
        image_id: &str,
        image: &ImagePayload,
        cache_epoch: u64,
    ) -> Result<bool, CoreError> {
        let disk = Arc::clone(&self.disk);
        let operations = Arc::clone(&self.disk_operations);
        let epoch = Arc::clone(&self.cache_epoch);
        let image_id = image_id.to_owned();
        let image = image.clone();
        spawn_cache_task(move || {
            let _guard = lock(&operations);
            if epoch.load(Ordering::SeqCst) != cache_epoch {
                return Ok(false);
            }
            disk.insert(&image_id, &image)
        })
        .await
    }

    fn disk_insert_sync(
        &self,
        image_id: &str,
        image: &ImagePayload,
        cache_epoch: u64,
    ) -> Result<bool, CoreError> {
        let _guard = lock(&self.disk_operations);
        if self.cache_epoch.load(Ordering::SeqCst) != cache_epoch {
            return Ok(false);
        }
        self.disk.insert(image_id, image)
    }
}

struct InflightGuard<'a> {
    image_id: &'a str,
    inflight: &'a Mutex<HashSet<String>>,
}

impl Drop for InflightGuard<'_> {
    fn drop(&mut self) {
        self.inflight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(self.image_id);
    }
}

fn lock(mutex: &Mutex<()>) -> MutexGuard<'_, ()> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn spawn_cache_task<T>(
    task: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
) -> Result<T, CoreError>
where
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|_| CoreError::Transport("阅读缓存任务已中断".into()))?
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let database_path = app.path().app_data_dir()?.join("poc.sqlite");
    let cache_dir = app.path().app_cache_dir()?.join("reader-images");
    app.manage(ReaderManager::new(
        reader_transport(Duration::ZERO)?,
        database_path,
        cache_dir,
    )?);
    Ok(())
}

pub fn image(app: &AppHandle, image_id: &str) -> Result<ImagePayload, CommandError> {
    app.state::<ReaderManager>()
        .image(image_id)
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reader_chapter(
    id: String,
    catalog_id: Option<String>,
    state: State<'_, ReaderManager>,
) -> Result<ReaderChapter, CommandError> {
    state
        .service
        .chapter_with_catalog(&id, catalog_id.as_deref())
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reader_prefetch_plan(
    chapter_id: String,
    catalog_id: Option<String>,
    current_page: u32,
    generation: u64,
    state: State<'_, ReaderManager>,
) -> Result<ReaderPrefetchPlan, CommandError> {
    state
        .plan_with_catalog(&chapter_id, catalog_id.as_deref(), current_page, generation)
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn prefetch_reader_image(
    chapter_id: String,
    generation: u64,
    image_id: String,
    state: State<'_, ReaderManager>,
) -> Result<bool, CommandError> {
    state
        .prefetch(&chapter_id, generation, &image_id)
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn load_reader_image(
    image_id: String,
    state: State<'_, ReaderManager>,
) -> Result<bool, CommandError> {
    state.load_visible(&image_id).await.map_err(Into::into)
}

#[tauri::command]
pub async fn reader_cache_usage(
    state: State<'_, ReaderManager>,
) -> Result<ReaderCacheUsage, CommandError> {
    state.cache_usage().await.map_err(Into::into)
}

#[tauri::command]
pub async fn clear_reader_cache(
    state: State<'_, ReaderManager>,
) -> Result<ReaderCacheUsage, CommandError> {
    state.clear_cached_images().await.map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use jmcomic_core::reader::MockReaderTransport;

    use super::*;

    fn manager(temp: &TempDir, transport: MockReaderTransport) -> ReaderManager {
        ReaderManager::new(
            PlatformReaderTransport::Mock(transport),
            temp.path().join("poc.sqlite"),
            temp.path().join("reader-cache"),
        )
        .unwrap()
    }

    fn plan(generation: u64, image_ids: &[&str]) -> ReaderPrefetchPlan {
        ReaderPrefetchPlan {
            chapter_id: "100002-chapter-001".into(),
            generation,
            image_ids: image_ids.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    #[test]
    fn stale_generations_and_unplanned_images_are_rejected() {
        let temp = TempDir::new().unwrap();
        let manager = manager(&temp, MockReaderTransport::default());
        let first = plan(1, &["reader-100002-chapter-001-page-001"]);
        assert!(manager.register_generation(&first));
        assert!(!manager.register_generation(&first));
        assert!(manager.is_current(
            "100002-chapter-001",
            1,
            "reader-100002-chapter-001-page-001"
        ));

        let second = plan(2, &["reader-100002-chapter-001-page-002"]);
        assert!(manager.register_generation(&second));
        assert!(!manager.register_generation(&first));
        assert!(!manager.is_current(
            "100002-chapter-001",
            1,
            "reader-100002-chapter-001-page-001"
        ));
        assert!(!manager.is_current(
            "100002-chapter-001",
            2,
            "reader-100002-chapter-001-page-003"
        ));
    }

    #[test]
    fn http_protocol_miss_does_not_fall_back_to_mock_images() {
        let temp = TempDir::new().unwrap();
        let transport = jmcomic_core::reader::HttpReaderTransport::new(
            "http://127.0.0.1:1/api",
            Duration::from_millis(1),
        )
        .unwrap();
        let manager = ReaderManager::new(
            PlatformReaderTransport::Http(transport),
            temp.path().join("poc.sqlite"),
            temp.path().join("reader-cache"),
        )
        .unwrap();

        let error = manager
            .image("reader-100002-chapter-001-page-001")
            .unwrap_err();
        assert!(matches!(error, CoreError::Transport(_)));
    }

    #[tokio::test]
    async fn prefetch_populates_disk_and_memory_for_direct_image_reads() {
        let temp = TempDir::new().unwrap();
        let manager = manager(&temp, MockReaderTransport::default());
        let image_id = "reader-100002-chapter-001-page-001";
        assert!(manager.register_generation(&plan(1, &[image_id])));

        assert!(
            manager
                .prefetch("100002-chapter-001", 1, image_id)
                .await
                .unwrap()
        );
        assert!(manager.cache.contains(image_id));
        assert_eq!(manager.disk.usage().unwrap().image_count, 1);
        assert!(
            manager
                .prefetch("100002-chapter-001", 1, image_id)
                .await
                .unwrap()
        );
        assert!(
            !manager
                .prefetch("100002-chapter-001", 2, image_id)
                .await
                .unwrap()
        );

        let direct = manager.image(image_id).unwrap();
        assert_eq!(direct, manager.cache.get(image_id).unwrap());
    }

    #[tokio::test]
    async fn clear_invalidates_memory_disk_and_pending_generations() {
        let temp = TempDir::new().unwrap();
        let manager = manager(&temp, MockReaderTransport::default());
        let image_id = "reader-100002-chapter-001-page-001";
        assert!(manager.register_generation(&plan(1, &[image_id])));
        manager
            .prefetch("100002-chapter-001", 1, image_id)
            .await
            .unwrap();

        let usage = manager.clear_cached_images().await.unwrap();

        assert_eq!(usage.image_count, 0);
        assert_eq!(usage.total_bytes, 0);
        assert!(!manager.cache.contains(image_id));
        assert!(manager.disk.get(image_id).unwrap().is_none());
        assert!(!manager.is_current("100002-chapter-001", 1, image_id));
    }

    #[tokio::test]
    async fn clear_prevents_delayed_transport_from_repopulating_cache() {
        let temp = TempDir::new().unwrap();
        let manager = manager(
            &temp,
            MockReaderTransport::with_delay(std::time::Duration::from_millis(50)),
        );
        let image_id = "reader-100002-chapter-001-page-001";
        assert!(manager.register_generation(&plan(1, &[image_id])));

        let (prefetched, cleared) =
            tokio::join!(manager.prefetch("100002-chapter-001", 1, image_id), async {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                manager.clear_cached_images().await
            });

        assert!(!prefetched.unwrap());
        assert_eq!(cleared.unwrap().image_count, 0);
        assert!(!manager.cache.contains(image_id));
        assert_eq!(manager.disk.usage().unwrap().image_count, 0);
    }

    #[tokio::test]
    async fn prefetch_slots_limit_concurrent_transport_requests() {
        let temp = TempDir::new().unwrap();
        let manager = manager(
            &temp,
            MockReaderTransport::with_delay(std::time::Duration::from_millis(50)),
        );
        let image_ids = [
            "reader-100002-chapter-001-page-001",
            "reader-100002-chapter-001-page-002",
            "reader-100002-chapter-001-page-003",
        ];
        assert!(manager.register_generation(&plan(1, &image_ids)));

        let started = std::time::Instant::now();
        let results = tokio::join!(
            manager.prefetch("100002-chapter-001", 1, image_ids[0]),
            manager.prefetch("100002-chapter-001", 1, image_ids[1]),
            manager.prefetch("100002-chapter-001", 1, image_ids[2]),
        );
        assert!(results.0.unwrap());
        assert!(results.1.unwrap());
        assert!(results.2.unwrap());
        assert!(started.elapsed() >= std::time::Duration::from_millis(90));
    }
}
