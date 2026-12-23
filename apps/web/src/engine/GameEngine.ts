import { Application } from "pixi.js";
import type {
  GridCoord,
  MapObject,
  NpcState,
  PlayerState,
  WorldClock,
  WorldMap,
} from "@living-world/shared-types";
import { Camera } from "./Camera";
import { Renderer } from "./Renderer";

export interface GameEngineCallbacks {
  onTapTile: (coord: GridCoord) => void;
  onSelectPlayer: () => void;
  onSelectNpc: (npc: NpcState) => void;
  onSelectObject: (obj: MapObject) => void;
}

interface PointerRecord {
  id: number;
  x: number;
  y: number;
}

/**
 * Unified PixiJS 8 game engine handling canvas lifecycle, iPhone touch gestures
 * (1-finger pan, 2-finger pinch zoom, tap selection), Safari gesturestart guard,
 * and WebGL context loss/restoration.
 */
export class GameEngine {
  private app: Application | null = null;
  public readonly camera = new Camera(0.85, 2.8);
  public readonly renderer = new Renderer();
  private callbacks: GameEngineCallbacks;
  private host: HTMLElement | null = null;

  private latestPlayer: PlayerState | null = null;
  private latestPath: GridCoord[] = [];
  private latestNpcs: NpcState[] = [];
  private latestClock: WorldClock | null = null;
  private mapBounds: { minX: number; maxX: number; minY: number; maxY: number } | null = null;

  // Touch & pointer gesture state
  private activePointers = new Map<number, PointerRecord>();
  private dragMoved = false;
  private lastSingleX = 0;
  private lastSingleY = 0;
  private lastPinchDist = 0;
  private tapStartTime = 0;
  private destroyed = false;
  private presentationPaused = false;
  private listenersBoundTo: HTMLCanvasElement | null = null;

  constructor(callbacks: GameEngineCallbacks) {
    this.callbacks = callbacks;
  }

  async init(host: HTMLElement): Promise<void> {
    this.host = host;
    const app = new Application();
    // Cap devicePixelRatio at 2 for iPhone 14 / 14 Pro Max GPU memory efficiency
    const resolution = Math.min(window.devicePixelRatio || 1, 2);

    await app.init({
      resizeTo: host,
      backgroundColor: 0x5a7751,
      antialias: true,
      autoDensity: true,
      resolution,
      powerPreference: "high-performance",
    });

    if(import.meta.env.MODE!=="test")await this.renderer.preloadAnimeArt();
    if (this.destroyed) {
      app.destroy(true);
      return;
    }

    this.app = app;
    host.innerHTML = "";
    host.appendChild(app.canvas);

    app.stage.addChild(
      this.renderer.worldContainer,
      this.renderer.getAtmosphereOverlay()
    );

    this.bindInputListeners(app.canvas);

    app.ticker.maxFPS = 45;
    app.ticker.add((ticker) => {
      const dt = Math.min(ticker.deltaMS / 1000, 0.1);
      this.renderer.tickFrame(dt);
      this.applyCameraTransform();
      this.renderer.updateAtmosphere(
        this.latestClock,
        app.screen.width,
        app.screen.height
      );
    });
  }

  loadMap(map: WorldMap): void {
    this.renderer.loadMap(map);
    const grid = this.renderer.getGrid();
    const topPt = grid.tileToScreen(0, 0);
    const rightPt = grid.tileToScreen(map.width, 0);
    const bottomPt = grid.tileToScreen(map.width, map.height);
    const leftPt = grid.tileToScreen(0, map.height);
    this.mapBounds = {
      minX: leftPt.x,
      maxX: rightPt.x,
      minY: topPt.y - 120,
      maxY: bottomPt.y + 40,
    };
    const center = grid.tileToScreen(map.width / 2, map.height / 2);
    const w = this.app?.screen.width ?? window.innerWidth;
    const h = this.app?.screen.height ?? window.innerHeight;
    this.camera.zoom = w < 600 ? 1.06 : 1.25;
    this.camera.centerOn(center.x, center.y, w, h);
    this.applyCameraTransform();
  }

  syncState(
    player: PlayerState | null,
    activePath: GridCoord[],
    npcs: NpcState[],
    clock: WorldClock | null
  ): void {
    this.latestPlayer = player;
    this.latestPath = activePath;
    this.latestNpcs = npcs;
    this.latestClock = clock;
    this.renderer.syncPlayer(player, activePath);
    this.renderer.syncNpcs(npcs);
  }

  syncWorldOnly(npcs: NpcState[], clock: WorldClock | null): void {
    this.latestNpcs = npcs;
    this.latestClock = clock;
    this.renderer.syncNpcs(npcs);
  }

  syncPlayerOnly(player: PlayerState | null, activePath: GridCoord[]): void {
    this.latestPlayer = player;
    this.latestPath = activePath;
    this.renderer.syncPlayer(player, activePath);
  }

