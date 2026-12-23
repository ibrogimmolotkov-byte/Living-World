import { Texture } from "pixi.js";

/**
 * High-DPI (2x retina) procedural isometric tile texture atlas for Shiganshina District
 * (Attack on Titan 19th-century European aesthetic: warm weathered limestone cobblestones,
 * sandstone plaza flagstones, natural olive-sage European grass, and stone-edged canal water).
 */
export interface TileTextureAtlas {
  cobblestone: Texture[];
  plaza: Texture[];
  grass: Texture[];
  water: Texture[];
  dirt: Texture[];
  wall_base: Texture;
  gate_floor: Texture;
  building_floor: Texture;
}

const SCALE = 2;
const W = 64 * SCALE;
const H = 32 * SCALE;

function seededRand(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

function createDiamondCanvas(drawFn: (ctx: CanvasRenderingContext2D) => void): Texture {
  if (typeof document === "undefined") {
    return Texture.WHITE;
  }
  const canvas = document.createElement("canvas");
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return Texture.WHITE;
  }

  ctx.save();
  ctx.beginPath();
  ctx.moveTo(W / 2, 0);
  ctx.lineTo(W, H / 2);
  ctx.lineTo(W / 2, H);
  ctx.lineTo(0, H / 2);
  ctx.closePath();
  ctx.clip();

  drawFn(ctx);
  ctx.restore();

  return Texture.from(canvas);
}

/** Sun-warmed 19th-century European limestone cobblestones with subtle mortar & warm ochre variation. */
function makeCobblestone(variant: number): Texture {
  const rand = seededRand(101 + variant * 73);
  return createDiamondCanvas((ctx) => {
    // Warm grey-beige mortar bed
    ctx.fillStyle = "#6f695f";
    ctx.fillRect(0, 0, W, H);

    // Subtle sunlit directional wash
    const grad = ctx.createLinearGradient(0, 0, W, H);
    grad.addColorStop(0, "rgba(255, 244, 224, 0.08)");
    grad.addColorStop(1, "rgba(38, 32, 26, 0.12)");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, W, H);

    const stoneTones = ["#a29b8d", "#979082", "#ada596", "#8d8679", "#b3ab9b"];
    // Isometric aligned stone rows (cleaner, architectural, not noisy dots)
    const rows = 6;
    const cols = 6;
    for (let r = -1; r <= rows; r++) {
      for (let c = -1; c <= cols; c++) {
        const u = (c + (r % 2 === 0 ? 0 : 0.48)) / cols;
        const v = r / rows;
        const cx = (u - v) * (W / 2) + W / 2;
        const cy = (u + v) * (H / 2);
        const rx = 8.4 + (rand() - 0.5) * 1.4;
        const ry = 4.1 + (rand() - 0.5) * 0.7;

        ctx.fillStyle = stoneTones[Math.floor(rand() * stoneTones.length)];
        ctx.beginPath();
        ctx.moveTo(cx, cy - ry);
        ctx.lineTo(cx + rx, cy);
        ctx.lineTo(cx, cy + ry);
        ctx.lineTo(cx - rx, cy);
        ctx.closePath();
        ctx.fill();

        // Top-left sunlit bevel
        ctx.strokeStyle = "rgba(250, 243, 230, 0.24)";
        ctx.lineWidth = 1.0;
        ctx.beginPath();
        ctx.moveTo(cx - rx * 0.85, cy);
        ctx.lineTo(cx, cy - ry * 0.85);
        ctx.lineTo(cx + rx * 0.85, cy);
        ctx.stroke();

        // Subtle mortar seam
        ctx.strokeStyle = "rgba(42, 36, 30, 0.32)";
        ctx.lineWidth = 1.1;
        ctx.stroke();
      }
    }
  });
}

