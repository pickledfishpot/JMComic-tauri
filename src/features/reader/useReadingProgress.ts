import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  getReadingProgress,
  readingKeys,
  saveReadingProgress,
} from "../../platform/progress";
import type { ReaderChapter } from "../../platform/reader";

export function useReadingProgress(chapter: ReaderChapter | undefined) {
  const queryClient = useQueryClient();
  const chapterId = chapter?.id ?? "";
  const {
    data: savedProgress,
    error: progressError,
    isLoading,
  } = useQuery({
    queryKey: readingKeys.current(chapterId),
    queryFn: () => getReadingProgress(chapterId),
    enabled: Boolean(chapterId),
  });
  const elements = useRef(new Map<string, HTMLElement>());
  const restoredFor = useRef<string | undefined>(undefined);
  const pendingRestore = useRef<string | undefined>(undefined);
  const latestPage = useRef(1);
  const lastSavedPage = useRef(1);
  const [saveErrorFor, setSaveErrorFor] = useState<string>();
  const [view, setView] = useState<{
    chapterId: string;
    currentPage: number;
    restorePageId?: string;
  }>({ chapterId: "", currentPage: 1 });

  const setPageElement = useCallback(
    (pageId: string, node: HTMLElement | null) => {
      if (node) elements.current.set(pageId, node);
      else elements.current.delete(pageId);
    },
    [],
  );

  const restorePage = useCallback((pageId: string) => {
    const element = elements.current.get(pageId);
    if (!element) return false;
    const image = element.querySelector("img");
    if (image && !image.complete) return false;
    element.scrollIntoView({ block: "start" });
    return true;
  }, []);

  const notifyPageLoaded = useCallback(
    (pageId: string) => {
      if (pendingRestore.current !== pageId) return;
      if (restorePage(pageId)) {
        pendingRestore.current = undefined;
        setView((current) => ({ ...current, restorePageId: undefined }));
      }
    },
    [restorePage],
  );

  useEffect(() => {
    if (!chapter || isLoading || restoredFor.current === chapter.id) return;
    restoredFor.current = chapter.id;
    const pageIndex =
      savedProgress?.chapterId === chapter.id ? savedProgress.pageIndex : 1;
    latestPage.current = pageIndex;
    lastSavedPage.current = pageIndex;
    const page = chapter.pages[pageIndex - 1];
    setView({
      chapterId: chapter.id,
      currentPage: pageIndex,
      restorePageId: pageIndex > 1 ? page?.id : undefined,
    });
    if (pageIndex <= 1) return;

    if (!page) return;
    pendingRestore.current = page.id;
    const timer = window.setTimeout(() => notifyPageLoaded(page.id), 0);
    return () => window.clearTimeout(timer);
  }, [chapter, isLoading, notifyPageLoaded, savedProgress]);

  useEffect(() => {
    if (
      !chapter ||
      isLoading ||
      restoredFor.current !== chapter.id ||
      typeof IntersectionObserver === "undefined"
    ) {
      return;
    }

    const visiblePages = new Map<string, number>();
    let saveTimer: number | undefined;
    const persist = (pageIndex: number) => {
      if (lastSavedPage.current === pageIndex) return;
      lastSavedPage.current = pageIndex;
      void saveReadingProgress({
        chapterId: chapter.id,
        catalogId: chapter.catalogId,
        catalogTitle: chapter.catalogTitle,
        author: chapter.author,
        title: chapter.title,
        pageIndex,
        pageCount: chapter.pages.length,
      })
        .then((progress) => {
          queryClient.setQueryData(readingKeys.current(chapter.id), progress);
          setSaveErrorFor(undefined);
          void queryClient.invalidateQueries({ queryKey: readingKeys.recent });
        })
        .catch(() => setSaveErrorFor(chapter.id));
    };
    const scheduleSave = (pageIndex: number) => {
      latestPage.current = pageIndex;
      setView((current) =>
        current.chapterId === chapter.id && current.currentPage === pageIndex
          ? current
          : { ...current, chapterId: chapter.id, currentPage: pageIndex },
      );
      if (saveTimer !== undefined) window.clearTimeout(saveTimer);
      saveTimer = window.setTimeout(() => persist(pageIndex), 250);
    };
    const observer = new IntersectionObserver(
      (entries) => {
        if (pendingRestore.current) return;
        for (const entry of entries) {
          const element = entry.target as HTMLElement;
          const pageId = element.dataset.pageId;
          const pageIndex = Number(element.dataset.pageIndex);
          if (!pageId || !Number.isInteger(pageIndex)) continue;
          if (entry.isIntersecting) visiblePages.set(pageId, pageIndex);
          else visiblePages.delete(pageId);
        }
        if (visiblePages.size) {
          scheduleSave(Math.min(...visiblePages.values()));
        }
      },
      { rootMargin: "-5% 0px -55% 0px", threshold: 0 },
    );
    for (const element of elements.current.values()) {
      observer.observe(element);
    }

    return () => {
      observer.disconnect();
      if (saveTimer !== undefined) window.clearTimeout(saveTimer);
      persist(latestPage.current);
    };
  }, [chapter, isLoading, queryClient]);

  return {
    setPageElement,
    notifyPageLoaded,
    currentPage: view.chapterId === chapter?.id ? view.currentPage : 1,
    restorePageId:
      view.chapterId === chapter?.id ? view.restorePageId : undefined,
    progressError,
    saveError: saveErrorFor !== undefined && saveErrorFor === chapter?.id,
  };
}