  centerOnPlayer(): void {
    if (!this.latestPlayer) return;
    const pt = this.renderer
      .getGrid()
      .tileToScreen(this.latestPlayer.position.x, this.latestPlayer.position.y);
    const w = this.app?.screen.width ?? window.innerWidth;
    const h = this.app?.screen.height ?? window.innerHeight;
    this.camera.centerOn(pt.x, pt.y, w, h);
    this.applyCameraTransform();
  }

  /** The cartographic overlay suspends only frame presentation. The server
   * world remains live and state/WebSocket updates continue normally. */
  setPresentationPaused(paused:boolean):void {
    if(this.presentationPaused===paused)return;
    this.presentationPaused=paused;
    if(paused)this.app?.ticker.stop();else this.app?.ticker.start();
  }

  focusOnTile(tileX: number, tileY: number): void {
    const pt = this.renderer.getGrid().tileToScreen(tileX, tileY);
    const w = this.app?.screen.width ?? window.innerWidth;
    const h = this.app?.screen.height ?? window.innerHeight;
    this.camera.centerOn(pt.x, pt.y, w, h);
    this.applyCameraTransform();
  }

  private applyCameraTransform(): void {
    if (this.mapBounds && this.app) {
      const z = this.camera.zoom;
      const vw = this.app.screen.width;
      const vh = this.app.screen.height;
      const padX = vw * 0.25;
      const padY = vh * 0.25;
      const minCamX = vw - this.mapBounds.maxX * z - padX;
      const maxCamX = -this.mapBounds.minX * z + padX;
      const minCamY = vh - this.mapBounds.maxY * z - padY;
      const maxCamY = -this.mapBounds.minY * z + padY;
      if (minCamX <= maxCamX) {
        this.camera.x = Math.max(minCamX, Math.min(maxCamX, this.camera.x));
      }
      if (minCamY <= maxCamY) {
        this.camera.y = Math.max(minCamY, Math.min(maxCamY, this.camera.y));
      }
    }
    this.renderer.worldContainer.position.set(this.camera.x, this.camera.y);
    this.renderer.worldContainer.scale.set(this.camera.zoom, this.camera.zoom);
    const z=this.camera.zoom;
    const w=this.app?.screen.width ?? window.innerWidth;
    const h=this.app?.screen.height ?? window.innerHeight;
    if(z>0&&w>0&&h>0)this.renderer.cullViewport({left:-this.camera.x/z,top:-this.camera.y/z,right:(w-this.camera.x)/z,bottom:(h-this.camera.y)/z});
    this.renderer.setShowNpcLabels(this.camera.zoom >= 1.65);
  }

  private bindInputListeners(canvas: HTMLCanvasElement): void {
    if (this.listenersBoundTo === canvas) return;
    this.unbindInputListeners();
    this.listenersBoundTo = canvas;

    canvas.addEventListener("pointerdown", this.onPointerDown);
    canvas.addEventListener("pointermove", this.onPointerMove);
    canvas.addEventListener("pointerup", this.onPointerUp);
    canvas.addEventListener("pointercancel", this.onPointerUp);
    canvas.addEventListener("wheel", this.onWheel, { passive: false });

    // Safari iOS proprietary pinch-zoom gesture prevention
    canvas.addEventListener("gesturestart", this.onSafariGesture, {
      passive: false,
    });
    canvas.addEventListener("gesturechange", this.onSafariGesture, {
      passive: false,
    });

    // iOS Safari WebGL context eviction & recovery
    canvas.addEventListener("webglcontextlost", this.onWebGLContextLost, false);
    canvas.addEventListener(
      "webglcontextrestored",
      this.onWebGLContextRestored,
      false
    );
  }

  private unbindInputListeners(): void {
    const canvas = this.listenersBoundTo;
    if (!canvas) return;

    canvas.removeEventListener("pointerdown", this.onPointerDown);
    canvas.removeEventListener("pointermove", this.onPointerMove);
    canvas.removeEventListener("pointerup", this.onPointerUp);
    canvas.removeEventListener("pointercancel", this.onPointerUp);
    canvas.removeEventListener("wheel", this.onWheel);
    canvas.removeEventListener("gesturestart", this.onSafariGesture);
    canvas.removeEventListener("gesturechange", this.onSafariGesture);
    canvas.removeEventListener("webglcontextlost", this.onWebGLContextLost);
    canvas.removeEventListener(
      "webglcontextrestored",
      this.onWebGLContextRestored
    );
    this.listenersBoundTo = null;
  }

  private onSafariGesture = (e: Event): void => {
    e.preventDefault();
  };

  private onWebGLContextLost = (e: Event): void => {
    e.preventDefault();
    this.activePointers.clear();
    this.app?.ticker.stop();
  };

