import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ChapterDownloadProgress } from "./generated/ChapterDownloadProgress";
import type { ChapterDownloadTask } from "./generated/ChapterDownloadTask";

export const CHAPTER_DOWNLOAD_EVENT = "chapter-download-progress";

export const chapterDownloadKeys = {
  snapshot: ["chapter-downloads", "snapshot"] as const,
};

export function getChapterDownloads(): Promise<ChapterDownloadTask[]> {
  return invoke<ChapterDownloadTask[]>("chapter_downloads");
}

export function downloadChapter(
  chapterId: string,
  catalogId?: string,
): Promise<ChapterDownloadTask> {
  return invoke<ChapterDownloadTask>("download_chapter", {
    chapterId,
    catalogId,
  });
}

export function cancelChapterDownload(taskId: string): Promise<void> {
  return invoke<void>("cancel_chapter_download", { taskId });
}

export function pauseChapterDownload(taskId: string): Promise<void> {
  return invoke<void>("pause_chapter_download", { taskId });
}

export function resumeChapterDownload(
  chapterId: string,
  catalogId?: string,
): Promise<ChapterDownloadTask> {
  return invoke<ChapterDownloadTask>("resume_chapter_download", {
    chapterId,
    catalogId,
  });
}

export function deleteChapterDownload(
  taskId: string,
): Promise<ChapterDownloadTask | null> {
  return invoke<ChapterDownloadTask | null>("delete_chapter_download", {
    taskId,
  });
}

export function onChapterDownloadProgress(
  handler: (progress: ChapterDownloadProgress) => void,
): Promise<() => void> {
  return listen<ChapterDownloadProgress>(CHAPTER_DOWNLOAD_EVENT, (event) =>
    handler(event.payload),
  );
}

export type { ChapterDownloadProgress, ChapterDownloadTask };
