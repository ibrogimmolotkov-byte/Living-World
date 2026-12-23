import { Container, Graphics, Sprite, Texture } from "pixi.js";
import type { WorldMap } from "@living-world/shared-types";
type TileSurface = WorldMap["tiles"][number]["surface"];
import { IsometricGrid } from "./IsometricGrid";

export interface TerrainBuildOptions {
  /** Pixel supersampling per logical world pixel (1.0 for 64x64 full map, 2.0 for close-up inspection). */
  density?: number;
  /** Logical chunk width/height in world-screen pixels. */
  chunkSize?: number;
  /** Whether to also populate depth-sorted bushes, rocks, tall grass, barrels, and bollards into objectLayer. */
  populateProps?: boolean;
}

interface SurfaceWeights {
  grass: number;
  dirt: number;
  cobble: number;
  plaza: number;
  water: number;
  stone: number; // wall_base / gate_floor
}

// Fast deterministic 2D integer hash -> [0, 1)
function hash2(ix: number, iy: number, seed = 0): number {
  let h = (ix * 374761393 + iy * 668265263 + seed * 1442695041) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

function smoothstep(t: number): number {
  return t * t * (3 - 2 * t);
}

// Continuous 2D value noise in [0, 1]
function valueNoise(x: number, y: number, seed = 0): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = smoothstep(x - ix);
  const fy = smoothstep(y - iy);
  const a = hash2(ix, iy, seed);
  const b = hash2(ix + 1, iy, seed);
  const c = hash2(ix, iy + 1, seed);
  const d = hash2(ix + 1, iy + 1, seed);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}

// 3-octave fBM in [0, 1]
function fbm(x: number, y: number, seed = 0): number {
  return (
    valueNoise(x, y, seed) * 0.56 +
    valueNoise(x * 2.03 + 11.7, y * 2.03 + 5.3, seed + 17) * 0.29 +
    valueNoise(x * 4.11 + 23.1, y * 4.11 + 19.4, seed + 31) * 0.15
  );
}

function clampByte(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : v | 0;
}

function rgbStr(r: number, g: number, b: number, a = 1): string {
  return a >= 0.999
    ? `rgb(${clampByte(r)},${clampByte(g)},${clampByte(b)})`
    : `rgba(${clampByte(r)},${clampByte(g)},${clampByte(b)},${a.toFixed(3)})`;
}

/**
 * Multi-layer, world-space procedural terrain & environment renderer for Shiganshina District.
 *
 * Replaces repeating diamond tiles with chunked high-DPI GPU textures using:
 * 1. Continuous domain-warped surface blending (zero rectangular/diamond seams between grass, dirt, cobbles, plaza).
 * 2. Painterly European grass & soil (varied olive/meadow greens, exposed loam patches, blades, clovers, wildflowers).
 * 3. Authentic 19th-century irregular European cobblestone streets (varied stone sizes, bevels, mossy mortar, wheel ruts).
 * 4. Weathered Shiganshina ashlar flagstone plazas (zero checkerboard, varied slabs, cracks, worn footpaths, stone curbs).
 * 5. Environmental details: rainwater puddles with sky reflections, bushes, rock clusters, tall grass tufts, urban props.
 */
export class TerrainLayer {
  private readonly grid: IsometricGrid;
  private textures: Texture[] = [];

  constructor(grid: IsometricGrid) {
    this.grid = grid;
  }

  public destroy(): void {
    for (const tex of this.textures) {
      try {
        tex.destroy(true);
      } catch {
        // ignore
      }
    }
    this.textures = [];
  }

