use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, PoisonError},
};

use jmcomic_core::{
    CoreError, ImagePayload,
    reader::{
        MockReaderTransport, ReaderChapter, ReaderImageCache, ReaderPrefetchPlan, ReaderService,
        mock_reader_image,
    },
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::Semaphore;

use crate::error::CommandError;

pub type PlatformReaderService = ReaderService<MockReaderTransport>;

struct PrefetchGeneration {
    generation: u64,
    image_ids: HashSet<String>,
}

pub struct ReaderManager {
    service: PlatformReaderService,
    cache: ReaderImageCache,
    generations: Mutex<HashMap<String, PrefetchGeneration>>,
    inflight: Mutex<HashSet<String>>,
    prefetch_slots: Semaphore,
}

impl ReaderManager {
    fn new(transport: MockReaderTransport) -> Self {
        Self {
            service: ReaderService::new(transport),
            cache: ReaderImageCache::default(),
            generations: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            prefetch_slots: Semaphore::new(2),
        }
    }

    async fn plan(
        &self,
        chapter_id: &str,
        current_page: u32,
        generation: u64,
    ) -> Result<ReaderPrefetchPlan, CoreError> {
        let mut plan = self
            .service
            .prefetch_plan(chapter_id, current_page, generation)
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
        let _permit = self
            .prefetch_slots
            .acquire()
            .await
            .map_err(|_| CoreError::InvalidData("阅读预取并发槽已关闭".into()))?;
        if !self.is_current(chapter_id, generation, image_id) {
            return Ok(false);
        }
        let image = self.service.image(image_id).await?;
        self.cache.insert(image_id, image);
        Ok(self.is_current(chapter_id, generation, image_id))
    }

    fn image(&self, image_id: &str) -> Result<ImagePayload, CoreError> {
        if let Some(image) = self.cache.get(image_id) {
            return Ok(image);
        }
        let image = mock_reader_image(image_id)
            .ok_or_else(|| CoreError::UnknownResource(format!("image {image_id}")))?;
        self.cache.insert(image_id, image.clone());
        Ok(image)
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

pub fn setup(app: &mut tauri::App) {
    app.manage(ReaderManager::new(MockReaderTransport::default()));
}

pub fn image(app: &AppHandle, image_id: &str) -> Result<ImagePayload, CommandError> {
    app.state::<ReaderManager>()
        .image(image_id)
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reader_chapter(
    id: String,
    state: State<'_, ReaderManager>,
) -> Result<ReaderChapter, CommandError> {
    state.service.chapter(&id).await.map_err(Into::into)
}

#[tauri::command]
pub async fn reader_prefetch_plan(
    chapter_id: String,
    current_page: u32,
    generation: u64,
    state: State<'_, ReaderManager>,
) -> Result<ReaderPrefetchPlan, CommandError> {
    state
        .plan(&chapter_id, current_page, generation)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(generation: u64, image_ids: &[&str]) -> ReaderPrefetchPlan {
        ReaderPrefetchPlan {
            chapter_id: "100002-chapter-001".into(),
            generation,
            image_ids: image_ids.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    #[test]
    fn stale_generations_and_unplanned_images_are_rejected() {
        let manager = ReaderManager::new(MockReaderTransport::default());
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

    #[tokio::test]
    async fn prefetch_populates_cache_and_direct_image_reads_reuse_it() {
        let manager = ReaderManager::new(MockReaderTransport::default());
        let image_id = "reader-100002-chapter-001-page-001";
        assert!(manager.register_generation(&plan(1, &[image_id])));

        assert!(
            manager
                .prefetch("100002-chapter-001", 1, image_id)
                .await
                .unwrap()
        );
        assert!(manager.cache.contains(image_id));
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
    async fn prefetch_slots_limit_concurrent_transport_requests() {
        let manager = ReaderManager::new(MockReaderTransport::with_delay(
            std::time::Duration::from_millis(50),
        ));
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
