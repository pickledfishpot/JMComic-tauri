import { invoke } from "@tauri-apps/api/core";
import type { FavoriteInput } from "./generated/FavoriteInput";
import type { FavoriteItem } from "./generated/FavoriteItem";
import type { FavoritePage } from "./generated/FavoritePage";

export const favoriteKeys = {
  all: ["favorites"] as const,
  current: (catalogId: string) => ["favorites", "current", catalogId] as const,
  search: (query: string) => ["favorites", "search", query] as const,
};

export function addFavorite(input: FavoriteInput): Promise<FavoriteItem> {
  return invoke<FavoriteItem>("favorite_add", { input });
}

export function removeFavorite(catalogId: string): Promise<boolean> {
  return invoke<boolean>("favorite_remove", { catalogId });
}

export function getFavorite(catalogId: string): Promise<FavoriteItem | null> {
  return invoke<FavoriteItem | null>("favorite_get", { catalogId });
}

export function searchFavorites(query: string): Promise<FavoritePage> {
  return invoke<FavoritePage>("favorite_search", { query });
}

export type { FavoriteInput, FavoriteItem, FavoritePage };