  /**
   * Builds the chunked world-space terrain into `groundContainer` and optionally populates
   * depth-sorted environmental props (shrubs, rocks, tall grass, barrels, bollards) into `objectLayer`.
   */
  public build(
    map: WorldMap,
    groundContainer: Container,
    objectLayer?: Container,
    options: TerrainBuildOptions = {}
  ): void {
    this.destroy();

    const width = map.width;
    const height = map.height;
    const density = options.density ?? (width <= 28 ? 2.0 : 1.5);
    const chunkSize = options.chunkSize ?? (width <= 20 ? 384 : 512);
    const populateProps = options.populateProps ?? true;

    // Build fast 2D surface lookup table
    const surfaceGrid: TileSurface[] = new Array(width * height).fill("grass");
    for (const t of map.tiles) {
      if (t.x >= 0 && t.x < width && t.y >= 0 && t.y < height) {
        surfaceGrid[t.y * width + t.x] = t.surface;
      }
    }

    // Build solid/occupied lookup so props never spawn inside buildings or walls
    const occupied = new Uint8Array(width * height);
    for (const obj of map.objects) {
      for (let oy = obj.y; oy < obj.y + obj.height; oy++) {
        for (let ox = obj.x; ox < obj.x + obj.width; ox++) {
          if (ox >= 0 && ox < width && oy >= 0 && oy < height) {
            occupied[oy * width + ox] = 1;
          }
        }
      }
    }

    const getSurfaceAt = (ix: number, iy: number): TileSurface => {
      if (ix < 0 || ix >= width || iy < 0 || iy >= height) {
        if (iy <= 1 && ix >= -2 && ix <= width + 1) return "wall_base";
        return "grass";
      }
      return surfaceGrid[iy * width + ix];
    };

    // Continuous organic surface weights at fractional tile coordinate (tx, ty)
    const sampleWeights = (tx: number, ty: number): SurfaceWeights => {
      // Domain-warp tile lookup with fBM so surface boundaries are curved & organic
      const warpX = (fbm(tx * 0.95 + 3.1, ty * 0.95 + 7.4, 11) - 0.5) * 0.34;
      const warpY = (fbm(tx * 0.95 + 19.2, ty * 0.95 + 13.7, 29) - 0.5) * 0.34;
      const wx = tx + warpX;
      const wy = ty + warpY;

      const ix = Math.floor(wx);
      const iy = Math.floor(wy);
      const fx = smoothstep(wx - ix);
      const fy = smoothstep(wy - iy);

      const w00 = (1 - fx) * (1 - fy);
      const w10 = fx * (1 - fy);
      const w01 = (1 - fx) * fy;
      const w11 = fx * fy;

      const weights: SurfaceWeights = {
        grass: 0,
        dirt: 0,
        cobble: 0,
        plaza: 0,
        water: 0,
        stone: 0,
      };

      const add = (surf: TileSurface, w: number) => {
        if (surf === "grass") weights.grass += w;
        else if (surf === "dirt") weights.dirt += w;
        else if (surf === "cobblestone") weights.cobble += w;
        else if (surf === "plaza") weights.plaza += w;
        else if (surf === "water") weights.water += w;
        else weights.stone += w; // wall_base, gate_floor
      };

      add(getSurfaceAt(ix, iy), w00);
      add(getSurfaceAt(ix + 1, iy), w10);
      add(getSurfaceAt(ix, iy + 1), w01);
      add(getSurfaceAt(ix + 1, iy + 1), w11);

      return weights;
    };

    // Guard for headless jsdom test environment (no Canvas2D)
    const probeCanvas = document.createElement("canvas");
    probeCanvas.width = 4;
    probeCanvas.height = 4;
    const probeCtx = probeCanvas.getContext("2d");
    if (!probeCtx) {
      return;
    }

    // Extend organic meadow countryside beyond playable bounds so no empty solid-color margins ever appear
    const outerPad = width <= 20 ? 7.5 : 6.5;
    const corners = [
      this.grid.tileToScreen(-outerPad, -outerPad),
      this.grid.tileToScreen(width - 1 + outerPad, -outerPad),
      this.grid.tileToScreen(-outerPad, height - 1 + outerPad),
      this.grid.tileToScreen(width - 1 + outerPad, height - 1 + outerPad),
    ];
    const minSX = Math.floor(Math.min(...corners.map((c) => c.x)));
    const maxSX = Math.ceil(Math.max(...corners.map((c) => c.x)));
    const minSY = Math.floor(Math.min(...corners.map((c) => c.y)));
    const maxSY = Math.ceil(Math.max(...corners.map((c) => c.y)));

    // Pre-select deterministic puddle centers in natural low spots (cobble/dirt/plaza shoulders)
    const puddles: Array<{ tx: number; ty: number; rx: number; ry: number; rot: number }> = [];
    for (let ty = 2; ty < height - 1; ty++) {
      for (let tx = 1; tx < width - 1; tx++) {
        if (occupied[ty * width + tx]) continue;
        const s = getSurfaceAt(tx, ty);
        if (s !== "cobblestone" && s !== "dirt" && s !== "plaza") continue;
        const r = hash2(tx, ty, 701);
        if (r > 0.945) {
          puddles.push({
            tx: tx + (hash2(tx, ty, 702) - 0.5) * 0.45,
            ty: ty + (hash2(tx, ty, 703) - 0.5) * 0.45,
            rx: 9 + hash2(tx, ty, 704) * 9,
            ry: 4.5 + hash2(tx, ty, 705) * 4.5,
            rot: (hash2(tx, ty, 706) - 0.5) * 0.4,
          });
        }
      }
    }

    // Iterate over world-screen chunks
    for (let cy0 = minSY; cy0 < maxSY; cy0 += chunkSize) {
      const ch = Math.min(chunkSize, maxSY - cy0);
      for (let cx0 = minSX; cx0 < maxSX; cx0 += chunkSize) {
        const cw = Math.min(chunkSize, maxSX - cx0);

        // Quick diamond footprint culling: test 5 points (4 corners + center)
        const testPts = [
          [cx0, cy0],
          [cx0 + cw, cy0],
          [cx0, cy0 + ch],
          [cx0 + cw, cy0 + ch],
          [cx0 + cw * 0.5, cy0 + ch * 0.5],
        ];
        let minTX = Infinity;
        let maxTX = -Infinity;
        let minTY = Infinity;
        let maxTY = -Infinity;
        for (const [sx, sy] of testPts) {
          const t = this.grid.screenToTile(sx, sy);
          if (t.x < minTX) minTX = t.x;
          if (t.x > maxTX) maxTX = t.x;
          if (t.y < minTY) minTY = t.y;
          if (t.y > maxTY) maxTY = t.y;
        }
        if (maxTX < -outerPad - 0.5 || minTX > width - 0.5 + outerPad || maxTY < -outerPad - 0.5 || minTY > height - 0.5 + outerPad) {
          continue;
        }

        const canvas = document.createElement("canvas");
        const pxW = Math.max(1, Math.ceil(cw * density));
        const pxH = Math.max(1, Math.ceil(ch * density));
        canvas.width = pxW;
        canvas.height = pxH;
        const ctx = canvas.getContext("2d");
        if (!ctx) continue;

        // ============================================================
        // PASS 1: Continuous World-Space Multi-Surface Base (ImageData)
        // Zero tile seams, organic fBM transitions, soil patches & relief
        // ============================================================
        const img = ctx.createImageData(pxW, pxH);
        const data = img.data;
        const invD = 1 / density;

        for (let py = 0; py < pxH; py++) {
          const sy = cy0 + (py + 0.5) * invD;
          for (let px = 0; px < pxW; px++) {
            const sx = cx0 + (px + 0.5) * invD;
            const tilePt = this.grid.screenToTile(sx, sy);
            const tx = tilePt.x;
            const ty = tilePt.y;

            const idx = (py * pxW + px) * 4;
            if (tx < -outerPad || tx > width - 1 + outerPad || ty < -outerPad || ty > height - 1 + outerPad) {
              data[idx + 3] = 0;
              continue;
            }

            const w = sampleWeights(tx, ty);

            // Multi-scale world noise for natural color variation & micro-relief
            const nMacro = fbm(tx * 0.45 + 4.2, ty * 0.45 + 8.1, 101);
            const nMed = fbm(tx * 1.9 + 12.4, ty * 1.9 + 3.7, 211);
            const nFine = valueNoise(tx * 7.5 + 5.1, ty * 7.5 + 17.9, 307);
            const nSoil = fbm(tx * 1.15 + 31.3, ty * 1.15 + 14.8, 409);

            // 1) GRASS + EXPOSED SOIL PATCHES (earthy 19th-century Attack on Titan greens)
            // Natural blend of olive meadow, sunlit sage, deep moss, and small patches of bare loam
            let gR = 92 + (nMacro - 0.5) * 28 + (nMed - 0.5) * 22 + (nFine - 0.5) * 14;
            let gG = 112 + (nMacro - 0.5) * 24 + (nMed - 0.5) * 24 + (nFine - 0.5) * 14;
            let gB = 65 + (nMacro - 0.5) * 16 + (nMed - 0.5) * 12 + (nFine - 0.5) * 8;
            // Subtle sunlit yellow-green meadows
            if (nMacro > 0.56) {
              const sun = (nMacro - 0.56) * 1.4;
              gR += sun * 22;
              gG += sun * 18;
              gB -= sun * 4;
            }
            // Organic patches of exposed warm earth inside grass
            if (nSoil > 0.67) {
              const patch = Math.min(1, (nSoil - 0.67) * 5.2);
              const sR = 122 + (nFine - 0.5) * 18;
              const sG = 100 + (nFine - 0.5) * 15;
              const sB = 74 + (nFine - 0.5) * 12;
              gR = gR + (sR - gR) * patch * 0.85;
              gG = gG + (sG - gG) * patch * 0.85;
              gB = gB + (sB - gB) * patch * 0.85;
            }

            // 2) DIRT / PACKED EARTH (warm umber/ochre soil with pebbles & relief)
            const dR = 132 + (nMacro - 0.5) * 22 + (nMed - 0.5) * 18 + (nFine - 0.5) * 18;
            const dG = 108 + (nMacro - 0.5) * 18 + (nMed - 0.5) * 15 + (nFine - 0.5) * 14;
            const dB = 79 + (nMacro - 0.5) * 14 + (nMed - 0.5) * 11 + (nFine - 0.5) * 10;

            // 3) COBBLESTONE BED (aged mortar/earth joints beneath individual stones)
            const cR = 104 + (nMacro - 0.5) * 18 + (nFine - 0.5) * 14;
            const cG = 96 + (nMacro - 0.5) * 16 + (nFine - 0.5) * 12;
            const cB = 84 + (nMacro - 0.5) * 14 + (nFine - 0.5) * 10;

            // 4) PLAZA STONE BED (warm weathered Shiganshina limestone mortar)
            const pR = 148 + (nMacro - 0.5) * 18 + (nFine - 0.5) * 12;
            const pG = 138 + (nMacro - 0.5) * 16 + (nFine - 0.5) * 11;
            const pB = 120 + (nMacro - 0.5) * 14 + (nFine - 0.5) * 10;

            // 5) WATER (Shiganshina canal)
            const wave = Math.sin(tx * 4.5 + ty * 2.2 + nMed * 4.0) * 0.5 + 0.5;
            const waR = 64 + wave * 16 + (nMacro - 0.5) * 12;
            const waG = 104 + wave * 18 + (nMacro - 0.5) * 14;
            const waB = 114 + wave * 18 + (nMacro - 0.5) * 12;

            // 6) WALL BASE / GATE STONE
            const stR = 116 + (nMacro - 0.5) * 14 + (nFine - 0.5) * 10;
            const stG = 110 + (nMacro - 0.5) * 14 + (nFine - 0.5) * 10;
            const stB = 100 + (nMacro - 0.5) * 12 + (nFine - 0.5) * 9;

            // Blend all weights smoothly
            let r =
              gR * w.grass +
              dR * w.dirt +
              cR * w.cobble +
              pR * w.plaza +
              waR * w.water +
              stR * w.stone;
            let g =
              gG * w.grass +
              dG * w.dirt +
              cG * w.cobble +
              pG * w.plaza +
              waG * w.water +
              stG * w.stone;
            let b =
              gB * w.grass +
              dB * w.dirt +
              cB * w.cobble +
              pB * w.plaza +
              waB * w.water +
              stB * w.stone;

            // Weathered stone canal embankment coping along Shiganshina canal water edge
            if (w.water > 0.08 && w.water < 0.56) {
              const bank = 1 - Math.abs(w.water - 0.32) / 0.24;
              if (bank > 0) {
                const bTone = 122 + (nFine - 0.5) * 20;
                r = r * (1 - bank * 0.75) + bTone * (bank * 0.75);
                g = g * (1 - bank * 0.75) + (bTone - 5) * (bank * 0.75);
                b = b * (1 - bank * 0.75) + (bTone - 14) * (bank * 0.75);
              }
            }

            // Organic earthy verge where grass meets cobblestone or plaza (no harsh line!)
            const edgeGrassRoad = Math.min(w.grass, w.cobble + w.plaza) * 2.0;
            if (edgeGrassRoad > 0.05) {
              const verge = Math.min(1, edgeGrassRoad * 1.15);
              r = r * (1 - verge * 0.45) + (dR - 8) * (verge * 0.45);
              g = g * (1 - verge * 0.45) + (dG - 6) * (verge * 0.45);
              b = b * (1 - verge * 0.45) + (dB - 6) * (verge * 0.45);
            }

            // Soft terrain relief lighting (top-left sun gradient from fBM derivative)
            const relief = (nMed - 0.5) * 12;
            data[idx] = clampByte(r + relief);
            data[idx + 1] = clampByte(g + relief * 0.95);
            data[idx + 2] = clampByte(b + relief * 0.8);
            data[idx + 3] = 255;
          }
        }
        ctx.putImageData(img, 0, 0);

        // ============================================================
        // PASS 2: High-Craft Painterly Stonework, Flora, Ruts & Puddles
        // ============================================================
        ctx.save();
        ctx.scale(density, density);
        ctx.translate(-cx0, -cy0);

        const tMinX = Math.max(-Math.ceil(outerPad), Math.floor(minTX) - 1);
        const tMaxX = Math.min(width - 1 + Math.ceil(outerPad), Math.ceil(maxTX) + 1);
        const tMinY = Math.max(-Math.ceil(outerPad), Math.floor(minTY) - 1);
        const tMaxY = Math.min(height - 1 + Math.ceil(outerPad), Math.ceil(maxTY) + 1);

        // 2A. CITY PLAZA — Weathered 19th-century Shiganshina ashlar flagstones (ZERO checkerboard!)
        this.drawPlazaFlagstones(ctx, tMinX, tMaxX, tMinY, tMaxY, sampleWeights);

        // 2B. COBBLESTONE STREETS — Irregular European coursed stones + worn joints + moss
        this.drawCobblestoneStreets(ctx, tMinX, tMaxX, tMinY, tMaxY, sampleWeights);

        // 2C. STONE CURB & ORGANIC TRANSITION STONES (plaza <-> cobble, cobble <-> dirt/grass)
        this.drawSurfaceTransitions(ctx, tMinX, tMaxX, tMinY, tMaxY, sampleWeights);

        // 2D. WAGON WHEEL RUTS along cobblestone & dirt streets
        this.drawWagonWheelRuts(ctx, tMinX, tMaxX, tMinY, tMaxY, getSurfaceAt);

        // 2E. RAINWATER PUDDLES with damp darkened rim & sky reflection
        this.drawPuddles(ctx, puddles, cx0, cy0, cw, ch);

        // 2F. GRASS BLADES, CLOVERS, WEEDS, WILDFLOWERS & PEBBLES (organic botanical pass)
        this.drawBotanicalDetails(ctx, tMinX, tMaxX, tMinY, tMaxY, sampleWeights);

        ctx.restore();

        const tex = Texture.from(canvas);
        this.textures.push(tex);
        const spr = new Sprite(tex);
        spr.position.set(cx0, cy0);
        spr.scale.set(1 / density, 1 / density);
        groundContainer.addChild(spr);
      }
    }

    // ============================================================
    // PASS 3: Depth-Sorted 3D Environmental Props (Bushes, Rocks, Tall Grass, Barrels, Bollards)
    // ============================================================
    if (populateProps && objectLayer) {
      this.populateEnvironmentProps(map, occupied, getSurfaceAt, objectLayer);
    }
  }

