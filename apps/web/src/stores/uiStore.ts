import { create } from "zustand";
import type { MapObject, NpcState } from "@living-world/shared-types";

export type SelectedEntity =
  | { kind: "player" }
  | { kind: "npc"; npc: NpcState }
  | { kind: "object"; object: MapObject }
  | null;

interface UiStoreState {
  authChecked: boolean;
  authenticated: boolean;
  loading: boolean;
  loadingMessage: string;
  errorMessage: string | null;
  toastMessage: string | null;
  menuOpen: boolean;
  selected: SelectedEntity;
  setAuthState: (authenticated: boolean, authChecked?: boolean) => void;
  setLoading: (loading: boolean, message?: string) => void;
  setError: (errorMessage: string | null) => void;
  showToast: (message: string) => void;
  setMenuOpen: (open: boolean) => void;
  setSelected: (selected: SelectedEntity) => void;
}

let toastTimer: ReturnType<typeof setTimeout> | null = null;

export const useUiStore = create<UiStoreState>((set) => ({
  authChecked: false,
  authenticated: false,
  loading: true,
  loadingMessage: "Проверка сессии...",
  errorMessage: null,
  toastMessage: null,
  menuOpen: false,
  selected: null,

  setAuthState: (authenticated, authChecked = true) =>
    set({ authenticated, authChecked }),

  setLoading: (loading, message) =>
    set((prev) => ({
      loading,
      loadingMessage: message ?? prev.loadingMessage,
    })),

  setError: (errorMessage) => set({ errorMessage }),

  showToast: (message) => {
    if (toastTimer) clearTimeout(toastTimer);
    set({ toastMessage: message });
    toastTimer = setTimeout(() => {
      set({ toastMessage: null });
    }, 2600);
  },

  setMenuOpen: (menuOpen) => set({ menuOpen }),
  setSelected: (selected) => set({ selected }),
}));
