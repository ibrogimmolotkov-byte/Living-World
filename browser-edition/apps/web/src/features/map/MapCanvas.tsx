import { useEffect, useRef } from "react";
import type { GridCoord, WorldMap } from "@living-world/shared-types";
import { GameEngine } from "../../engine/GameEngine";
import { usePlayerStore } from "../../stores/playerStore";
import { useUiStore } from "../../stores/uiStore";
import { useWorldStore } from "../../stores/worldStore";

interface MapCanvasProps {
  onMovePlayer: (target: GridCoord) => void;
  engineRef: React.MutableRefObject<GameEngine | null>;
}

/**
 * Hosts the single PixiJS 8 canvas. Uses separate Zustand subscriptions for
 * world deltas vs player updates so NPC ticks never redraw player pathGraphics
 * and never trigger React re-renders.
 */
export function MapCanvas({ onMovePlayer, engineRef }: MapCanvasProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const engineReadyRef = useRef(false);
  const loadedMapRef = useRef<WorldMap | null>(null);
  const map = useWorldStore((s) => s.map);
  const moveCallbackRef = useRef(onMovePlayer);
  moveCallbackRef.current = onMovePlayer;

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const engine = new GameEngine({
      onTapTile: (coord) => {
        useUiStore.getState().setSelected(null);
        moveCallbackRef.current(coord);
      },
      onSelectPlayer: () => {
        useUiStore.getState().setSelected({ kind: "player" });
      },
      onSelectNpc: (npc) => {
        useUiStore.getState().setSelected({ kind: "npc", npc });
      },
      onSelectObject: (object) => {
        useUiStore.getState().setSelected({ kind: "object", object });
      },
    });

    engineRef.current = engine;
    engineReadyRef.current = false;
    loadedMapRef.current = null;
    let active = true;

    const unsubWorld = useWorldStore.subscribe((ws) => {
      engine.syncWorldOnly(ws.npcs, ws.clock);
    });
    const unsubPlayer = usePlayerStore.subscribe((ps) => {
      engine.syncPlayerOnly(ps.player, ps.activePath);
    });

    void engine.init(host).then(() => {
      if (!active) return;
      engineReadyRef.current = true;
      const ws = useWorldStore.getState();
      const ps = usePlayerStore.getState();
      if (ws.map) {
        // The map may have arrived while Pixi was still initializing.
        // Load the newest object once, after the renderer is ready.
        engine.loadMap(ws.map);
        loadedMapRef.current = ws.map;
      }
      engine.syncState(ps.player, ps.activePath, ws.npcs, ws.clock);
    });

    return () => {
      active = false;
      unsubWorld();
      unsubPlayer();
      engine.destroy();
      engineReadyRef.current = false;
      loadedMapRef.current = null;
      engineRef.current = null;
    };
  }, [engineRef]);

  useEffect(() => {
    if (map && engineRef.current && engineReadyRef.current && loadedMapRef.current !== map) {
      engineRef.current.loadMap(map);
      loadedMapRef.current = map;
      const ws = useWorldStore.getState();
      const ps = usePlayerStore.getState();
      engineRef.current.syncState(ps.player, ps.activePath, ws.npcs, ws.clock);
    }
  }, [map, engineRef]);

  return (
    <div
      ref={hostRef}
      className="game-canvas-host"
      data-testid="game-canvas-host"
    />
  );
}
