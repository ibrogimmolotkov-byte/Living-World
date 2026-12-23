import { useCallback, useEffect, useRef } from "react";
import type { ClockSpeed, GridCoord } from "@living-world/shared-types";
import { BROWSER_EDITION } from "../../services/browserEdition";
import { ApiHttpError, api } from "../../services/api";
import { saveService } from "../../services/saveService";
import { WorldWebSocketClient } from "../../services/websocket";
import { usePlayerStore } from "../../stores/playerStore";
import { useUiStore } from "../../stores/uiStore";
import { useWorldStore } from "../../stores/worldStore";

export function useWorldSession() {
  const socketRef = useRef<WorldWebSocketClient | null>(null);
  const worldIdRef = useRef<string | null>(null);

  const connectWorld = useCallback(async (worldId: string) => {
    const ui = useUiStore.getState();
    const worldStore = useWorldStore.getState();
    const playerStore = usePlayerStore.getState();

    socketRef.current?.disconnect();
    ui.setSelected(null);
    ui.setMenuOpen(false);
    worldIdRef.current = worldId;
    saveService.setSavedWorldId(worldId);

    ui.setLoading(true, "Загрузка карты района Шиганшина...");

    const [metadata, map, state] = await Promise.all([
      api.getWorld(worldId),
      api.getWorldMap(worldId),
      api.getWorldState(worldId),
    ]);

    worldStore.setMetadata(metadata);
    worldStore.setMap(map);
    worldStore.applySnapshot(state);
    playerStore.setPlayer(state.player);

    const ws = new WorldWebSocketClient(worldId, {
      onStatusChange: (status) => {
        useWorldStore.getState().setConnectionStatus(status);
      },
      onEvent: (event) => {
        switch (event.type) {
          case "world.snapshot":
            useWorldStore.getState().applySnapshot(event.payload);
            usePlayerStore.getState().setPlayer(event.payload.player);
            break;
          case "world.delta":
            useWorldStore.getState().applyDelta({
              clock: event.payload.clock,
              npcs: event.payload.npcs,
              revision: event.payload.revision,
            });
            if (event.payload.player) {
              usePlayerStore.getState().setPlayer(event.payload.player);
            }
            break;
          case "clock.updated":
            useWorldStore
              .getState()
              .setClock(event.payload.clock, event.payload.revision);
            break;
          case "player.moved":
            usePlayerStore.getState().setPlayer(event.payload.player);
            break;
          case "npc.updated":
            useWorldStore.getState().applyDelta({
              clock: useWorldStore.getState().clock,
              npcs: event.payload.npcs,
              revision: event.payload.revision,
            });
            break;
          case "save.completed":
            useWorldStore
              .getState()
              .setSaveResult(event.payload.revision, event.payload.savedAt);
            break;
          case "error":
            useUiStore.getState().showToast(event.payload.message);
            break;
        }
      },
    });

    socketRef.current = ws;
    ws.connect();
    ui.setLoading(false);
    ui.setError(null);
  }, []);

  const loadOrCreateWorld = useCallback(async () => {
    const ui = useUiStore.getState();
    ui.setLoading(true, "Загрузка мира...");
    ui.setError(null);

    try {
      const savedId = saveService.getSavedWorldId();
      if (savedId) {
        try {
          await connectWorld(savedId);
          return;
        } catch {
          saveService.clearSavedWorldId();
        }
      }

      const existing = await api.listWorlds();
      if (existing.length > 0) {
        await connectWorld(existing[0].id);
        return;
      }

      ui.setLoading(true, "Создание района Шиганшина...");
      const created = await api.createWorld({
        name: "Shiganshina District — Pre-Fall",
        playerName: "Странник",
      });
      await connectWorld(created.id);
    } catch (err) {
      if (err instanceof ApiHttpError && err.status === 401) {
        ui.setAuthState(false, true);
        ui.setLoading(false);
        return;
      }
      const msg =
        err instanceof Error ? err.message : "Не удалось подключиться к серверу";
      ui.setError(msg);
      ui.setLoading(false);
    }
  }, [connectWorld]);

  const bootstrap = useCallback(async () => {
    const ui = useUiStore.getState();
    ui.setLoading(true, "Проверка сессии...");
    ui.setError(null);
    if(BROWSER_EDITION){
      ui.setAuthState(false,true);
      ui.setLoading(false);
      return;
    }

    try {
      await api.authMe();
      ui.setAuthState(true, true);
      await loadOrCreateWorld();
    } catch (err) {
      if (err instanceof ApiHttpError && err.status === 401) {
        ui.setAuthState(false, true);
        ui.setLoading(false);
        return;
      }
      const msg =
        err instanceof Error ? err.message : "Не удалось подключиться к серверу";
      ui.setAuthState(false, true);
      ui.setError(msg);
      ui.setLoading(false);
    }
  }, [loadOrCreateWorld]);

  const login = useCallback(
    async (accessCode: string) => {
      await api.authLogin(accessCode);
      useUiStore.getState().setAuthState(true, true);
      await loadOrCreateWorld();
    },
    [loadOrCreateWorld]
  );

  const enterLocalWorld=useCallback(async(worldId?:string)=>{
    const ui=useUiStore.getState();
    ui.setLoading(true,"Запуск локального мира...");
    try {
      await api.authLogin("");
      ui.setAuthState(true,true);
      if(worldId)await connectWorld(worldId);else await loadOrCreateWorld();
    }catch(err){
      ui.setAuthState(false,true);ui.setLoading(false);
      throw err;
    }
  },[connectWorld,loadOrCreateWorld]);

  const logout = useCallback(async () => {
    if(BROWSER_EDITION&&worldIdRef.current){
      try{await saveService.saveNow(worldIdRef.current);}
      catch(err){
        useUiStore.getState().showToast(err instanceof Error?err.message:"Не удалось сохранить мир");
        return;
      }
    }
    socketRef.current?.disconnect();
    worldIdRef.current = null;
    if(!BROWSER_EDITION)saveService.clearSavedWorldId();
    try {
      await api.authLogout();
    } catch {
      // Ignore network errors on logout
    }
    useWorldStore.getState().reset();
    usePlayerStore.getState().reset();
    useUiStore.getState().setMenuOpen(false);
    useUiStore.getState().setSelected(null);
    useUiStore.getState().setAuthState(false, true);
  }, []);

  useEffect(() => {
    void bootstrap();

    const resyncOnResume = () => {
      socketRef.current?.handleVisibilityResume();
      const id = worldIdRef.current;
      if (!id) return;
      void api
        .getWorldState(id)
        .then((fresh) => {
          if (worldIdRef.current !== id) return;
          useWorldStore.getState().applySnapshot(fresh);
          usePlayerStore.getState().setPlayer(fresh.player);
        })
        .catch((err) => {
          if (err instanceof ApiHttpError && err.status === 401) {
            socketRef.current?.disconnect();
            useUiStore.getState().setAuthState(false, true);
          }
        });
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        resyncOnResume();
      }
    };
    const onOnline = () => {
      resyncOnResume();
    };

    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("online", onOnline);

    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("online", onOnline);
      socketRef.current?.disconnect();
    };
  }, [bootstrap]);

  const setSpeed = useCallback(async (speed: ClockSpeed) => {
    const id = worldIdRef.current;
    if (!id) return;
    try {
      const res = await api.updateClock(id, speed);
      useWorldStore.getState().setClock(res.clock, res.revision);
    } catch (err) {
      useUiStore
        .getState()
        .showToast(
          err instanceof Error ? err.message : "Ошибка управления временем"
        );
    }
  }, []);

  const movePlayer = useCallback(async (target: GridCoord) => {
    const id = worldIdRef.current;
    if (!id) return;
    try {
      const res = await api.movePlayer(id, target);
      usePlayerStore.getState().setPlayer(res.player, res.path);
    } catch (err) {
      useUiStore
        .getState()
        .showToast(
          err instanceof Error ? err.message : "Нельзя пройти в эту точку"
        );
    }
  }, []);

  const saveNow = useCallback(async () => {
    const id = worldIdRef.current;
    if (!id) return;
    try {
      const res = await saveService.saveNow(id);
      useUiStore
        .getState()
        .showToast(`Сохранено (ревизия #${res.revision})`);
    } catch (err) {
      useUiStore
        .getState()
        .showToast(err instanceof Error ? err.message : "Ошибка сохранения");
    }
  }, []);

  const createNewWorld = useCallback(async () => {
    const ui = useUiStore.getState();
    ui.setMenuOpen(false);
    ui.setLoading(true, "Создание нового мира Шиганшины...");
    const wasAuthenticated=ui.authenticated;
    try {
      if(BROWSER_EDITION&&!wasAuthenticated){
        await api.authLogin("");
        ui.setAuthState(true,true);
      }else if(BROWSER_EDITION&&worldIdRef.current){
        // Keep the previous save before switching to an independent world.
        await saveService.saveNow(worldIdRef.current);
      }
      const created = await api.createWorld({
        name: "Shiganshina District — Pre-Fall",
        playerName: "Странник",
      });
      await connectWorld(created.id);
      ui.showToast("Создан новый мир");
    } catch (err) {
      if(BROWSER_EDITION&&!wasAuthenticated)ui.setAuthState(false,true);
      ui.setLoading(false);
      ui.showToast(
        err instanceof Error ? err.message : "Не удалось создать мир"
      );
      if(BROWSER_EDITION&&!wasAuthenticated)throw err;
    }
  }, [connectWorld]);

  return {
    bootstrap,
    login,
    enterLocalWorld,
    logout,
    setSpeed,
    movePlayer,
    saveNow,
    createNewWorld,
  };
}