  /**
   * Weathered 19th-century European ashlar stone plaza — varied slab proportions,
   * subtle sunlit bevels, fine hairline cracks, moss in mortar crevices, and worn patina.
   */
  private drawPlazaFlagstones(
    ctx: CanvasRenderingContext2D,
    tMinX: number,
    tMaxX: number,
    tMinY: number,
    tMaxY: number,
    sampleWeights: (tx: number, ty: number) => SurfaceWeights
  ): void {
    // Historic 19th-century Shiganshina irregular coursed stone paving:
    // Elongated varied-length rectangular stones with soft macro-fBM aging (ZERO square checkerboard!)
    const rowDepth = 0.25;
    const vStart = Math.floor(tMinY / rowDepth) - 1;
    const vEnd = Math.ceil((tMaxY + 1) / rowDepth) + 1;

    for (let vi = vStart; vi <= vEnd; vi++) {
      const v0 = vi * rowDepth;
      const dv = rowDepth * (0.86 + hash2(vi, 17, 501) * 0.12);
      // Walk along each stone course with organic variable stone lengths
      let u = tMinX - 1.2 + (hash2(vi, 31, 502) * 0.55);
      let stoneIdx = 0;

      while (u <= tMaxX + 1.4) {
        const hLen = hash2(stoneIdx, vi, 503);
        const du = 0.34 + hLen * 0.42; // Varied stone lengths: 0.34..0.76 tiles
        const uNext = u + du;
        const cx = u + du * 0.5;
        const cy = v0 + dv * 0.5;
        const w = sampleWeights(cx, cy);

        if (w.plaza >= 0.36) {
          const alpha = Math.min(1, (w.plaza - 0.34) * 2.6);
          const h1 = hash2(stoneIdx, vi, 504);
          const h2 = hash2(stoneIdx, vi, 505);
          // Smooth macro patina wash so neighboring stones harmonize naturally (no checkerboard jumps!)
          const macroTone = fbm(cx * 0.55 + 2.1, cy * 0.55 + 6.4, 509);
          const microTone = (h1 - 0.5) * 11;

          const baseR = 166 + (macroTone - 0.5) * 24 + microTone;
          const baseG = 157 + (macroTone - 0.5) * 22 + microTone * 0.94;
          const baseB = 139 + (macroTone - 0.5) * 18 + microTone * 0.85;

          const gap = 0.018;
          const j = 0.014;
          const p0 = this.grid.tileToScreen(u + gap + (hash2(stoneIdx, vi, 511) - 0.5) * j, v0 + gap);
          const p1 = this.grid.tileToScreen(uNext - gap + (hash2(stoneIdx, vi, 513) - 0.5) * j, v0 + gap);
          const p2 = this.grid.tileToScreen(uNext - gap + (hash2(stoneIdx, vi, 515) - 0.5) * j, v0 + dv - gap);
          const p3 = this.grid.tileToScreen(u + gap + (hash2(stoneIdx, vi, 517) - 0.5) * j, v0 + dv - gap);

          ctx.beginPath();
          ctx.moveTo(p0.x, p0.y);
          ctx.lineTo(p1.x, p1.y);
          ctx.lineTo(p2.x, p2.y);
          ctx.lineTo(p3.x, p3.y);
          ctx.closePath();

          ctx.fillStyle = rgbStr(baseR, baseG, baseB, alpha * 0.92);
          ctx.fill();

          // Soft weathered mortar joint
          ctx.strokeStyle = rgbStr(96, 89, 77, alpha * 0.38);
          ctx.lineWidth = 0.8;
          ctx.stroke();

          // Subtle sunlit upper bevel
          ctx.beginPath();
          ctx.moveTo(p3.x, p3.y);
          ctx.lineTo(p0.x, p0.y);
          ctx.lineTo(p1.x, p1.y);
          ctx.strokeStyle = rgbStr(baseR + 18, baseG + 17, baseB + 14, alpha * 0.36);
          ctx.lineWidth = 0.75;
          ctx.stroke();

          // Occasional aged hairline crack
          if (h2 > 0.80) {
            const m1x = (p0.x + p1.x) * 0.45 + p0.x * 0.1;
            const m1y = (p0.y + p1.y) * 0.45 + p0.y * 0.1;
            const m2x = (p2.x + p3.x) * 0.55;
            const m2y = (p2.y + p3.y) * 0.55;
            ctx.beginPath();
            ctx.moveTo(m1x, m1y);
            ctx.lineTo((m1x + m2x) * 0.5 + (h1 - 0.5) * 3, (m1y + m2y) * 0.5 + (h2 - 0.5) * 2);
            ctx.lineTo(m2x, m2y);
            ctx.strokeStyle = rgbStr(84, 77, 67, alpha * 0.36);
            ctx.lineWidth = 0.6;
            ctx.stroke();
          }

          // Subtle moss in damp stone joints
          if (macroTone < 0.44 && h1 > 0.68) {
            ctx.fillStyle = rgbStr(94, 112, 66, alpha * 0.38);
            ctx.beginPath();
            ctx.ellipse(p2.x, p2.y, 2.0, 0.95, 0, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        u = uNext;
        stoneIdx += 1;
      }
    }
  }

  /**
   * Authentic 19th-century European cobblestone streets:
   * Irregular hand-laid stones of varied sizes, organic curvature, warm/cool stone hues,
   * deep earthy mortar joints, mossy crevices, and aged patina (zero uniform grid squares).
   */
  private drawCobblestoneStreets(
    ctx: CanvasRenderingContext2D,
    tMinX: number,
    tMaxX: number,
    tMinY: number,
    tMaxY: number,
    sampleWeights: (tx: number, ty: number) => SurfaceWeights
  ): void {
    const stepU = 0.21;
    const stepV = 0.19;
    const uStart = Math.floor(tMinX / stepU) - 1;
    const uEnd = Math.ceil((tMaxX + 1) / stepU) + 1;
    const vStart = Math.floor(tMinY / stepV) - 1;
    const vEnd = Math.ceil((tMaxY + 1) / stepV) + 1;

    for (let vi = vStart; vi <= vEnd; vi++) {
      // European running-bond + subtle arch wave
      const rowShift = (vi & 1) * 0.48 + Math.sin(vi * 0.65) * 0.14;
      for (let ui = uStart; ui <= uEnd; ui++) {
        const hSize = hash2(ui, vi, 601);
        const hCol = hash2(ui, vi, 602);
        const hWarm = hash2(ui, vi, 603);
        const hJitX = (hash2(ui, vi, 604) - 0.5) * 0.055;
        const hJitY = (hash2(ui, vi, 605) - 0.5) * 0.05;

        const uCenter = (ui + 0.5 + rowShift) * stepU + hJitX;
        const vCenter = (vi + 0.5) * stepV + hJitY;
        const w = sampleWeights(uCenter, vCenter);

        // Allow organic scattered cobbles near edges (0.28..0.48)
        if (w.cobble < 0.28) continue;
        if (w.cobble < 0.46 && hSize < 0.42) continue;

        const alpha = Math.min(1, (w.cobble - 0.25) * 2.8);
        const pt = this.grid.tileToScreen(uCenter, vCenter);

        // Varied stone dimensions in isometric space (wider along X, foreshortened along Y)
        const rx = (3.4 + hSize * 2.9) * (0.85 + 0.25 * hash2(ui, vi, 606));
        const ry = (1.9 + hSize * 1.45) * (0.86 + 0.24 * hash2(ui, vi, 607));
        const rot = (hash2(ui, vi, 608) - 0.5) * 0.28;

        const wear = fbm(uCenter * 0.9, vCenter * 0.9, 615);

        // Soft, harmonious 19th-century weathered European granite & limestone palette (less harsh contrast)
        let r = 138 + (hCol - 0.5) * 22 + (hWarm - 0.5) * 10 + (wear - 0.5) * 22;
        let g = 131 + (hCol - 0.5) * 20 + (hWarm - 0.5) * 6 + (wear - 0.5) * 20;
        let b = 119 + (hCol - 0.5) * 18 - (hWarm - 0.5) * 6 + (wear - 0.5) * 16;
        if (hWarm > 0.86) {
          r += 8;
          g += 4;
          b -= 5;
        } else if (hWarm < 0.14) {
          r -= 9;
          g -= 8;
          b -= 5;
        }

        ctx.save();
        ctx.translate(pt.x, pt.y);
        ctx.rotate(rot * 0.65);

        // Soft recessed mortar shadow
        ctx.fillStyle = rgbStr(66, 60, 52, alpha * 0.38);
        this.roundedCobblePath(ctx, 0.45, 0.6, rx * 1.05, ry * 1.05, hSize);
        ctx.fill();

        // Main hand-dressed sett body
        ctx.fillStyle = rgbStr(r, g, b, alpha * 0.94);
        this.roundedCobblePath(ctx, 0, 0, rx * 1.04, ry * 1.04, hSize);
        ctx.fill();

        // Subtle warm sunlit bevel
        ctx.fillStyle = rgbStr(r + 18, g + 16, b + 13, alpha * 0.32);
        ctx.beginPath();
        ctx.ellipse(-rx * 0.2, -ry * 0.22, rx * 0.52, ry * 0.38, 0, 0, Math.PI * 2);
        ctx.fill();

        // Gentle weathered stone edge
        ctx.strokeStyle = rgbStr(76, 70, 60, alpha * 0.30);
        ctx.lineWidth = 0.55;
        this.roundedCobblePath(ctx, 0, 0, rx * 1.04, ry * 1.04, hSize);
        ctx.stroke();

        // Occasional moss speck in cobblestone joint
        if (wear < 0.44 && hCol > 0.74) {
          ctx.fillStyle = rgbStr(88, 108, 60, alpha * 0.55);
          ctx.beginPath();
          ctx.ellipse(rx * 0.82, ry * 0.45, 1.5, 0.85, 0, 0, Math.PI * 2);
          ctx.fill();
        }

        ctx.restore();
      }
    }
  }

  private roundedCobblePath(
    ctx: CanvasRenderingContext2D,
    cx: number,
    cy: number,
    rx: number,
    ry: number,
    seed: number
  ): void {
    // Organic 6-sided hand-dressed cobblestone silhouette
    const k = 0.82 + (seed - 0.5) * 0.16;
    ctx.beginPath();
    ctx.moveTo(cx - rx * 0.92, cy - ry * 0.15);
    ctx.quadraticCurveTo(cx - rx * 0.75, cy - ry * k, cx - rx * 0.12, cy - ry * 0.96);
    ctx.quadraticCurveTo(cx + rx * 0.68, cy - ry * 0.95, cx + rx * 0.95, cy - ry * 0.12);
    ctx.quadraticCurveTo(cx + rx * 0.86, cy + ry * k, cx + rx * 0.14, cy + ry * 0.96);
    ctx.quadraticCurveTo(cx - rx * 0.72, cy + ry * 0.94, cx - rx * 0.92, cy - ry * 0.15);
    ctx.closePath();
  }

  /**
   * Natural borders between surfaces:
   * - Weathered curb stones where plaza meets cobblestone
   * - Loose pebbles & creeping grass/weeds where cobblestone meets grass/dirt
   */
  private drawSurfaceTransitions(
    ctx: CanvasRenderingContext2D,
    tMinX: number,
    tMaxX: number,
    tMinY: number,
    tMaxY: number,
    sampleWeights: (tx: number, ty: number) => SurfaceWeights
  ): void {
    const step = 0.28;
    const uStart = Math.floor(tMinX / step);
    const uEnd = Math.ceil((tMaxX + 1) / step);
    const vStart = Math.floor(tMinY / step);
    const vEnd = Math.ceil((tMaxY + 1) / step);

    for (let vi = vStart; vi <= vEnd; vi++) {
      for (let ui = uStart; ui <= uEnd; ui++) {
        const tx = (ui + 0.5) * step;
        const ty = (vi + 0.5) * step;
        const w = sampleWeights(tx, ty);
        const pt = this.grid.tileToScreen(tx, ty);
        const h1 = hash2(ui, vi, 811);
        const h2 = hash2(ui, vi, 812);

        // 1) Plaza <-> Cobblestone dressed curb border stones
        if (w.plaza > 0.22 && w.cobble > 0.22) {
          ctx.save();
          ctx.translate(pt.x, pt.y);
          ctx.fillStyle = rgbStr(156 + (h1 - 0.5) * 18, 147 + (h1 - 0.5) * 16, 130 + (h2 - 0.5) * 14, 0.86);
          ctx.strokeStyle = rgbStr(78, 70, 60, 0.55);
          ctx.lineWidth = 0.8;
          ctx.beginPath();
          ctx.ellipse(0, 0, 5.8 + h1 * 2.5, 2.7 + h2 * 1.1, (h1 - 0.5) * 0.35, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
          ctx.restore();
        }

        // 2) Grass <-> Cobblestone / Plaza organic shoulder (pebbles + creeping grass tufts)
        if (w.grass > 0.18 && (w.cobble > 0.18 || w.plaza > 0.18)) {
          // Small loose border pebbles
          if (h1 > 0.35) {
            ctx.fillStyle = rgbStr(136 + (h2 - 0.5) * 26, 128 + (h2 - 0.5) * 22, 114 + (h2 - 0.5) * 18, 0.78);
            ctx.beginPath();
            ctx.ellipse(pt.x + (h1 - 0.5) * 8, pt.y + (h2 - 0.5) * 4, 2.3 + h1 * 1.8, 1.2 + h2 * 0.9, 0, 0, Math.PI * 2);
            ctx.fill();
          }
          // Creeping roadside grass blades growing out of cracks
          if (h2 > 0.28) {
            this.drawGrassTuft(ctx, pt.x + (h2 - 0.5) * 7, pt.y + (h1 - 0.5) * 4, 0.85 + h1 * 0.55, h1);
          }
        }

        // 3) Dirt <-> Cobblestone scattered stones fading into soil
        if (w.dirt > 0.2 && w.cobble > 0.15 && h1 > 0.4) {
          ctx.fillStyle = rgbStr(126 + (h2 - 0.5) * 24, 116 + (h2 - 0.5) * 20, 102 + (h2 - 0.5) * 18, 0.72);
          ctx.beginPath();
          ctx.ellipse(pt.x + (h1 - 0.5) * 6, pt.y + (h2 - 0.5) * 3, 2.6 + h2 * 1.6, 1.3 + h1 * 0.8, 0.2, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }
  }

  /**
   * Subtle dual parallel wagon wheel ruts along cobblestone & dirt roads
   * (worn polished stone / compressed damp soil grooves).
   */
  private drawWagonWheelRuts(
    ctx: CanvasRenderingContext2D,
    tMinX: number,
    tMaxX: number,
    tMinY: number,
    tMaxY: number,
    getSurfaceAt: (ix: number, iy: number) => TileSurface
  ): void {
    ctx.save();
    ctx.lineCap = "round";
    for (let ty = tMinY; ty <= tMaxY; ty++) {
      for (let tx = tMinX; tx <= tMaxX; tx++) {
        const s = getSurfaceAt(tx, ty);
        if (s !== "cobblestone" && s !== "dirt") continue;

        const isNS =
          (getSurfaceAt(tx, ty - 1) === "cobblestone" || getSurfaceAt(tx, ty - 1) === "dirt") &&
          (getSurfaceAt(tx, ty + 1) === "cobblestone" || getSurfaceAt(tx, ty + 1) === "dirt");
        const isEW =
          (getSurfaceAt(tx - 1, ty) === "cobblestone" || getSurfaceAt(tx - 1, ty) === "dirt") &&
          (getSurfaceAt(tx + 1, ty) === "cobblestone" || getSurfaceAt(tx + 1, ty) === "dirt");

        const rutAlpha = s === "dirt" ? 0.24 : 0.14;
        const rutColor = s === "dirt" ? rgbStr(84, 66, 48, rutAlpha) : rgbStr(64, 58, 50, rutAlpha);
        const hiColor = s === "dirt" ? rgbStr(154, 132, 102, rutAlpha * 0.5) : rgbStr(188, 180, 164, rutAlpha * 0.55);

        if (isNS && (tx & 1) === 0) {
          for (const offset of [-0.22, 0.22]) {
            const p0 = this.grid.tileToScreen(tx + offset, ty - 0.5);
            const p1 = this.grid.tileToScreen(tx + offset, ty + 0.5);
            ctx.strokeStyle = rutColor;
            ctx.lineWidth = s === "dirt" ? 3.2 : 2.4;
            ctx.beginPath();
            ctx.moveTo(p0.x, p0.y);
            ctx.lineTo(p1.x, p1.y);
            ctx.stroke();

            ctx.strokeStyle = hiColor;
            ctx.lineWidth = 0.9;
            ctx.beginPath();
            ctx.moveTo(p0.x + 1.2, p0.y + 0.6);
            ctx.lineTo(p1.x + 1.2, p1.y + 0.6);
            ctx.stroke();
          }
        }
        if (isEW && (ty & 1) === 0) {
          for (const offset of [-0.22, 0.22]) {
            const p0 = this.grid.tileToScreen(tx - 0.5, ty + offset);
            const p1 = this.grid.tileToScreen(tx + 0.5, ty + offset);
            ctx.strokeStyle = rutColor;
            ctx.lineWidth = s === "dirt" ? 3.2 : 2.4;
            ctx.beginPath();
            ctx.moveTo(p0.x, p0.y);
            ctx.lineTo(p1.x, p1.y);
            ctx.stroke();
          }
        }
      }
    }
    ctx.restore();
  }

  /**
   * Small rainwater puddles with damp darkened soil/stone rim & soft sky reflection.
   */
  private drawPuddles(
    ctx: CanvasRenderingContext2D,
    puddles: Array<{ tx: number; ty: number; rx: number; ry: number; rot: number }>,
    cx0: number,
    cy0: number,
    cw: number,
    ch: number
  ): void {
    for (const p of puddles) {
      const pt = this.grid.tileToScreen(p.tx, p.ty);
      if (pt.x < cx0 - 30 || pt.x > cx0 + cw + 30 || pt.y < cy0 - 20 || pt.y > cy0 + ch + 20) {
        continue;
      }

      ctx.save();
      ctx.translate(pt.x, pt.y);
      ctx.rotate(p.rot);

      // Organic multi-lobed puddle helper
      const traceOrganicPuddle = (scale: number) => {
        const rx = p.rx * scale;
        const ry = p.ry * scale;
        ctx.beginPath();
        ctx.moveTo(-rx, 0);
        ctx.bezierCurveTo(-rx * 0.9, -ry * 1.15, -rx * 0.1, -ry * 0.92, rx * 0.25, -ry * 0.78);
        ctx.bezierCurveTo(rx * 0.78, -ry * 0.95, rx * 1.08, -ry * 0.2, rx * 0.88, ry * 0.32);
        ctx.bezierCurveTo(rx * 0.65, ry * 1.05, -rx * 0.15, ry * 0.85, -rx * 0.52, ry * 0.95);
        ctx.bezierCurveTo(-rx * 0.96, ry * 0.78, -rx * 1.08, ry * 0.25, -rx, 0);
        ctx.closePath();
      };

      // Damp darkened wet ring
      ctx.fillStyle = "rgba(44, 42, 36, 0.26)";
      traceOrganicPuddle(1.22);
      ctx.fill();

      // Translucent puddle water with soft sky-blue/slate reflection
      const grad = ctx.createLinearGradient(-p.rx, -p.ry, p.rx, p.ry);
      grad.addColorStop(0, "rgba(136, 166, 184, 0.52)");
      grad.addColorStop(0.55, "rgba(74, 102, 118, 0.48)");
      grad.addColorStop(1, "rgba(48, 66, 78, 0.54)");
      ctx.fillStyle = grad;
      traceOrganicPuddle(1.0);
      ctx.fill();

      // Subtle sunlit sky reflection crescent
      ctx.fillStyle = "rgba(226, 238, 245, 0.36)";
      ctx.beginPath();
      ctx.ellipse(-p.rx * 0.24, -p.ry * 0.22, p.rx * 0.45, p.ry * 0.28, -0.1, 0, Math.PI * 2);
      ctx.fill();

      // Thin crisp organic edge highlight
      ctx.strokeStyle = "rgba(210, 224, 232, 0.22)";
      ctx.lineWidth = 0.65;
      traceOrganicPuddle(0.95);
      ctx.stroke();

      ctx.restore();
    }
  }

  /**
   * Organic botanical ground pass: individual grass blades, tufts, clovers,
   * subtle wildflowers (daisies/buttercups), weeds, and tiny pebbles on grass & soil.
   */
  private drawBotanicalDetails(
    ctx: CanvasRenderingContext2D,
    tMinX: number,
    tMaxX: number,
    tMinY: number,
    tMaxY: number,
    sampleWeights: (tx: number, ty: number) => SurfaceWeights
  ): void {
    const step = 0.26;
    const uStart = Math.floor(tMinX / step);
    const uEnd = Math.ceil((tMaxX + 1) / step);
    const vStart = Math.floor(tMinY / step);
    const vEnd = Math.ceil((tMaxY + 1) / step);

    for (let vi = vStart; vi <= vEnd; vi++) {
      for (let ui = uStart; ui <= uEnd; ui++) {
        const jx = (hash2(ui, vi, 901) - 0.5) * step * 0.9;
        const jy = (hash2(ui, vi, 902) - 0.5) * step * 0.9;
        const tx = (ui + 0.5) * step + jx;
        const ty = (vi + 0.5) * step + jy;
        const w = sampleWeights(tx, ty);
        const h1 = hash2(ui, vi, 903);
        const h2 = hash2(ui, vi, 904);
        const h3 = hash2(ui, vi, 905);

        const pt = this.grid.tileToScreen(tx, ty);

        // Organic clumped meadow grass, density pockets, clovers & wildflower patches
        if (w.grass > 0.35) {
          const soilPatch = fbm(tx * 1.15 + 31.3, ty * 1.15 + 14.8, 409);
          const lushPocket = fbm(tx * 0.55 + 9.2, ty * 0.55 + 14.1, 955);
          // Natural variation in vegetation density: lush clumps vs. open short-cropped meadow
          const densityThreshold = lushPocket > 0.56 ? 0.24 : lushPocket > 0.42 ? 0.58 : 0.82;
          if (soilPatch < 0.69 && h1 > densityThreshold) {
            const clumpScale = (lushPocket > 0.58 ? 0.95 : 0.65) + h2 * 0.65;
            this.drawGrassTuft(ctx, pt.x, pt.y, clumpScale, h3);
          }

          // Small clover / broad-leaf weed cluster in lush meadow pockets
          if (soilPatch < 0.66 && lushPocket > 0.48 && h2 > 0.80) {
            ctx.fillStyle = rgbStr(72 + h1 * 18, 98 + h3 * 22, 52, 0.78);
            for (let k = 0; k < 3; k++) {
              const ang = (k / 3) * Math.PI * 2 + h1 * 3;
              ctx.beginPath();
              ctx.ellipse(
                pt.x + Math.cos(ang) * 2.1,
                pt.y + Math.sin(ang) * 1.1,
                1.6,
                1.1,
                ang,
                0,
                Math.PI * 2
              );
              ctx.fill();
            }
          }

          // Subtle European meadow wildflowers (daisies / pale buttercups)
          if (soilPatch < 0.64 && h3 > 0.925) {
            const isYellow = h1 > 0.5;
            ctx.fillStyle = isYellow ? "rgba(232, 206, 112, 0.88)" : "rgba(242, 236, 218, 0.88)";
            ctx.beginPath();
            ctx.arc(pt.x, pt.y - 2.2, 1.35, 0, Math.PI * 2);
            ctx.fill();
            ctx.fillStyle = isYellow ? "rgba(186, 138, 46, 0.9)" : "rgba(218, 178, 72, 0.9)";
            ctx.beginPath();
            ctx.arc(pt.x, pt.y - 2.2, 0.55, 0, Math.PI * 2);
            ctx.fill();
          }

          // Tiny earth pebbles on exposed soil patches
          if (soilPatch > 0.65 && h1 > 0.55) {
            ctx.fillStyle = rgbStr(132 + h2 * 24, 118 + h2 * 18, 98 + h2 * 14, 0.76);
            ctx.beginPath();
            ctx.ellipse(pt.x, pt.y, 1.4 + h3 * 1.2, 0.8 + h3 * 0.6, 0, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        // Dirt surface pebbles & sparse dry weeds
        if (w.dirt > 0.4) {
          if (h1 > 0.45) {
            ctx.fillStyle = rgbStr(114 + h2 * 34, 102 + h2 * 26, 86 + h2 * 20, 0.75);
            ctx.beginPath();
            ctx.ellipse(pt.x, pt.y, 1.6 + h3 * 1.6, 0.9 + h3 * 0.8, h1, 0, Math.PI * 2);
            ctx.fill();
          }
          if (h2 > 0.86) {
            this.drawGrassTuft(ctx, pt.x, pt.y, 0.65, h3);
          }
        }
      }
    }
  }

  private drawGrassTuft(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    scale: number,
    seed: number
  ): void {
    const blades = 3 + ((seed * 3) | 0);
    // Soft ground contact shade
    ctx.fillStyle = "rgba(44, 58, 32, 0.22)";
    ctx.beginPath();
    ctx.ellipse(x, y + 0.5, 3.2 * scale, 1.4 * scale, 0, 0, Math.PI * 2);
    ctx.fill();

    for (let i = 0; i < blades; i++) {
      const t = blades === 1 ? 0 : i / (blades - 1) - 0.5;
      const lean = t * 5.2 * scale + (seed - 0.5) * 1.8;
      const h = (3.4 + (1 - Math.abs(t)) * 3.1) * scale;
      const bright = i % 2 === 0;
      ctx.strokeStyle = bright
        ? rgbStr(116 + seed * 22, 138 + seed * 20, 74 + seed * 12, 0.84)
        : rgbStr(68 + seed * 16, 92 + seed * 16, 48 + seed * 10, 0.86);
      ctx.lineWidth = 0.95 * Math.min(1.2, scale);
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(x + t * 2.2 * scale, y);
      ctx.quadraticCurveTo(x + lean * 0.45, y - h * 0.65, x + lean, y - h);
      ctx.stroke();
    }
  }

  /**
   * Populates depth-sorted 3D painterly bushes, rock clusters, tall grass clumps,
   * and 19th-century urban street details (barrels, stone bollards) in `objectLayer`.
   */
  private populateEnvironmentProps(
    map: WorldMap,
    occupied: Uint8Array,
    getSurfaceAt: (ix: number, iy: number) => TileSurface,
    objectLayer: Container
  ): void {
    const width = map.width;
    const height = map.height;

    for (let ty = 2; ty < height - 1; ty++) {
      for (let tx = 1; tx < width - 1; tx++) {
        if (occupied[ty * width + tx]) continue;

        const s = getSurfaceAt(tx, ty);
        const h1 = hash2(tx, ty, 1201);
        const h2 = hash2(tx, ty, 1202);
        const h3 = hash2(tx, ty, 1203);

        // Keep center of plaza & main walking paths clear so NPCs move freely
        const nearRoad =
          getSurfaceAt(tx + 1, ty) === "cobblestone" ||
          getSurfaceAt(tx - 1, ty) === "cobblestone" ||
          getSurfaceAt(tx, ty + 1) === "cobblestone" ||
          getSurfaceAt(tx, ty - 1) === "cobblestone";

        const nearPlaza =
          getSurfaceAt(tx + 1, ty) === "plaza" ||
          getSurfaceAt(tx - 1, ty) === "plaza" ||
          getSurfaceAt(tx, ty + 1) === "plaza" ||
          getSurfaceAt(tx, ty - 1) === "plaza";

        // 1) Leafy shrubs & bushes on grass (richer near walls & road edges)
        if (s === "grass" && h1 > 0.87) {
          const px = tx + (h2 - 0.5) * 0.45;
          const py = ty + (h3 - 0.5) * 0.45;
          const prop = this.createShrubProp(0.8 + h2 * 0.55, h3);
          const pt = this.grid.tileToScreen(px, py);
          prop.position.set(pt.x, pt.y);
          prop.zIndex = this.grid.depthKey(px, py, 6);
          objectLayer.addChild(prop);
          continue;
        }

        // 2) Small weathered rock clusters on grass or dirt
        if ((s === "grass" || s === "dirt") && h1 > 0.80 && h1 <= 0.87) {
          const px = tx + (h2 - 0.5) * 0.5;
          const py = ty + (h3 - 0.5) * 0.5;
          const prop = this.createRockClusterProp(0.85 + h3 * 0.5, h2);
          const pt = this.grid.tileToScreen(px, py);
          prop.position.set(pt.x, pt.y);
          prop.zIndex = this.grid.depthKey(px, py, 4);
          objectLayer.addChild(prop);
          continue;
        }

        // 3) Tall meadow grass & wildflower clump on grass/verges
        if (s === "grass" && h1 > 0.68 && h1 <= 0.77) {
          const px = tx + (h2 - 0.5) * 0.55;
          const py = ty + (h3 - 0.5) * 0.55;
          const prop = this.createTallFloraProp(h2, h3);
          const pt = this.grid.tileToScreen(px, py);
          prop.position.set(pt.x, pt.y);
          prop.zIndex = this.grid.depthKey(px, py, 3);
          objectLayer.addChild(prop);
          continue;
        }

        // 4) 19th-century stone street bollards along plaza/road corners
        if (s === "grass" && (nearRoad || nearPlaza) && h1 < 0.08) {
          const px = tx + (h2 - 0.5) * 0.25;
          const py = ty + (h3 - 0.5) * 0.25;
          const prop = this.createBollardProp();
          const pt = this.grid.tileToScreen(px, py);
          prop.position.set(pt.x, pt.y);
          prop.zIndex = this.grid.depthKey(px, py, 8);
          objectLayer.addChild(prop);
        }
      }
    }
  }

  private createShrubProp(scale: number, seed: number): Container {
    const c = new Container();
    const g = new Graphics();

    // Soft dappled ground shadow
    g.ellipse(2.2 * scale, 1.5 * scale, 12.5 * scale, 5.5 * scale);
    g.fill({ color: 0x202916, alpha: 0.34 });

    // Painterly Attack on Titan multi-leaf shrub clusters (no heavy cartoon outlines)
    const drawCluster = (cx: number, cy: number, r: number, col: number, alpha = 1) => {
      for (let i = 0; i < 6; i++) {
        const ang = (i / 6) * Math.PI * 2 + seed * 4.1;
        const ox = Math.cos(ang) * r * 0.45;
        const oy = Math.sin(ang) * r * 0.36;
        g.ellipse((cx + ox) * scale, (cy + oy) * scale, r * 0.58 * scale, r * 0.44 * scale);
      }
      g.fill({ color: col, alpha });
    };

    // Deep forest shadow base -> mid olive -> sunlit warm green crown
    drawCluster(-5.5, -2.5, 5.2, 0x2a3a1e);
    drawCluster(5.5, -2.2, 4.9, 0x2d3e20);
    drawCluster(0.5, -4.5, 6.0, 0x3b5028);
    drawCluster(-3.8, -5.5, 4.8, 0x4f6832);
    drawCluster(3.2, -5.8, 4.5, 0x577237);
    drawCluster(-1.2, -7.2, 4.4, 0x6f8b42);
    drawCluster(-2.8, -8.2, 2.8, 0x94ad56, 0.85);

    if (seed > 0.68) {
      const berryCol = seed > 0.84 ? 0xf0e6be : 0xdcb464;
      g.circle(-3.5 * scale, -6.2 * scale, 1.0 * scale);
      g.circle(2.8 * scale, -5.2 * scale, 0.95 * scale);
      g.circle(0.4 * scale, -7.8 * scale, 0.9 * scale);
      g.fill({ color: berryCol, alpha: 0.88 });
    }

    c.addChild(g);
    return c;
  }

  private createRockClusterProp(scale: number, seed: number): Container {
    const c = new Container();
    const g = new Graphics();

    // Shadow
    g.ellipse(1.2 * scale, 1.0 * scale, 7.5 * scale, 3.5 * scale);
    g.fill({ color: 0x2f2c24, alpha: 0.3 });

    // Main weathered rock
    g.poly([
      -5.5 * scale, 0.5 * scale,
      -4.5 * scale, -3.6 * scale,
      -0.5 * scale, -5.2 * scale,
      4.2 * scale, -3.1 * scale,
      5.2 * scale, 0.6 * scale,
      0.5 * scale, 1.8 * scale,
    ]);
    g.fill({ color: 0x8d8678 });
    g.stroke({ color: 0x454038, width: 0.9, alpha: 0.78 });

    // Sunlit top facet
    g.poly([
      -4.2 * scale, -3.2 * scale,
      -0.5 * scale, -4.9 * scale,
      3.4 * scale, -2.9 * scale,
      -0.4 * scale, -1.6 * scale,
    ]);
    g.fill({ color: 0xb1aa9b, alpha: 0.78 });

    // Companion small stone
    g.ellipse(4.8 * scale, 1.4 * scale, 2.8 * scale, 1.6 * scale);
    g.fill({ color: 0x7b7568 });
    g.stroke({ color: 0x454038, width: 0.75, alpha: 0.75 });

    // Moss accent
    if (seed > 0.45) {
      g.ellipse(-2.2 * scale, -2.5 * scale, 2.2 * scale, 1.0 * scale);
      g.fill({ color: 0x5c743c, alpha: 0.75 });
    }

    c.addChild(g);
    return c;
  }

  private createTallFloraProp(seed1: number, seed2: number): Container {
    const c = new Container();
    const g = new Graphics();

    const count = 5;
    for (let i = 0; i < count; i++) {
      const t = i / (count - 1) - 0.5;
      const h = 6.5 + (1 - Math.abs(t)) * 4.2 + seed1 * 2;
      const tipX = t * 9.5 + (seed2 - 0.5) * 2.5;
      g.moveTo(t * 3.5, 0);
      g.quadraticCurveTo(tipX * 0.5, -h * 0.65, tipX, -h);
      g.stroke({ color: i % 2 === 0 ? 0x6c8644 : 0x4b6230, width: 1.2, alpha: 0.9 });
    }

    if (seed2 > 0.6) {
      g.circle(-1.5, -9.5, 1.4);
      g.circle(2.8, -8.2, 1.2);
      g.fill({ color: seed1 > 0.5 ? 0xf2ebd4 : 0xe6ca6c, alpha: 0.92 });
    }

    c.addChild(g);
    return c;
  }

  private createBollardProp(): Container {
    const c = new Container();
    const g = new Graphics();

    // Shadow
    g.ellipse(2, 1.5, 5.5, 2.6);
    g.fill({ color: 0x2b261f, alpha: 0.34 });

    // 19th-century dressed stone bollard post
    g.roundRect(-3, -13, 6, 14, 2);
    g.fill({ color: 0x9b9384 });
    g.stroke({ color: 0x443d34, width: 1 });

    // Sunlit left side & cap
    g.rect(-2.5, -12, 2.2, 12);
    g.fill({ color: 0xbcb4a4, alpha: 0.55 });
    g.ellipse(0, -13, 3.1, 1.4);
    g.fill({ color: 0xc2bab0 });
    g.stroke({ color: 0x443d34, width: 0.85 });

    // Moss at base
    g.ellipse(-1.5, 0.5, 2.4, 1.0);
    g.fill({ color: 0x5d743e, alpha: 0.72 });

    c.addChild(g);
    return c;
  }
}
