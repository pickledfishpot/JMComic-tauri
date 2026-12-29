import { invoke } from "@tauri-apps/api/core";
import type { ReaderChapter } from "./generated/ReaderChapter";

export const readerKeys = {
  chapter: (id: string) => ["reader", "chapter", id] as const,
};

export function getReaderChapter(id: string): Promise<ReaderChapter> {
  return invoke<ReaderChapter>("reader_chapter", { id });
}

export type { ReaderChapter } from "./generated/ReaderChapter";
export type { ReaderPage } from "./generated/ReaderPage";
