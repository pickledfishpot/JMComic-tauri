import { invoke } from "@tauri-apps/api/core";
import type { ReaderChapter } from "./generated/ReaderChapter";
import type { ReaderPrefetchPlan } from "./generated/ReaderPrefetchPlan";

export const readerKeys = {
  chapter: (id: string) => ["reader", "chapter", id] as const,
};

export function getReaderChapter(id: string): Promise<ReaderChapter> {
  return invoke<ReaderChapter>("reader_chapter", { id });
}

export function getReaderPrefetchPlan(
  chapterId: string,
  currentPage: number,
  generation: number,
): Promise<ReaderPrefetchPlan> {
  return invoke<ReaderPrefetchPlan>("reader_prefetch_plan", {
    chapterId,
    currentPage,
    generation,
  });
}

export function prefetchReaderImage(
  chapterId: string,
  generation: number,
  imageId: string,
): Promise<boolean> {
  return invoke<boolean>("prefetch_reader_image", {
    chapterId,
    generation,
    imageId,
  });
}

export type { ReaderChapter } from "./generated/ReaderChapter";
export type { ReaderPage } from "./generated/ReaderPage";
export type { ReaderPrefetchPlan } from "./generated/ReaderPrefetchPlan";
