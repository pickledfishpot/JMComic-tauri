import { useEffect } from "react";
import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";

const MIN_ZOOM = 50;
const MAX_ZOOM = 200;
const ZOOM_STEP = 25;
const DEFAULT_ZOOM = 100;
export const READER_ZOOM_STORAGE_KEY = "jmcomic-reader-zoom";

type ReaderZoom = number | "fit";

interface ReaderZoomState {
  zoom: ReaderZoom;
  setZoom: (zoom: ReaderZoom) => void;
  zoomIn: () => void;
  zoomOut: () => void;
  resetZoom: () => void;
}

export const useReaderZoom = create<ReaderZoomState>()(
  persist(
    (set) => ({
      zoom: "fit",
      setZoom: (zoom) => set({ zoom: sanitizeZoom(zoom) }),
      zoomIn: () =>
        set((state) => ({
          zoom: clampZoom(numericZoom(state.zoom) + ZOOM_STEP),
        })),
      zoomOut: () =>
        set((state) => ({
          zoom: clampZoom(numericZoom(state.zoom) - ZOOM_STEP),
        })),
      resetZoom: () => set({ zoom: DEFAULT_ZOOM }),
    }),
    {
      name: READER_ZOOM_STORAGE_KEY,
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => ({ zoom: state.zoom }),
      merge: (persisted, current) => {
        const zoom =
          typeof persisted === "object" &&
          persisted !== null &&
          "zoom" in persisted
            ? persisted.zoom
            : undefined;
        return { ...current, zoom: sanitizeZoom(zoom) };
      },
    },
  ),
);

export function useReaderZoomShortcuts(enabled: boolean) {
  const zoomIn = useReaderZoom((state) => state.zoomIn);
  const zoomOut = useReaderZoom((state) => state.zoomOut);
  const resetZoom = useReaderZoom((state) => state.resetZoom);

  useEffect(() => {
    if (!enabled) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      const target = event.target;
      if (
        target instanceof HTMLElement &&
        target.closest("input, textarea, select, [contenteditable='true']")
      ) {
        return;
      }
      if (event.key === "+" || event.key === "=") {
        event.preventDefault();
        zoomIn();
      } else if (event.key === "-") {
        event.preventDefault();
        zoomOut();
      } else if (event.key === "0") {
        event.preventDefault();
        resetZoom();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [enabled, resetZoom, zoomIn, zoomOut]);
}

function numericZoom(zoom: ReaderZoom): number {
  return zoom === "fit" ? DEFAULT_ZOOM : zoom;
}

function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

function sanitizeZoom(zoom: unknown): ReaderZoom {
  if (zoom === "fit") return "fit";
  if (typeof zoom !== "number" || !Number.isFinite(zoom)) return "fit";
  const stepped = Math.round(zoom / ZOOM_STEP) * ZOOM_STEP;
  return clampZoom(stepped);
}
