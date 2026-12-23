import { BROWSER_EDITION } from "./browserEdition";
import { ApiHttpError, api } from "./api";
import { usePlayerStore } from "../stores/playerStore";
import { useWorldStore } from "../stores/worldStore";

const ACTIVE_WORLD_KEY = BROWSER_EDITION?"living_world_browser_active_world_id_v1":"living_world_active_world_id";

export const saveService = {
  getSavedWorldId(): string | null {
    try {
      return window.localStorage.getItem(ACTIVE_WORLD_KEY);
    } catch {
      return null;
    }
  },

  setSavedWorldId(worldId: string): void {
    try {
      window.localStorage.setItem(ACTIVE_WORLD_KEY, worldId);
    } catch {
      // Ignore storage quota / private mode restrictions
    }
  },

  clearSavedWorldId(): void {
    try {
      window.localStorage.removeItem(ACTIVE_WORLD_KEY);
    } catch {
      // Ignore
    }
  },

  /**
   * Saves the world with optimistic revision locking.
   * If a 409 Conflict occurs (e.g., server autosave bumped revision moments before click),
   * resyncs authoritative world state and retries once cleanly.
   */
  async saveNow(worldId: string) {
    const rev = useWorldStore.getState().revision;
    try {
      const res = await api.saveWorld(worldId, rev > 0 ? rev : undefined);
      useWorldStore.getState().setSaveResult(res.revision, res.savedAt);
      return res;
    } catch (err) {
      if (err instanceof ApiHttpError && err.status === 409) {
        const freshState = await api.getWorldState(worldId);
        useWorldStore.getState().applySnapshot(freshState);
        usePlayerStore.getState().setPlayer(freshState.player);
        const retryRes = await api.saveWorld(worldId, freshState.revision);
        useWorldStore
          .getState()
          .setSaveResult(retryRes.revision, retryRes.savedAt);
        return retryRes;
      }
      throw err;
    }
  },
};
