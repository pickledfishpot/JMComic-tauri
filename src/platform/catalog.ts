import { invoke } from "@tauri-apps/api/core";
import type { CatalogDetail } from "./generated/CatalogDetail";
import type { CatalogPage } from "./generated/CatalogPage";
import type { CatalogSort } from "./generated/CatalogSort";

export const catalogKeys = {
  search: (query: string, page = 1, sort: CatalogSort = "latest") =>
    ["catalog", "search", query, page, sort] as const,
  detail: (id: string) => ["catalog", "detail", id] as const,
};

export function searchCatalog(
  query: string,
  page = 1,
  sort: CatalogSort = "latest",
): Promise<CatalogPage> {
  return invoke<CatalogPage>("catalog_search", { query, page, sort });
}

export function getCatalogDetail(id: string): Promise<CatalogDetail> {
  return invoke<CatalogDetail>("catalog_detail", { id });
}

export function loadCatalogCover(imageId: string): Promise<boolean> {
  return invoke<boolean>("load_catalog_cover", { imageId });
}

export type { CatalogDetail } from "./generated/CatalogDetail";
export type { CatalogPage } from "./generated/CatalogPage";
export type { CatalogSort } from "./generated/CatalogSort";
export type { CatalogSummary } from "./generated/CatalogSummary";
export type { ChapterSummary } from "./generated/ChapterSummary";
