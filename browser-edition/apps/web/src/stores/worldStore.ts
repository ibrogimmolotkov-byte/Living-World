import { create } from "zustand";
import type {
  NpcState,
  WorldClock,
  WorldMap,
  WorldMetadata,
  WorldState,
} from "@living-world/shared-types";

export type ConnectionStatus = "connected" | "reconnecting" | "offline";

function isSameClockDisplay(
  a: WorldClock | null,
  b: WorldClock
): boolean {
  return (
    a !== null &&
    a.currentDate === b.currentDate &&
    a.currentTime === b.currentTime &&
    a.speed === b.speed &&
    a.paused === b.paused
  );
}

interface WorldStoreState {
  metadata: WorldMetadata | null;
  map: WorldMap | null;
  clock: WorldClock | null;
  npcs: NpcState[];
  revision: number;
  lastSavedAt: string | null;
  connectionStatus: ConnectionStatus;
  setMetadata: (meta: WorldMetadata) => void;
  setMap: (map: WorldMap) => void;
  applySnapshot: (state: WorldState) => void;
  applyDelta: (payload: {
    clock?: WorldClock | null;
    npcs: NpcState[];
    revision: number;
  }) => void;
  setClock: (clock: WorldClock, revision?: number) => void;
  setSaveResult: (revision: number, savedAt: string) => void;
  setConnectionStatus: (status: ConnectionStatus) => void;
  reset: () => void;
}

export const useWorldStore = create<WorldStoreState>((set) => ({
  metadata: null,
  map: null,
  clock: null,
  npcs: [],
  revision: 0,
  lastSavedAt: null,
  connectionStatus: "offline",

  setMetadata: (metadata) => set({ metadata }),
  setMap: (map) => set({ map }),

  applySnapshot: (state) =>
    set({
      clock: state.clock,
      npcs: state.npcs,
      revision: state.revision,
      lastSavedAt: state.lastSavedAt ?? null,
    }),

  applyDelta: ({ clock, npcs, revision }) =>
    set((prev) => {
      if (revision < prev.revision) {
        return prev;
      }
      // Preserve existing clock reference when displayed clock fields haven't changed
      // or when an npc.updated event omits clock.
      const nextClock =
        clock == null
          ? prev.clock
          : isSameClockDisplay(prev.clock, clock)
            ? prev.clock
            : clock;

      if (npcs.length === 0) {
        if (nextClock === prev.clock && revision === prev.revision) {
          return prev;
        }
        return { clock: nextClock, revision };
      }

      const byId = new Map(prev.npcs.map((n) => [n.id, n]));
      for (const updated of npcs) {
        byId.set(updated.id, updated);
      }
      return {
        clock: nextClock,
        npcs: Array.from(byId.values()),
        revision,
      };
    }),

  setClock: (clock, revision) =>
    set((prev) => {
      if (revision !== undefined && revision < prev.revision) {
        return prev;
      }
      return {
        clock: isSameClockDisplay(prev.clock, clock) ? prev.clock : clock,
        revision: revision ?? prev.revision,
      };
    }),

  setSaveResult: (revision, savedAt) =>
    set({
      revision,
      lastSavedAt: savedAt,
    }),

  setConnectionStatus: (connectionStatus) => set({ connectionStatus }),

  reset: () =>
    set({
      metadata: null,
      map: null,
      clock: null,
      npcs: [],
      revision: 0,
      lastSavedAt: null,
      connectionStatus: "offline",
    }),
}));
