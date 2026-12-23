import { create } from "zustand";
import type { GridCoord, PlayerState } from "@living-world/shared-types";

interface PlayerStoreState {
  player: PlayerState | null;
  activePath: GridCoord[];
  setPlayer: (player: PlayerState, path?: GridCoord[]) => void;
  reset: () => void;
}

export const usePlayerStore = create<PlayerStoreState>((set) => ({
  player: null,
  activePath: [],
  setPlayer: (player, path) =>
    set({
      player,
      activePath: path ?? player.path ?? [],
    }),
  reset: () => set({ player: null, activePath: [] }),
}));