  private onWebGLContextRestored = (): void => {
    if (this.destroyed || !this.app) return;
    const map = this.renderer.getMap();
    this.renderer.invalidateCachedOverlays();
    if (map) {
      this.renderer.loadMap(map);
    }
    this.renderer.syncPlayer(this.latestPlayer, this.latestPath);
    this.renderer.syncNpcs(this.latestNpcs);
    this.renderer.updateAtmosphere(
      this.latestClock,
      this.app.screen.width,
      this.app.screen.height
    );
    this.applyCameraTransform();
    if(!this.presentationPaused)this.app.ticker.start();
  };

  private onPointerDown = (e: PointerEvent): void => {
    const canvas = this.app?.canvas;
    if (!canvas) return;
    canvas.setPointerCapture?.(e.pointerId);

    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.activePointers.set(e.pointerId, { id: e.pointerId, x, y });

    if (this.activePointers.size === 1) {
      this.dragMoved = false;
      this.lastSingleX = x;
      this.lastSingleY = y;
      this.tapStartTime = performance.now();
    } else if (this.activePointers.size === 2) {
      this.dragMoved = true;
      const pts = Array.from(this.activePointers.values());
      this.lastPinchDist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y);
    }
  };

  private onPointerMove = (e: PointerEvent): void => {
    const canvas = this.app?.canvas;
    if (!canvas || !this.activePointers.has(e.pointerId)) return;

    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.activePointers.set(e.pointerId, { id: e.pointerId, x, y });

    if (this.activePointers.size === 1) {
      const dx = x - this.lastSingleX;
      const dy = y - this.lastSingleY;
      if (Math.hypot(dx, dy) > 4) {
        this.dragMoved = true;
      }
      this.camera.pan(dx, dy);
      this.lastSingleX = x;
      this.lastSingleY = y;
      this.applyCameraTransform();
    } else if (this.activePointers.size === 2) {
      const pts = Array.from(this.activePointers.values());
      const dist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y);
      const midX = (pts[0].x + pts[1].x) / 2;
      const midY = (pts[0].y + pts[1].y) / 2;
      if (this.lastPinchDist > 0 && dist > 0) {
        this.camera.zoomBy(dist / this.lastPinchDist, midX, midY);
        this.applyCameraTransform();
      }
      this.lastPinchDist = dist;
    }
  };

  private onPointerUp = (e: PointerEvent): void => {
    const canvas = this.app?.canvas;
    if (!canvas) return;
    const rec = this.activePointers.get(e.pointerId);
    this.activePointers.delete(e.pointerId);

    if (this.activePointers.size === 1) {
      const remaining = Array.from(this.activePointers.values())[0];
      this.lastSingleX = remaining.x;
      this.lastSingleY = remaining.y;
      this.lastPinchDist = 0;
      return;
    }

    if (
      rec &&
      !this.dragMoved &&
      performance.now() - this.tapStartTime < 350
    ) {
      this.handleTap(rec.x, rec.y);
    }
  };

  private onWheel = (e: WheelEvent): void => {
    e.preventDefault();
    const canvas = this.app?.canvas;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    this.camera.zoomBy(factor, e.clientX - rect.left, e.clientY - rect.top);
    this.applyCameraTransform();
  };

  /** Resolves a screen tap to Player, NPC, MapObject, or walkable tile movement target. */
  handleTap(screenX: number, screenY: number): void {
    const map = this.renderer.getMap();
    if (!map) return;

    const worldPt = this.camera.screenToWorld(screenX, screenY);
    const tilePt = this.renderer.getGrid().screenToTile(worldPt.x, worldPt.y);

    if (this.latestPlayer) {
      const distPlayer = Math.hypot(
        tilePt.x - this.latestPlayer.position.x,
        tilePt.y - this.latestPlayer.position.y
      );
      if (distPlayer < 0.85) {
        this.callbacks.onSelectPlayer();
        return;
      }
    }

    let closestNpc: NpcState | null = null;
    let bestDist = 0.95;
    for (const npc of this.latestNpcs) {
      const d = Math.hypot(tilePt.x - npc.positionX, tilePt.y - npc.positionY);
      if (d < bestDist) {
        bestDist = d;
        closestNpc = npc;
      }
    }
    if (closestNpc) {
      this.callbacks.onSelectNpc(closestNpc);
      return;
    }

    const gx = Math.round(tilePt.x);
    const gy = Math.round(tilePt.y);
    if (gx < 0 || gy < 0 || gx >= map.width || gy >= map.height) {
      return;
    }

    const hitObj = map.objects.find(
      (o) =>
        gx >= o.x &&
        gx < o.x + o.width &&
        gy >= o.y &&
        gy < o.y + o.height &&
        o.blocksMovement
    );
    if (hitObj) {
      this.callbacks.onSelectObject(hitObj);
      return;
    }

    this.callbacks.onTapTile({ x: gx, y: gy });
  }

  destroy(): void {
    this.destroyed = true;
    this.activePointers.clear();
    this.unbindInputListeners();
    if (this.app) {
      this.renderer.destroy();
      this.app.destroy(true);
      this.app = null;
    }
    if (this.host) {
      this.host.innerHTML = "";
      this.host = null;
    }
  }
}
