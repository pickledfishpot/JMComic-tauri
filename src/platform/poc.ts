import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CatalogItem } from "./generated/CatalogItem";
import type { DownloadProgress } from "./generated/DownloadProgress";
import type { MockOptions } from "./generated/MockOptions";
import type { PocSnapshot } from "./generated/PocSnapshot";

export const DOWNLOAD_EVENT = "poc-download-progress";

export function refreshCatalog(): Promise<CatalogItem> {
  return invoke<CatalogItem>("refresh_catalog");
}

export function getPocSnapshot(): Promise<PocSnapshot> {
  return invoke<PocSnapshot>("poc_snapshot");
}

export function startDownload(
  assetId: string,
  options: MockOptions,
): Promise<string> {
  return invoke<string>("start_download", { assetId, options });
}

export function cancelDownload(taskId: string): Promise<void> {
  return invoke<void>("cancel_download", { taskId });
}

export function onDownloadProgress(
  handler: (progress: DownloadProgress) => void,
): Promise<() => void> {
  return listen<DownloadProgress>(DOWNLOAD_EVENT, (event) =>
    handler(event.payload),
  );
}

export function mockImageUrl(coverId: string): string {
  return `jmimg://localhost/${encodeURIComponent(coverId)}`;
}

export type { CatalogItem, DownloadProgress, MockOptions, PocSnapshot };
