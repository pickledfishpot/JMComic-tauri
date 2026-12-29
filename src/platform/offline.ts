import { invoke } from "@tauri-apps/api/core";
import type { OfflineLibraryPage } from "./generated/OfflineLibraryPage";
import type { ReaderChapter } from "./generated/ReaderChapter";

export const offlineKeys = {
  search: (query: string) => ["offline", "search", query] as const,
  chapter: (id: string) => ["offline", "chapter", id] as const,
};

export function searchOffline(query: string): Promise<OfflineLibraryPage> {
  return invoke<OfflineLibraryPage>("offline_search", { query });
}

export function getOfflineChapter(id: string): Promise<ReaderChapter> {
  return invoke<ReaderChapter>("offline_chapter", { id });
}

export type { OfflineChapterSummary } from "./generated/OfflineChapterSummary";
export type { OfflineLibraryPage } from "./generated/OfflineLibraryPage";
