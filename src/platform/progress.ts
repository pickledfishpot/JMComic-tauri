import { invoke } from "@tauri-apps/api/core";
import type { ReadingProgress } from "./generated/ReadingProgress";
import type { ReadingProgressInput } from "./generated/ReadingProgressInput";

export const readingKeys = {
  current: (chapterId: string) => ["reading", "progress", chapterId] as const,
  recent: ["reading", "recent"] as const,
};

export function getReadingProgress(
  chapterId: string,
): Promise<ReadingProgress | null> {
  return invoke<ReadingProgress | null>("reading_progress", { chapterId });
}

export function saveReadingProgress(
  input: ReadingProgressInput,
): Promise<ReadingProgress> {
  return invoke<ReadingProgress>("save_reading_progress", { input });
}

export function getRecentReading(): Promise<ReadingProgress[]> {
  return invoke<ReadingProgress[]>("recent_reading");
}

export type { ReadingProgress, ReadingProgressInput };
