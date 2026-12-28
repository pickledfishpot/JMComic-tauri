import { create } from "zustand";

interface UiState {
  navCollapsed: boolean;
  toggleNav: () => void;
}

export const useUiStore = create<UiState>((set) => ({
  navCollapsed: false,
  toggleNav: () => set((state) => ({ navCollapsed: !state.navCollapsed })),
}));
