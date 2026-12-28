import { invoke } from "@tauri-apps/api/core";
import type { CatalogPage } from "./generated/CatalogPage";

export const catalogKeys = {
  search: (query: string) => ["catalog", "search", query] as const,
};

export function searchCatalog(query: string): Promise<CatalogPage> {
  return invoke<CatalogPage>("catalog_search", { query });
}

export type { CatalogPage } from "./generated/CatalogPage";
export type { CatalogSummary } from "./generated/CatalogSummary";