/** Dressed sandstone plaza flagstones (Shiganshina central square). */
function makePlaza(variant: number): Texture {
  const rand = seededRand(307 + variant * 59);
  return createDiamondCanvas((ctx) => {
    ctx.fillStyle = "#c8bea9";
    ctx.fillRect(0, 0, W, H);

    const slabs = ["#d4cab5", "#c7bda7", "#ddd4c1", "#bfb49d"];
    const step = 3;
    for (let i = 0; i < step; i++) {
      for (let j = 0; j < step; j++) {
        const u0 = i / step;
        const v0 = j / step;
        const u1 = (i + 1) / step;
        const v1 = (j + 1) / step;
        const pt = (u: number, v: number) => ({
          x: (u - v) * (W / 2) + W / 2,
          y: (u + v) * (H / 2),
        });
        const p0 = pt(u0, v0);
        const p1 = pt(u1, v0);
        const p2 = pt(u1, v1);
        const p3 = pt(u0, v1);

        ctx.fillStyle = slabs[Math.floor(rand() * slabs.length)];
        ctx.beginPath();
        ctx.moveTo(p0.x, p0.y);
        ctx.lineTo(p1.x, p1.y);
        ctx.lineTo(p2.x, p2.y);
        ctx.lineTo(p3.x, p3.y);
        ctx.closePath();
        ctx.fill();

        ctx.strokeStyle = "rgba(72, 62, 48, 0.28)";
        ctx.lineWidth = 1.2;
        ctx.stroke();
      }
    }

    // Subtle warm sunlit sheen
    const sheen = ctx.createLinearGradient(0, 0, W, H);
    sheen.addColorStop(0, "rgba(255, 248, 232, 0.14)");
    sheen.addColorStop(1, "rgba(62, 52, 40, 0.08)");
    ctx.fillStyle = sheen;
    ctx.fillRect(0, 0, W, H);
  });
}

