export interface ScreenPoint {
  x: number;
  y: number;
}

export interface TilePoint {
  x: number;
  y: number;
}

/**
 * Isometric 2:1 projection utilities (tile <-> world-screen space).
 * Configurable tileWidth and tileHeight allow resizing without rewriting the engine.
 */
export class IsometricGrid {
  public readonly tileWidth: number;
  public readonly tileHeight: number;

  constructor(tileWidth = 64, tileHeight = 32) {
    this.tileWidth = tileWidth;
    this.tileHeight = tileHeight;
  }

  /** Converts isometric tile coordinates (x, y) to world-screen pixel coordinates (center of tile). */
  tileToScreen(tileX: number, tileY: number): ScreenPoint {
    const halfW = this.tileWidth / 2;
    const halfH = this.tileHeight / 2;
    return {
      x: (tileX - tileY) * halfW,
      y: (tileX + tileY) * halfH,
    };
  }

  /** Exact inverse of tileToScreen: converts world-screen pixel coordinates to continuous tile coordinates. */
  screenToTile(screenX: number, screenY: number): TilePoint {
    const halfW = this.tileWidth / 2;
    const halfH = this.tileHeight / 2;
    const x = (screenX / halfW + screenY / halfH) / 2;
    const y = (screenY / halfH - screenX / halfW) / 2;
    return { x, y };
  }

  /** Converts world-screen coordinates to integer tile coordinates. */
  screenToGridTile(screenX: number, screenY: number): TilePoint {
    const pt = this.screenToTile(screenX, screenY);
    return {
      x: Math.round(pt.x),
      y: Math.round(pt.y),
    };
  }

  /** Painter's algorithm depth key for sorting objects and characters in isometric space. */
  depthKey(tileX: number, tileY: number, bias = 0): number {
    return (tileX + tileY) * 100 + bias;
  }
}
