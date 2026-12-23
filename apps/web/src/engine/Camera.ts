import type { ScreenPoint } from "./IsometricGrid";

export class Camera {
  public x = 0;
  public y = 0;
  public zoom = 1.0;
  public readonly minZoom: number;
  public readonly maxZoom: number;

  constructor(minZoom = 0.45, maxZoom = 2.4) {
    this.minZoom = minZoom;
    this.maxZoom = maxZoom;
  }

  pan(deltaScreenX: number, deltaScreenY: number): void {
    this.x += deltaScreenX;
    this.y += deltaScreenY;
  }

  setZoom(nextZoom: number, anchorScreenX: number, anchorScreenY: number): void {
    const clamped = Math.max(this.minZoom, Math.min(this.maxZoom, nextZoom));
    if (clamped === this.zoom) return;

    const worldBefore = this.screenToWorld(anchorScreenX, anchorScreenY);
    this.zoom = clamped;
    this.x = anchorScreenX - worldBefore.x * this.zoom;
    this.y = anchorScreenY - worldBefore.y * this.zoom;
  }

  zoomBy(scaleFactor: number, anchorScreenX: number, anchorScreenY: number): void {
    this.setZoom(this.zoom * scaleFactor, anchorScreenX, anchorScreenY);
  }

  centerOn(
    worldScreenX: number,
    worldScreenY: number,
    viewportWidth: number,
    viewportHeight: number
  ): void {
    this.x = viewportWidth / 2 - worldScreenX * this.zoom;
    this.y = viewportHeight / 2 - worldScreenY * this.zoom;
  }

  screenToWorld(screenX: number, screenY: number): ScreenPoint {
    return {
      x: (screenX - this.x) / this.zoom,
      y: (screenY - this.y) / this.zoom,
    };
  }

  worldToScreen(worldX: number, worldY: number): ScreenPoint {
    return {
      x: worldX * this.zoom + this.x,
      y: worldY * this.zoom + this.y,
    };
  }
}