/** Muted natural European meadow grass (Attack on Titan Shiganshina olive-sage greens). */
function makeGrass(variant: number): Texture {
  const rand = seededRand(509 + variant * 83);
  return createDiamondCanvas((ctx) => {
    const grad = ctx.createLinearGradient(0, 0, W, H);
    grad.addColorStop(0, variant % 2 === 0 ? "#7a895c" : "#738356");
    grad.addColorStop(1, variant % 2 === 0 ? "#66764c" : "#5f6f46");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, W, H);

    // Soft organic tonal patches
    for (let i = 0; i < 6; i++) {
      const px = rand() * W;
      const py = rand() * H;
      ctx.fillStyle = rand() > 0.5 ? "rgba(155, 169, 114, 0.18)" : "rgba(62, 74, 42, 0.16)";
      ctx.beginPath();
      ctx.ellipse(px, py, 12 + rand() * 14, 5 + rand() * 6, 0, 0, Math.PI * 2);
      ctx.fill();
    }

    // Fine painterly grass strokes
    for (let i = 0; i < 24; i++) {
      const gx = 10 + rand() * (W - 20);
      const gy = 8 + rand() * (H - 14);
      const lean = (rand() - 0.5) * 4;
      ctx.strokeStyle = rand() > 0.4 ? "rgba(148, 162, 108, 0.55)" : "rgba(64, 78, 44, 0.5)";
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(gx, gy);
      ctx.lineTo(gx + lean, gy - 4.5 - rand() * 3.5);
      ctx.stroke();
    }

    // Occasional subtle warm clover/dandelion flecks
    if (variant === 1) {
      for (let i = 0; i < 3; i++) {
        const fx = 24 + rand() * (W - 48);
        const fy = 14 + rand() * (H - 28);
        ctx.fillStyle = rand() > 0.5 ? "#e6d8a2" : "#ece7d8";
        ctx.beginPath();
        ctx.arc(fx, fy, 1.5, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  });
}

/** Calm canal water with deep slate-teal tones and subtle sunlit ripples. */
function makeWater(variant: number): Texture {
  const rand = seededRand(701 + variant * 41);
  return createDiamondCanvas((ctx) => {
    const grad = ctx.createLinearGradient(0, 0, W, H);
    grad.addColorStop(0, "#4c6d7a");
    grad.addColorStop(0.55, "#3f5f6d");
    grad.addColorStop(1, "#334f5c");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, W, H);

    for (let i = 0; i < 6; i++) {
      const rx = 18 + rand() * (W - 36);
      const ry = 10 + rand() * (H - 20);
      const len = 10 + rand() * 14;
      ctx.strokeStyle = "rgba(210, 228, 232, 0.28)";
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      ctx.moveTo(rx - len / 2, ry);
      ctx.quadraticCurveTo(rx, ry - 2, rx + len / 2, ry);
      ctx.stroke();
    }
  });
}

/** Packed earthy footpath dirt. */
function makeDirt(variant: number): Texture {
  const rand = seededRand(907 + variant * 37);
  return createDiamondCanvas((ctx) => {
    ctx.fillStyle = variant === 0 ? "#a39178" : "#99876e";
    ctx.fillRect(0, 0, W, H);
    for (let i = 0; i < 18; i++) {
      ctx.fillStyle = rand() > 0.5 ? "rgba(74, 60, 44, 0.22)" : "rgba(218, 202, 174, 0.2)";
      ctx.beginPath();
      ctx.ellipse(rand() * W, rand() * H, 4 + rand() * 7, 2 + rand() * 3, 0, 0, Math.PI * 2);
      ctx.fill();
    }
  });
}

/** Heavy dressed masonry base under Wall Maria and district gates. */
function makeStoneFloor(baseHex: string, lineHex: string): Texture {
  return createDiamondCanvas((ctx) => {
    ctx.fillStyle = baseHex;
    ctx.fillRect(0, 0, W, H);
    ctx.strokeStyle = lineHex;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(W * 0.25, H * 0.25);
    ctx.lineTo(W * 0.75, H * 0.75);
    ctx.moveTo(W * 0.75, H * 0.25);
    ctx.lineTo(W * 0.25, H * 0.75);
    ctx.stroke();
  });
}

export function createTileTextureAtlas(): TileTextureAtlas {
  return {
    cobblestone: [makeCobblestone(0), makeCobblestone(1), makeCobblestone(2)],
    plaza: [makePlaza(0), makePlaza(1), makePlaza(2)],
    grass: [makeGrass(0), makeGrass(1), makeGrass(2)],
    water: [makeWater(0), makeWater(1)],
    dirt: [makeDirt(0), makeDirt(1)],
    wall_base: makeStoneFloor("#736e66", "rgba(38, 34, 28, 0.4)"),
    gate_floor: makeStoneFloor("#8e8679", "rgba(44, 38, 32, 0.35)"),
    building_floor: makeStoneFloor("#999081", "rgba(50, 44, 36, 0.26)"),
  };
}

export class ProceduralTextures {
  private atlas: TileTextureAtlas | null = null;

  private ensureAtlas(): TileTextureAtlas {
    if (!this.atlas) {
      this.atlas = createTileTextureAtlas();
    }
    return this.atlas;
  }

  public getTileTexture(surface: string, x: number, y: number): Texture {
    const a = this.ensureAtlas();
    const idx = Math.abs((x * 73856093) ^ (y * 19349663));
    switch (surface) {
      case "cobblestone":
        return a.cobblestone[idx % a.cobblestone.length];
      case "plaza":
        return a.plaza[idx % a.plaza.length];
      case "grass":
        return a.grass[idx % a.grass.length];
      case "water":
        return a.water[idx % a.water.length];
      case "dirt":
        return a.dirt[idx % a.dirt.length];
      case "wall_base":
        return a.wall_base;
      case "gate_floor":
        return a.gate_floor;
      case "building_floor":
        return a.building_floor;
      default:
        return a.cobblestone[idx % a.cobblestone.length];
    }
  }

  public destroy(): void {
    if (!this.atlas) return;
    const all: Texture[] = [
      ...this.atlas.cobblestone,
      ...this.atlas.plaza,
      ...this.atlas.grass,
      ...this.atlas.water,
      ...this.atlas.dirt,
      this.atlas.wall_base,
      this.atlas.gate_floor,
      this.atlas.building_floor,
    ];
    for (const tex of all) {
      if (tex !== Texture.WHITE) {
        tex.destroy(true);
      }
    }
    this.atlas = null;
  }
}
