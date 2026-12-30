import { useEffect, useRef } from "react";
import {
  getReaderPrefetchPlan,
  prefetchReaderImage,
  type ReaderChapter,
} from "../../platform/reader";

const MAX_PREFETCH_REQUESTS = 2;

export function useReaderPrefetch(
  chapter: ReaderChapter | undefined,
  currentPage: number,
  offline: boolean,
) {
  const generation = useRef(0);
  const requestedChapter = useRef<string | undefined>(undefined);
  const requestedImages = useRef(new Set<string>());

  useEffect(() => {
    if (offline || !chapter?.pages.length) return;
    const chapterId = chapter.id;
    if (requestedChapter.current !== chapterId) {
      requestedChapter.current = chapterId;
      requestedImages.current.clear();
    }
    const requestGeneration = generation.current + 1;
    generation.current = requestGeneration;
    let active = true;

    const run = async () => {
      try {
        const plan = await getReaderPrefetchPlan(
          chapterId,
          chapter.catalogId,
          currentPage,
          requestGeneration,
        );
        if (!active || generation.current !== requestGeneration) return;
        const imageIds = plan.imageIds.filter((imageId) => {
          if (requestedImages.current.has(imageId)) return false;
          requestedImages.current.add(imageId);
          return true;
        });
        let cursor = 0;
        const worker = async () => {
          while (active && generation.current === requestGeneration) {
            const imageId = imageIds[cursor];
            cursor += 1;
            if (!imageId) return;
            try {
              const cached = await prefetchReaderImage(
                chapterId,
                requestGeneration,
                imageId,
              );
              if (!cached) requestedImages.current.delete(imageId);
            } catch {
              requestedImages.current.delete(imageId);
            }
          }
        };
        await Promise.all(
          Array.from(
            { length: Math.min(MAX_PREFETCH_REQUESTS, imageIds.length) },
            () => worker(),
          ),
        );
      } catch {
        // Prefetch is best effort; visible image loading owns reader errors.
      }
    };
    void run();

    return () => {
      active = false;
      if (generation.current === requestGeneration) {
        generation.current += 1;
      }
    };
  }, [chapter, currentPage, offline]);
}
