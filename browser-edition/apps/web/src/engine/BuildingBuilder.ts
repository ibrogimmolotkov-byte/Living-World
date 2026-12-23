import { Container, Graphics, Sprite, Texture } from "pixi.js";
import type { MapObject } from "@living-world/shared-types";
import type { IsometricGrid } from "./IsometricGrid";

export interface BuiltObjectResult {
  container: Container;
  nightGlow?: Graphics;
  lampHalo?: Graphics;
  swayNode?: Container;
  swayPhase?: number;
  smokeAnchor?: { x: number; y: number; intensity: number };
  forgeAnchor?: { x: number; y: number };
  fountainCenter?: { x: number; y: number };
  fountainWater?: Graphics;
}

interface Pt {
  x: number;
  y: number;
}

const INK = 0x352920;

function lerpPt(a: Pt, b: Pt, t: number): Pt {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

function lift(p: Pt, h: number): Pt {
  return { x: p.x, y: p.y - h };
}

function quad(
  g: Graphics,
  p0: Pt,
  p1: Pt,
  p2: Pt,
  p3: Pt,
  fill: number,
  alpha = 1,
  strokeColor?: number,
  strokeWidth = 1.2
): void {
  g.poly([p0.x, p0.y, p1.x, p1.y, p2.x, p2.y, p3.x, p3.y]);
  g.fill({ color: fill, alpha });
  if (strokeColor !== undefined) {
    g.stroke({ color: strokeColor, width: strokeWidth * 0.85, alpha: 0.68 });
  }
}

/**
 * Programmatic PixiJS 8 architectural builder for Shiganshina District.
 * Constructs multi-layered anime-RPG buildings, half-timber beams, tiled roofs,
 * dormers, shutters, flower boxes, doors, signs, chimneys, fountains, market stalls,
 * layered trees, streetlamps, bridges, and Wall Maria fortifications via vector geometry.
 */
export class BuildingBuilder {
  private readonly grid: IsometricGrid;

  constructor(grid: IsometricGrid) {
    this.grid = grid;
  }

  build(obj: MapObject): BuiltObjectResult {
    switch (obj.kind) {
      case "house":
        return this.buildHouse(obj);
      case "shop":
        return this.buildShop(obj);
      case "civic":
        return this.buildCivic(obj);
      case "wall_maria":
        return this.buildWallMaria(obj);
      case "wall_tower":
        return this.buildWallTower(obj);
      case "outer_gate":
      case "inner_gate":
        return this.buildGate(obj);
      case "market_stall":
        return this.buildMarketStall(obj);
      case "fountain":
        return this.buildFountain(obj);
      case "tree":
        return this.buildTree(obj);
      case "lamp":
        return this.buildLamp(obj);
      case "bridge":
        return this.buildBridge(obj);
      default:
        return this.buildHouse(obj);
    }
  }

  /** Computes the 4 ground-plane isometric diamond corners relative to (anchor.x, anchor.y). */
  private footprintCorners(obj: MapObject): {
    anchor: Pt;
    top: Pt;
    right: Pt;
    bottom: Pt;
    left: Pt;
  } {
    const anchor = this.grid.tileToScreen(obj.x + obj.width / 2, obj.y + obj.height / 2);
    const halfW = this.grid.tileWidth / 2;
    const halfH = this.grid.tileHeight / 2;

    const rawTop = this.grid.tileToScreen(obj.x - 0.5, obj.y - 0.5);
    const rawRight = this.grid.tileToScreen(obj.x + obj.width - 0.5, obj.y - 0.5);
    const rawBottom = this.grid.tileToScreen(obj.x + obj.width - 0.5, obj.y + obj.height - 0.5);
    const rawLeft = this.grid.tileToScreen(obj.x - 0.5, obj.y + obj.height - 0.5);

    // Inset slightly so buildings have neat walkways & don't clip adjacent curbs
    const inset = 0.04;
    const toLocal = (p: Pt): Pt => ({
      x: (p.x - anchor.x) * (1 - inset) + (halfW * 0),
      y: (p.y - anchor.y) * (1 - inset) + (halfH * 0),
    });

    return {
      anchor,
      top: toLocal(rawTop),
      right: toLocal(rawRight),
      bottom: toLocal(rawBottom),
      left: toLocal(rawLeft),
    };
  }

  private drawSoftGroundShadow(g: Graphics, left: Pt, bottom: Pt, right: Pt, top: Pt, castScale = 1.0): void {
    // 3-layer soft painterly penumbra cast shadow (Attack on Titan directional sun)
    const sx = 28 * castScale;
    const sy = 13 * castScale;

    // Outer soft penumbra
    g.poly([
      right.x + 2, right.y + 1,
      right.x + sx + 10, right.y + sy + 3,
      bottom.x + sx + 5, bottom.y + sy + 8,
      left.x + sx * 0.42 - 3, left.y + sy + 5,
      left.x - 4, left.y + 3,
      bottom.x, bottom.y + 5,
    ]);
    g.fill({ color: 0x1c1824, alpha: 0.10 });

    // Mid core cast shadow
    g.poly([
      right.x, right.y,
      right.x + sx + 3, right.y + sy,
      bottom.x + sx - 1, bottom.y + sy + 4,
      left.x + sx * 0.5, left.y + sy + 2,
      bottom.x, bottom.y + 2,
    ]);
    g.fill({ color: 0x1a151c, alpha: 0.18 });

    // Tight dark ambient occlusion crease where stone foundation meets cobblestone
    g.poly([
      top.x, top.y + 1,
      right.x + 3.5, right.y + 2.5,
      bottom.x, bottom.y + 4.5,
      left.x - 3, left.y + 2.5,
    ]);
    g.fill({ color: 0x15110d, alpha: 0.34 });
  }

  /** Draws a detailed isometric roof with layered tile courses, eaves shadow & ridge beam. */
  private drawPitchedRoof(
    g: Graphics,
    left: Pt,
    bottom: Pt,
    right: Pt,
    top: Pt,
    wallH: number,
    roofH: number,
    roofLight: number,
    roofDark: number,
    tileLineColor: number,
    overhang = 1.07
  ): { ridgeFront: Pt; ridgeBack: Pt } {
    const scalePt = (p: Pt): Pt => ({ x: p.x * overhang, y: p.y * overhang });
    const eL = lift(scalePt(left), wallH);
    const eB = lift(scalePt(bottom), wallH);
    const eR = lift(scalePt(right), wallH);
    const eT = lift(scalePt(top), wallH);

    // Ridge runs along the Left-Bottom <-> Top-Right axis (classic Shiganshina gable facing SW/NE)
    const ridgeFront = lift(lerpPt(eL, eB, 0.5), roofH);
    const ridgeBack = lift(lerpPt(eT, eR, 0.5), roofH);

    // Back-left sunlit slope (eT -> eL -> ridgeFront -> ridgeBack)
    quad(g, eT, eL, ridgeFront, ridgeBack, roofLight, 1, INK, 1.35);
    // Warm sunlit upper-ridge glow band on left slope
    quad(
      g,
      lerpPt(eT, ridgeBack, 0.55),
      lerpPt(eL, ridgeFront, 0.55),
      ridgeFront,
      ridgeBack,
      0xffe4b8,
      0.16
    );

    // Front-right shaded slope (eB -> eR -> ridgeBack -> ridgeFront)
    quad(g, eB, eR, ridgeBack, ridgeFront, roofDark, 1, INK, 1.35);
    // Painterly tonal gradient: subtle warm light near ridge, deep cool shade near lower eaves
    quad(
      g,
      lerpPt(eB, ridgeFront, 0.62),
      lerpPt(eR, ridgeBack, 0.62),
      ridgeBack,
      ridgeFront,
      0xf5caa0,
      0.11
    );
    quad(
      g,
      eB,
      eR,
      lerpPt(eR, ridgeBack, 0.34),
      lerpPt(eB, ridgeFront, 0.34),
      0x18131d,
      0.16
    );

    // Front gable triangle (eL -> eB -> ridgeFront) with timber plaster infill
    g.poly([eL.x, eL.y, eB.x, eB.y, ridgeFront.x, ridgeFront.y]);
    g.fill({ color: 0xe9dec8 });
    g.stroke({ color: INK, width: 1.4 });

    // Authentic Nördlingen / Shiganshina Fachwerk gable timbering (king-post, collar beam, diagonal braces)
    const gableBaseMid = lerpPt(eL, eB, 0.5);
    const gMidL = lerpPt(eL, ridgeFront, 0.52);
    const gMidR = lerpPt(eB, ridgeFront, 0.52);
    const gLowL = lerpPt(eL, eB, 0.25);
    const gLowR = lerpPt(eL, eB, 0.75);
    g.moveTo(gableBaseMid.x, gableBaseMid.y).lineTo(ridgeFront.x, ridgeFront.y);
    g.moveTo(gMidL.x, gMidL.y).lineTo(gMidR.x, gMidR.y);
    g.moveTo(gLowL.x, gLowL.y).lineTo(gMidL.x, gMidL.y);
    g.moveTo(gLowR.x, gLowR.y).lineTo(gMidR.x, gMidR.y);
    g.moveTo(gLowL.x, gLowL.y).lineTo(lerpPt(gableBaseMid, ridgeFront, 0.52).x, lerpPt(gableBaseMid, ridgeFront, 0.52).y);
    g.moveTo(gLowR.x, gLowR.y).lineTo(lerpPt(gableBaseMid, ridgeFront, 0.52).x, lerpPt(gableBaseMid, ridgeFront, 0.52).y);
    g.stroke({ color: 0x4f3524, width: 1.85, alpha: 0.92 });

    // Attic gable window
    const winCenter = lerpPt(gableBaseMid, ridgeFront, 0.45);
    g.rect(winCenter.x - 4, winCenter.y - 5, 8, 9);
    g.fill({ color: 0x3b4d5e });
    g.stroke({ color: 0x4d3423, width: 1.3 });
    g.moveTo(winCenter.x, winCenter.y - 5).lineTo(winCenter.x, winCenter.y + 4);
    g.moveTo(winCenter.x - 4, winCenter.y - 0.5).lineTo(winCenter.x + 4, winCenter.y - 0.5);
    g.stroke({ color: 0x5c3f2a, width: 0.9 });

    // Shingled / clay tile courses on both visible slopes
    const courses = 6;
    for (let i = 1; i < courses; i++) {
      const t = i / courses;
      // Right slope horizontal course
      const rA = lerpPt(eB, ridgeFront, t);
      const rB = lerpPt(eR, ridgeBack, t);
      g.moveTo(rA.x, rA.y).lineTo(rB.x, rB.y);
      g.stroke({ color: tileLineColor, width: 1.0, alpha: 0.55 });

      // Left slope horizontal course
      const lA = lerpPt(eL, ridgeFront, t);
      const lB = lerpPt(eT, ridgeBack, t);
      g.moveTo(lA.x, lA.y).lineTo(lB.x, lB.y);
      g.stroke({ color: tileLineColor, width: 0.9, alpha: 0.4 });

      // Vertical shingle joints along the right slope
      const segs = 7;
      for (let s = 1; s < segs; s++) {
        const st = (s + (i % 2 === 0 ? 0.0 : 0.45)) / segs;
        if (st >= 0.96) continue;
        const pTop = lerpPt(rA, rB, st);
        const rA2 = lerpPt(eB, ridgeFront, (i - 1) / courses);
        const rB2 = lerpPt(eR, ridgeBack, (i - 1) / courses);
        const pBot = lerpPt(rA2, rB2, st);
        g.moveTo(pTop.x, pTop.y).lineTo(pBot.x, pBot.y);
        g.stroke({ color: tileLineColor, width: 0.75, alpha: 0.35 });
        // Hand-painted weathered individual tile variation (subtle warm ochre or shaded patina)
        const tileHash = ((i * 37 + s * 73 + Math.round(eB.x)) & 15);
        if (tileHash === 2 || tileHash === 9) {
          const st2 = Math.min(0.98, st + 0.11);
          const pTop2 = lerpPt(rA, rB, st2);
          const pBot2 = lerpPt(rA2, rB2, st2);
          quad(g, pBot, pBot2, pTop2, pTop, tileHash === 2 ? 0xf6c98e : 0x1b161e, tileHash === 2 ? 0.14 : 0.13);
        }
      }
    }

    // Thick wooden gable bargeboards
    g.moveTo(eL.x, eL.y).lineTo(ridgeFront.x, ridgeFront.y).lineTo(eB.x, eB.y);
    g.stroke({ color: 0x4f3523, width: 2.8 });

    // Roof ridge cap beam
    g.moveTo(ridgeFront.x, ridgeFront.y).lineTo(ridgeBack.x, ridgeBack.y);
    g.stroke({ color: 0x4f3523, width: 3.0 });
    g.moveTo(ridgeFront.x, ridgeFront.y - 1).lineTo(ridgeBack.x, ridgeBack.y - 1);
    g.stroke({ color: 0xd9a882, width: 1.0, alpha: 0.5 });

    return { ridgeFront, ridgeBack };
  }

  /** Draws half-timber fachwerk beams, stone plinth, windows, shutters & flower boxes on a wall face. */
  private drawHalfTimberWall(
    g: Graphics,
    nightGlow: Graphics,
    pA: Pt,
    pB: Pt,
    wallH: number,
    wallColor: number,
    plinthH: number,
    shutterColor: number,
    withDoor: boolean,
    withIvy: boolean
  ): void {
    const topA = lift(pA, wallH);
    const topB = lift(pB, wallH);
    const plA = lift(pA, plinthH);
    const plB = lift(pB, plinthH);

    // Main plaster wall
    quad(g, plA, plB, topB, topA, wallColor, 1, INK, 1.25);

    // Painterly anime architectural shading:
    // 1. Soft under-eave cast shadow from overhanging roof
    const eaveShadeA = lift(pA, wallH - 7.5);
    const eaveShadeB = lift(pB, wallH - 7.5);
    quad(g, eaveShadeA, eaveShadeB, topB, topA, 0x261d1c, 0.22);

    // 2. Subtle warm weathering wash near stone plinth base
    const baseWashA = lift(pA, plinthH + 8);
    const baseWashB = lift(pB, plinthH + 8);
    quad(g, plA, plB, baseWashB, baseWashA, 0x6b563c, 0.11);

    // Stone masonry foundation plinth
    quad(g, pA, pB, plB, plA, 0x8b8378, 1, INK, 1.2);
    for (let i = 1; i <= 5; i++) {
      const t = i / 6;
      const b0 = lerpPt(pA, pB, t);
      const b1 = lerpPt(plA, plB, t);
      g.moveTo(b0.x, b0.y).lineTo(b1.x, b1.y);
      g.stroke({ color: 0x565049, width: 0.9, alpha: 0.6 });
    }

    // Horizontal mid-story timber beam
    const midA = lerpPt(plA, topA, 0.5);
    const midB = lerpPt(plB, topB, 0.5);
    const beamColor = 0x5c3e29;

    // Subtle overhang drop shadow directly beneath mid-story timber beam
    quad(
      g,
      { x: midA.x, y: midA.y + 3.2 },
      { x: midB.x, y: midB.y + 3.2 },
      midB,
      midA,
      0x241a15,
      0.18
    );

    g.moveTo(midA.x, midA.y).lineTo(midB.x, midB.y);
    g.moveTo(plA.x, plA.y).lineTo(plB.x, plB.y);
    g.moveTo(topA.x, topA.y).lineTo(topB.x, topB.y);
    g.stroke({ color: beamColor, width: 2.3 });

    // Vertical posts + diagonal fachwerk braces
    const bays = 3;
    for (let i = 0; i <= bays; i++) {
      const t = i / bays;
      const bot = lerpPt(plA, plB, t);
      const top = lerpPt(topA, topB, t);
      g.moveTo(bot.x, bot.y).lineTo(top.x, top.y);
      g.stroke({ color: beamColor, width: i === 0 || i === bays ? 2.6 : 1.8 });

      // Diagonal corner braces on outer upper bays
      if (i === 0 || i === bays - 1) {
        const m0 = lerpPt(midA, midB, t);
        const m1 = lerpPt(midA, midB, (i + 1) / bays);
        const t0 = lerpPt(topA, topB, t);
        const t1 = lerpPt(topA, topB, (i + 1) / bays);
        if (i === 0) {
          g.moveTo(m0.x, m0.y).lineTo(t1.x, t1.y);
        } else {
          g.moveTo(m1.x, m1.y).lineTo(t0.x, t0.y);
        }
        g.stroke({ color: beamColor, width: 1.3, alpha: 0.85 });
      }
    }

    // Upper floor windows (2 per face) with wooden shutters & flower boxes
    const winPositions = [0.28, 0.72];
    for (const wt of winPositions) {
      this.drawIsoWindow(g, nightGlow, midA, midB, topA, topB, wt, shutterColor, true);
    }

    // Ground floor: arched oak door + window, or 2 windows
    if (withDoor) {
      const d0 = lerpPt(pA, pB, 0.36);
      const d1 = lerpPt(pA, pB, 0.62);
      const dTop0 = lift(d0, plinthH + (wallH - plinthH) * 0.42);
      const dTop1 = lift(d1, plinthH + (wallH - plinthH) * 0.42);
      // Stone door frame
      quad(g, d0, d1, dTop1, dTop0, 0x999083, 1, INK, 1.2);
      // Recessed oak door
      const in0 = lerpPt(d0, d1, 0.14);
      const in1 = lerpPt(d0, d1, 0.86);
      const inT0 = lift(in0, plinthH + (wallH - plinthH) * 0.37);
      const inT1 = lift(in1, plinthH + (wallH - plinthH) * 0.37);
      quad(g, in0, in1, inT1, inT0, 0x6b472d, 1, INK, 1.0);
      // Iron hinge straps & handle
      const h0 = lerpPt(in0, inT0, 0.35);
      const h1 = lerpPt(in1, inT1, 0.35);
      g.moveTo(h0.x, h0.y).lineTo(lerpPt(h0, h1, 0.65).x, lerpPt(h0, h1, 0.65).y);
      g.stroke({ color: 0x2a2725, width: 1.3 });
      // Stone threshold step
      const step0 = { x: d0.x - 2, y: d0.y + 3 };
      const step1 = { x: d1.x - 2, y: d1.y + 3 };
      quad(g, d0, d1, step1, step0, 0xb5ac9b, 1, INK, 0.9);
    } else {
      this.drawIsoWindow(g, nightGlow, plA, plB, midA, midB, 0.5, shutterColor, false);
    }

    // Optional climbing ivy vines
    if (withIvy) {
      for (let i = 0; i < 9; i++) {
        const t = 0.08 + (i / 9) * 0.32;
        const h = plinthH + (i / 9) * (wallH - plinthH) * 0.85;
        const p = lift(lerpPt(pA, pB, t), h);
        g.circle(p.x + Math.sin(i * 1.7) * 3, p.y, 2.8 + (i % 2));
        g.fill({ color: i % 2 === 0 ? 0x4a7a38 : 0x629647, alpha: 0.92 });
      }
    }
  }

  private drawIsoWindow(
    g: Graphics,
    nightGlow: Graphics,
    bA: Pt,
    bB: Pt,
    tA: Pt,
    tB: Pt,
    uCenter: number,
    shutterColor: number,
    withFlowers: boolean
  ): void {
    const hw = 0.095;
    const v0 = 0.22;
    const v1 = 0.78;
    const pt = (u: number, v: number): Pt => {
      const bot = lerpPt(bA, bB, u);
      const top = lerpPt(tA, tB, u);
      return lerpPt(bot, top, v);
    };

    const w0 = pt(uCenter - hw, v0);
    const w1 = pt(uCenter + hw, v0);
    const w2 = pt(uCenter + hw, v1);
    const w3 = pt(uCenter - hw, v1);

    // Left & right shutters
    const sL0 = pt(uCenter - hw - 0.055, v0);
    const sL3 = pt(uCenter - hw - 0.055, v1);
    quad(g, sL0, w0, w3, sL3, shutterColor, 1, INK, 0.9);

    const sR1 = pt(uCenter + hw + 0.055, v0);
    const sR2 = pt(uCenter + hw + 0.055, v1);
    quad(g, w1, sR1, sR2, w2, shutterColor, 1, INK, 0.9);

    // Window pane glass (cool sky reflection in daylight)
    quad(g, w0, w1, w2, w3, 0x3b5368, 1, 0x452f1f, 1.2);
    // Warm golden night glow overlay (controlled by AtmosphereLayer)
    quad(nightGlow, w0, w1, w2, w3, 0xffcc66, 0.95);

    // Mullion crossbars
    const mTop = lerpPt(w3, w2, 0.5);
    const mBot = lerpPt(w0, w1, 0.5);
    const mL = lerpPt(w0, w3, 0.5);
    const mR = lerpPt(w1, w2, 0.5);
    g.moveTo(mTop.x, mTop.y).lineTo(mBot.x, mBot.y);
    g.moveTo(mL.x, mL.y).lineTo(mR.x, mR.y);
    g.stroke({ color: 0x4d3423, width: 0.9 });

    // Flower box under upper windows
    if (withFlowers) {
      const fb0 = pt(uCenter - hw - 0.02, v0 - 0.09);
      const fb1 = pt(uCenter + hw + 0.02, v0 - 0.09);
      const fb2 = pt(uCenter + hw + 0.02, v0 + 0.03);
      const fb3 = pt(uCenter - hw - 0.02, v0 + 0.03);
      quad(g, fb0, fb1, fb2, fb3, 0x6b472b, 1, INK, 0.8);
      for (let f = 0; f < 4; f++) {
        const fp = lerpPt(fb3, fb2, 0.18 + f * 0.22);
        g.circle(fp.x, fp.y - 1.5, 2.2);
        g.fill({ color: f % 2 === 0 ? 0x4e8a3b : 0x5ca144 });
        g.circle(fp.x, fp.y - 2.3, 1.3);
        g.fill({ color: f % 3 === 0 ? 0xe85a4f : 0xf4c95d });
      }
    }
  }

  private drawChimney(g: Graphics, base: Pt, height: number): Pt {
    const w = 6.5;
    const h = 3.5;
    const cL = { x: base.x - w, y: base.y };
    const cB = { x: base.x, y: base.y + h };
    const cR = { x: base.x + w, y: base.y };
    const cT = { x: base.x, y: base.y - h };

    quad(g, cL, cB, lift(cB, height), lift(cL, height), 0xa89b89, 1, INK, 1.1);
    quad(g, cB, cR, lift(cR, height), lift(cB, height), 0x877b6c, 1, INK, 1.1);
    quad(
      g,
      lift(cT, height),
      lift(cR, height),
      lift(cB, height),
      lift(cL, height),
      0x6b6155,
      1,
      INK,
      1.1
    );
    // Chimney flue dark interior
    g.ellipse(base.x, base.y - height, 3.6, 1.8);
    g.fill({ color: 0x26211e });
    return { x: base.x, y: base.y - height - 2 };
  }

  private drawBarrelAndWood(g: Graphics, pos: Pt): void {
    // Oak barrel
    g.roundRect(pos.x - 4.5, pos.y - 10, 9, 10, 3);
    g.fill({ color: 0x875a36 });
    g.stroke({ color: INK, width: 1 });
    g.ellipse(pos.x, pos.y - 10, 4.5, 2);
    g.fill({ color: 0xa17047 });
    g.stroke({ color: INK, width: 0.9 });
    // Iron barrel hoops
    g.moveTo(pos.x - 4.5, pos.y - 7).lineTo(pos.x + 4.5, pos.y - 7);
    g.moveTo(pos.x - 4.5, pos.y - 3).lineTo(pos.x + 4.5, pos.y - 3);
    g.stroke({ color: 0x383432, width: 1.1 });
  }

  private buildHouse(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const nightGlow = new Graphics();
    nightGlow.alpha = 0;

    const variant = (obj.variant ?? 0) % 4;
    const themes = [
      {
        wallL: 0xe2d6be,
        wallR: 0xc7b89c,
        roofL: 0x9b543f,
        roofR: 0x783e2d,
        tile: 0x54291d,
        shutter: 0x593d28,
        wallH: 54,
        roofH: 36,
        ivy: false,
        balcony: true,
      },
      {
        wallL: 0xd9c6a3,
        wallR: 0xbda884,
        roofL: 0x4d5a66,
        roofR: 0x38434d,
        tile: 0x242c33,
        shutter: 0x4f3622,
        wallH: 62,
        roofH: 38,
        ivy: false,
        balcony: true,
      },
      {
        wallL: 0xe5decb,
        wallR: 0xc9c0ab,
        roofL: 0xa65f44,
        roofR: 0x824731,
        tile: 0x5c3020,
        shutter: 0x4a5d42,
        wallH: 50,
        roofH: 34,
        ivy: true,
        balcony: false,
      },
      {
        wallL: 0xdccdb3,
        wallR: 0xbeb094,
        roofL: 0x8a453a,
        roofR: 0x693129,
        tile: 0x47201a,
        shutter: 0x543925,
        wallH: 56,
        roofH: 36,
        ivy: true,
        balcony: true,
      },
    ];
    const t = themes[variant];

    this.drawSoftGroundShadow(g, left, bottom, right, top);
    this.drawHalfTimberWall(g, nightGlow, left, bottom, t.wallH, t.wallL, 12, t.shutter, true, t.ivy);
    this.drawHalfTimberWall(g, nightGlow, bottom, right, t.wallH, t.wallR, 12, t.shutter, false, false);

    const { ridgeFront, ridgeBack } = this.drawPitchedRoof(
      g,
      left,
      bottom,
      right,
      top,
      t.wallH,
      t.roofH,
      t.roofL,
      t.roofR,
      t.tile
    );

    // Projecting 19th-century wooden balcony on upper story
    if (t.balcony) {
      this.drawBalcony(g, left, bottom, t.wallH * 0.56);
    }

    // Framed roof dormer window on front-left roof slope
    const dormBase = lerpPt(lift(lerpPt(left, bottom, 0.52), t.wallH + 6), ridgeFront, 0.42);
    this.drawDormer(g, nightGlow, dormBase, t.wallL, t.roofR);

    // Brick chimney with corbelled cap placed along the back-third of the ridge
    const chimBase = lerpPt(ridgeFront, ridgeBack, 0.72);
    const chimTop = this.drawChimney(g, { x: chimBase.x + 6, y: chimBase.y + 8 }, 18);

    // Side barrel prop by the corner
    this.drawBarrelAndWood(g, { x: bottom.x + 8, y: bottom.y - 2 });

    container.addChild(g, nightGlow);
    return {
      container,
      nightGlow,
      smokeAnchor: {
        x: anchor.x + chimTop.x,
        y: anchor.y + chimTop.y,
        intensity: 0.65,
      },
    };
  }

  private buildShop(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const nightGlow = new Graphics();
    nightGlow.alpha = 0;

    const variant = (obj.variant ?? 0) % 4;
    // 0: Bakery, 1: Blacksmith, 2: Apothecary, 3: Tavern
    const shopThemes = [
      { wallL: 0xf2e4c9, wallR: 0xd6c6a8, roofL: 0xc95b3c, roofR: 0x9c4028, tile: 0x6e2918, awning: 0xc74038, wallH: 52, roofH: 36 },
      { wallL: 0xaba295, wallR: 0x8c8478, roofL: 0x6e473b, roofR: 0x4f3229, tile: 0x331f19, awning: 0x5c4636, wallH: 48, roofH: 34 },
      { wallL: 0xeae5d8, wallR: 0xcbc5b6, roofL: 0x3c6966, roofR: 0x294c4a, tile: 0x1a3332, awning: 0x4d7a4f, wallH: 50, roofH: 34 },
      { wallL: 0xeddcb8, wallR: 0xcfb993, roofL: 0xb04135, roofR: 0x852d24, tile: 0x591b15, awning: 0xa33a2e, wallH: 58, roofH: 38 },
    ];
    const st = shopThemes[variant];

    this.drawSoftGroundShadow(g, left, bottom, right, top);
    this.drawHalfTimberWall(g, nightGlow, left, bottom, st.wallH, st.wallL, 14, 0x593a24, true, variant === 2);
    this.drawHalfTimberWall(g, nightGlow, bottom, right, st.wallH, st.wallR, 14, 0x593a24, false, variant === 2);

    // Striped shop awning on the front-right facade
    const awA = lift(lerpPt(bottom, right, 0.14), 24);
    const awB = lift(lerpPt(bottom, right, 0.84), 24);
    const awOutA = { x: awA.x + 11, y: awA.y + 8 };
    const awOutB = { x: awB.x + 11, y: awB.y + 8 };
    const stripes = 6;
    for (let i = 0; i < stripes; i++) {
      const t0 = i / stripes;
      const t1 = (i + 1) / stripes;
      quad(
        g,
        lerpPt(awA, awB, t0),
        lerpPt(awA, awB, t1),
        lerpPt(awOutA, awOutB, t1),
        lerpPt(awOutA, awOutB, t0),
        i % 2 === 0 ? st.awning : 0xf4ead5,
        1,
        INK,
        0.9
      );
    }

    // Hanging wrought-iron shop sign near front corner
    const signAnchor = lift(lerpPt(left, bottom, 0.85), 34);
    g.moveTo(signAnchor.x, signAnchor.y).lineTo(signAnchor.x - 10, signAnchor.y + 2);
    g.stroke({ color: 0x262321, width: 1.8 });
    g.roundRect(signAnchor.x - 14, signAnchor.y + 3, 11, 10, 2);
    g.fill({ color: 0xc29257 });
    g.stroke({ color: INK, width: 1.1 });
    // Sign icon emblem
    g.circle(signAnchor.x - 8.5, signAnchor.y + 8, 2.5);
    g.fill({ color: variant === 1 ? 0x3b3836 : 0xf7e3b2 });

    const { ridgeFront, ridgeBack } = this.drawPitchedRoof(
      g,
      left,
      bottom,
      right,
      top,
      st.wallH,
      st.roofH,
      st.roofL,
      st.roofR,
      st.tile
    );

    const chimBase = lerpPt(ridgeFront, ridgeBack, 0.65);
    const chimTop = this.drawChimney(g, { x: chimBase.x + 4, y: chimBase.y + 6 }, 20);

    // Blacksmith glowing hearth embers & anvil!
    let forgeAnchor: { x: number; y: number } | undefined;
    if (variant === 1) {
      const fPos = { x: bottom.x + 16, y: bottom.y - 6 };
      g.roundRect(fPos.x - 9, fPos.y - 12, 18, 12, 3);
      g.fill({ color: 0x5e5852 });
      g.stroke({ color: INK, width: 1.1 });
      g.ellipse(fPos.x, fPos.y - 5, 5.5, 3.8);
      g.fill({ color: 0xff6b1a });
      g.ellipse(fPos.x, fPos.y - 5, 3, 2);
      g.fill({ color: 0xffe066 });
      // Always-glowing forge aura
      nightGlow.circle(fPos.x, fPos.y - 6, 18);
      nightGlow.fill({ color: 0xff7b29, alpha: 0.35 });
      forgeAnchor = { x: anchor.x + fPos.x, y: anchor.y + fPos.y - 8 };
    } else {
      this.drawBarrelAndWood(g, { x: bottom.x + 10, y: bottom.y - 1 });
      this.drawBarrelAndWood(g, { x: bottom.x + 20, y: bottom.y - 6 });
    }

    container.addChild(g, nightGlow);
    return {
      container,
      nightGlow,
      forgeAnchor,
      smokeAnchor: {
        x: anchor.x + chimTop.x,
        y: anchor.y + chimTop.y,
        intensity: variant <= 1 ? 1.1 : 0.7,
      },
    };
  }

  private buildCivic(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const nightGlow = new Graphics();
    nightGlow.alpha = 0;

    const variant = (obj.variant ?? 0) % 4;
    const isGarrison = variant === 1;
    const wallH = isGarrison ? 62 : 66;
    const roofH = 40;

    this.drawSoftGroundShadow(g, left, bottom, right, top);
    this.drawHalfTimberWall(
      g,
      nightGlow,
      left,
      bottom,
      wallH,
      isGarrison ? 0xd9cfc0 : 0xe3dccb,
      22,
      0x3b4a59,
      true,
      false
    );
    this.drawHalfTimberWall(
      g,
      nightGlow,
      bottom,
      right,
      wallH,
      isGarrison ? 0xbab0a0 : 0xc4bca9,
      22,
      0x3b4a59,
      false,
      false
    );

    // Crimson & gold heraldic banners hanging on the facade
    for (const bt of [0.22, 0.78]) {
      const bTop = lift(lerpPt(left, bottom, bt), wallH - 12);
      g.poly([
        bTop.x - 4,
        bTop.y,
        bTop.x + 4,
        bTop.y,
        bTop.x + 4,
        bTop.y + 16,
        bTop.x,
        bTop.y + 20,
        bTop.x - 4,
        bTop.y + 16,
      ]);
      g.fill({ color: isGarrison ? 0x9c2828 : 0x3b5978 });
      g.stroke({ color: 0xe6c36e, width: 1.1 });
      g.circle(bTop.x, bTop.y + 8, 2.2);
      g.fill({ color: 0xe6c36e });
    }

    const { ridgeFront, ridgeBack } = this.drawPitchedRoof(
      g,
      left,
      bottom,
      right,
      top,
      wallH,
      roofH,
      isGarrison ? 0x993e32 : 0x48627a,
      isGarrison ? 0x702a21 : 0x324659,
      0x222f3d
    );

    // Central clock / bell spire on Town Hall (variant 0) or watch turret on Garrison HQ (variant 1)
    if (variant === 0 || variant === 1) {
      const spBase = lerpPt(ridgeFront, ridgeBack, 0.45);
      const tw = 11;
      const th = 22;
      g.rect(spBase.x - tw, spBase.y - th, tw * 2, th);
      g.fill({ color: 0xd6cbb6 });
      g.stroke({ color: INK, width: 1.3 });
      // Spire roof
      g.poly([
        spBase.x - tw - 3,
        spBase.y - th,
        spBase.x + tw + 3,
        spBase.y - th,
        spBase.x,
        spBase.y - th - 22,
      ]);
      g.fill({ color: isGarrison ? 0x8f372b : 0x3a5269 });
      g.stroke({ color: INK, width: 1.3 });
      // Golden clock dial on Town Hall
      if (variant === 0) {
        g.circle(spBase.x, spBase.y - th * 0.52, 6);
        g.fill({ color: 0xf7e7be });
        g.stroke({ color: 0x5c4328, width: 1.3 });
        g.moveTo(spBase.x, spBase.y - th * 0.52).lineTo(spBase.x, spBase.y - th * 0.52 - 4);
        g.moveTo(spBase.x, spBase.y - th * 0.52).lineTo(spBase.x + 3, spBase.y - th * 0.52 + 1);
        g.stroke({ color: INK, width: 1.1 });
      }
    }

    container.addChild(g, nightGlow);
    return { container, nightGlow };
  }

  /** Draws a projecting 19th-century European wooden balcony with corbels and railing. */
  private drawBalcony(g: Graphics, w0: Pt, w1: Pt, elevY: number): void {
    const b0 = lift(lerpPt(w0, w1, 0.28), elevY);
    const b1 = lift(lerpPt(w0, w1, 0.72), elevY);
    const outX = -6;
    const outY = 3.5;
    const f0 = { x: b0.x + outX, y: b0.y + outY };
    const f1 = { x: b1.x + outX, y: b1.y + outY };

    // Shadow under balcony floor
    quad(g, { x: b0.x, y: b0.y + 4 }, { x: b1.x, y: b1.y + 4 }, { x: f1.x, y: f1.y + 4 }, { x: f0.x, y: f0.y + 4 }, 0x1a140f, 0.32);
    // Timber corbel brackets
    for (const frac of [0.15, 0.5, 0.85]) {
      const wb = lerpPt(b0, b1, frac);
      const fb = lerpPt(f0, f1, frac);
      g.poly([wb.x, wb.y + 6, wb.x, wb.y, fb.x, fb.y + 1]);
      g.fill(0x473424);
      g.stroke({ color: INK, width: 0.75 });
    }
    // Balcony timber deck
    quad(g, b0, b1, f1, f0, 0x6b4e36, 1, INK, 0.9);
    // Front fascia
    quad(g, f0, f1, { x: f1.x, y: f1.y + 2.5 }, { x: f0.x, y: f0.y + 2.5 }, 0x4a3423, 1, INK, 0.8);

    // Wooden railing posts & top handrail
    const railH = 9;
    const r0 = lift(f0, railH);
    const r1 = lift(f1, railH);
    for (let i = 0; i <= 5; i++) {
      const t = i / 5;
      const pBot = lerpPt(f0, f1, t);
      const pTop = lerpPt(r0, r1, t);
      g.moveTo(pBot.x, pBot.y).lineTo(pTop.x, pTop.y);
      g.stroke({ color: 0x4d3726, width: i === 0 || i === 5 ? 1.6 : 1.0 });
    }
    // Side returns
    g.moveTo(b0.x, b0.y - railH).lineTo(r0.x, r0.y).lineTo(r1.x, r1.y).lineTo(b1.x, b1.y - railH);
    g.stroke({ color: 0x3b291b, width: 1.7 });
  }

  /** Draws a framed dormer window protruding from a pitched roof. */
  private drawDormer(g: Graphics, nightGlow: Graphics, center: Pt, wallCol: number, roofCol: number): void {
    const w = 7.5;
    const h = 10;
    const x = center.x;
    const y = center.y;
    // Dormer side cheek
    g.poly([x + w * 0.5, y, x + w * 1.15, y - 3, x + w * 1.15, y - h - 1, x + w * 0.5, y - h]);
    g.fill(0xb8aa90);
    g.stroke({ color: INK, width: 0.85 });
    // Dormer front wall
    g.rect(x - w * 0.5, y - h, w, h);
    g.fill(wallCol);
    g.stroke({ color: INK, width: 0.9 });
    // Window pane
    g.rect(x - 2.3, y - h + 2.4, 4.6, 5.2);
    g.fill(0x28323b);
    g.stroke({ color: 0x4a3524, width: 0.8 });
    nightGlow.rect(x - 2.1, y - h + 2.6, 4.2, 4.8);
    nightGlow.fill({ color: 0xffc864, alpha: 0.95 });
    // Mini pitched gable cap
    g.poly([x - w * 0.68, y - h + 1, x, y - h - 5.5, x + w * 0.68, y - h + 1]);
    g.fill(roofCol);
    g.stroke({ color: INK, width: 1.0 });
  }

  /**
   * Draws monumental weathered ashlar limestone masonry for Wall Maria fortifications:
   * dark weathered base plinth, staggered stone block courses with tonal variation,
   * vertical rainwater weathering streaks, and corbelled parapet overhang.
   */
  private drawFortressMasonryFace(
    g: Graphics,
    p0: Pt,
    p1: Pt,
    h: number,
    tones: number[],
    mortarColor: number,
    rows: number,
    cols: number,
    isShadedFace: boolean
  ): void {
    const top0 = lift(p0, h);
    const top1 = lift(p1, h);

    // Base face fill
    quad(g, p0, p1, top1, top0, tones[0], 1, INK, 1.5);

    // Individual staggered ashlar limestone blocks
    for (let r = 0; r < rows; r++) {
      const f0 = r / rows;
      const f1 = (r + 1) / rows;
      const offset = r % 2 === 0 ? 0 : 0.45 / cols;
      for (let c = 0; c < cols; c++) {
        const u0 = Math.max(0, c / cols - (c === 0 ? 0 : offset));
        const u1 = Math.min(1, (c + 1) / cols - offset);
        if (u1 - u0 < 0.04) continue;
        const b0 = lift(lerpPt(p0, p1, u0), h * f0);
        const b1 = lift(lerpPt(p0, p1, u1), h * f0);
        const t1 = lift(lerpPt(p0, p1, u1), h * f1);
        const t0 = lift(lerpPt(p0, p1, u0), h * f1);
        const tone = tones[(r * 7 + c * 13) % tones.length];
        quad(g, b0, b1, t1, t0, tone, 0.85, mortarColor, 0.75);
      }
    }

    // Heavy stepped dark limestone plinth at ground level (bottom 14%)
    const plH = h * 0.14;
    quad(g, p0, p1, lift(p1, plH), lift(p0, plH), isShadedFace ? 0x6b665d : 0x7f796e, 0.88, INK, 1.1);

    // Subtle vertical rainwater & age weathering streaks descending from parapet
    for (let s = 1; s < cols; s++) {
      const u = (s + 0.3) / cols;
      const topS = lift(lerpPt(p0, p1, u), h * 0.94);
      const botS = lift(lerpPt(p0, p1, u), h * (0.48 + ((s * 17) % 30) / 100));
      g.moveTo(topS.x, topS.y).lineTo(botS.x, botS.y);
      g.stroke({ color: 0x3d3830, width: 2.2, alpha: 0.14 });
    }

    // Corbelled parapet ledge & deep shadow under top overhang
    const ledgeH = h * 0.92;
    quad(g, lift(p0, ledgeH - 4), lift(p1, ledgeH - 4), lift(p1, ledgeH), lift(p0, ledgeH), 0x241f1a, 0.36);
    quad(g, lift(p0, ledgeH), lift(p1, ledgeH), top1, top0, isShadedFace ? 0xb4ab99 : 0xcfc7b6, 0.92, INK, 1.1);
  }

  private buildWallMaria(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const h = 165;

    // Massive sweeping fortress shadow across northern Shiganshina lane
    this.drawSoftGroundShadow(g, left, bottom, right, top, 2.4);

    const tT = lift(top, h);
    const tR = lift(right, h);
    const tB = lift(bottom, h);
    const tL = lift(left, h);

    const lightTones = [0xd4c09b, 0xc9b48d, 0xdccaa6, 0xbfa981];
    const shadeTones = [0xa99470, 0x9d8864, 0xb39e7a, 0x917c59];

    const colsL = Math.max(4, Math.round(obj.height * 3));
    const colsR = Math.max(4, Math.round(obj.width * 3));

    this.drawFortressMasonryFace(g, left, bottom, h, lightTones, 0x5d564b, 11, colsL, false);
    this.drawFortressMasonryFace(g, bottom, right, h, shadeTones, 0x4b453c, 11, colsR, true);

    // Wall-top stone rampart walkway + iron cannon rail tracks
    quad(g, tT, tR, tB, tL, 0xd6cfc0, 1, INK, 1.5);
    const rail0 = lerpPt(tL, tT, 0.5);
    const rail1 = lerpPt(tB, tR, 0.5);
    g.moveTo(rail0.x, rail0.y).lineTo(rail1.x, rail1.y);
    g.stroke({ color: 0x4a4641, width: 1.6, alpha: 0.75 });

    // Sculpted 3D chamfered stone buttress piers along sunlit face
    const buttressPositions = obj.width >= 3 ? [0.18, 0.5, 0.82] : [0.5];
    for (const bt of buttressPositions) {
      const p0 = lerpPt(left, bottom, Math.max(0.04, bt - 0.065));
      const p1 = lerpPt(left, bottom, Math.min(0.96, bt + 0.065));
      const out = { x: -5, y: 2.8 };
      const f0 = { x: p0.x + out.x, y: p0.y + out.y };
      const f1 = { x: p1.x + out.x, y: p1.y + out.y };
      const bh = h * 0.91;
      // Front face of buttress
      quad(g, f0, f1, lift(f1, bh), lift(f0, bh), 0xc2b9a8, 1, INK, 1.15);
      // Shaded side cheek of buttress
      quad(g, f1, p1, lift(p1, bh), lift(f1, bh), 0x8f8778, 1, INK, 1.0);
      // Sloped stone cap
      quad(g, lift(f0, bh), lift(f1, bh), lift(p1, bh + 5), lift(p0, bh + 5), 0xdad3c4, 1, INK, 1.0);
    }

    // Crenellated stone battlements (merlons) along both front top edges
    const merlonsL = Math.max(4, obj.height * 3);
    for (let i = 0; i < merlonsL; i++) {
      if (i % 2 === 1) continue;
      const m0 = lerpPt(tL, tB, i / merlonsL);
      const m1 = lerpPt(tL, tB, (i + 0.78) / merlonsL);
      quad(g, m0, m1, lift(m1, 9), lift(m0, 9), 0xdad3c4, 1, INK, 1.1);
    }
    const merlonsR = Math.max(4, obj.width * 3);
    for (let i = 0; i < merlonsR; i++) {
      if (i % 2 === 1) continue;
      const m0 = lerpPt(tB, tR, i / merlonsR);
      const m1 = lerpPt(tB, tR, (i + 0.78) / merlonsR);
      quad(g, m0, m1, lift(m1, 9), lift(m0, 9), 0xb8b09f, 1, INK, 1.1);
    }

    container.addChild(g);
    return { container };
  }

  private buildWallTower(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const h = 192;
    this.drawSoftGroundShadow(g, left, bottom, right, top, 2.7);

    const tT = lift(top, h);
    const tR = lift(right, h);
    const tB = lift(bottom, h);
    const tL = lift(left, h);

    const lightTones = [0xd1bc97, 0xc6b089, 0xd8c6a2, 0xbaa47d];
    const shadeTones = [0xa48f6c, 0x988360, 0xae9975, 0x8c7856];

    this.drawFortressMasonryFace(g, left, bottom, h, lightTones, 0x595247, 13, 5, false);
    this.drawFortressMasonryFace(g, bottom, right, h, shadeTones, 0x474138, 13, 5, true);
    quad(g, tT, tR, tB, tL, 0xd4cdbe, 1, INK, 1.5);

    // Stone-framed recessed embrasure arrow slits
    for (const f of [0.34, 0.56, 0.76]) {
      const sL = lift(lerpPt(left, bottom, 0.5), h * f);
      g.rect(sL.x - 2.6, sL.y - 8, 5.2, 13);
      g.fill(0x8e8678);
      g.rect(sL.x - 1.5, sL.y - 6.5, 3, 10);
      g.fill(0x211d19);

      const sR = lift(lerpPt(bottom, right, 0.5), h * f);
      g.rect(sR.x - 2.6, sR.y - 8, 5.2, 13);
      g.fill(0x787165);
      g.rect(sR.x - 1.5, sR.y - 6.5, 3, 10);
      g.fill(0x1b1814);
    }

    // Garrison Regiment Crimson-Rose Banner hanging from upper parapet
    const banTop = lift(lerpPt(left, bottom, 0.5), h * 0.86);
    g.poly([
      banTop.x - 5.5, banTop.y,
      banTop.x + 5.5, banTop.y,
      banTop.x + 5.5, banTop.y + 22,
      banTop.x, banTop.y + 27,
      banTop.x - 5.5, banTop.y + 22,
    ]);
    g.fill(0x7d322e);
    g.stroke({ color: INK, width: 1.0 });
    // Twin rose emblem silhouette
    g.circle(banTop.x - 1.8, banTop.y + 9, 2.0);
    g.circle(banTop.x + 1.8, banTop.y + 13, 2.0);
    g.fill(0xe8dec8);

    // Battlements around tower crown
    for (let i = 0; i < 4; i++) {
      if (i % 2 === 1) continue;
      const m0 = lerpPt(tL, tB, i / 4);
      const m1 = lerpPt(tL, tB, (i + 0.78) / 4);
      quad(g, m0, m1, lift(m1, 10), lift(m0, 10), 0xdad3c4, 1, INK, 1.1);
      const r0 = lerpPt(tB, tR, i / 4);
      const r1 = lerpPt(tB, tR, (i + 0.78) / 4);
      quad(g, r0, r1, lift(r1, 10), lift(r0, 10), 0xb8b09f, 1, INK, 1.1);
    }

    // Detailed rail-mounted Garrison Wall Cannon on top platform
    const pCenter = lerpPt(tT, tB, 0.5);
    // Wooden artillery carriage & iron wheels
    g.roundRect(pCenter.x - 7, pCenter.y - 6, 14, 7, 1.5);
    g.fill(0x5c402a);
    g.stroke({ color: INK, width: 1.0 });
    g.circle(pCenter.x - 4, pCenter.y + 1, 3.2);
    g.circle(pCenter.x + 4, pCenter.y + 1, 3.2);
    g.fill(0x363432);
    // Heavy cast-iron cannon barrel
    g.moveTo(pCenter.x - 4, pCenter.y - 4).lineTo(pCenter.x + 15, pCenter.y - 12);
    g.stroke({ color: 0x2a2928, width: 6.0 });
    g.moveTo(pCenter.x - 3, pCenter.y - 5).lineTo(pCenter.x + 14, pCenter.y - 13);
    g.stroke({ color: 0x52504d, width: 1.6 });

    container.addChild(g);
    return { container };
  }

  private buildGate(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const h = 162;
    this.drawSoftGroundShadow(g, left, bottom, right, top, 2.5);

    const tT = lift(top, h);
    const tR = lift(right, h);
    const tB = lift(bottom, h);
    const tL = lift(left, h);

    const lightTones = [0xd3be99, 0xc8b38c, 0xdac8a4, 0xbda780];
    const shadeTones = [0xa7926e, 0x9b8662, 0xb19c78, 0x8f7b58];

    this.drawFortressMasonryFace(g, left, bottom, h, lightTones, 0x5a5348, 11, 7, false);
    this.drawFortressMasonryFace(g, bottom, right, h, shadeTones, 0x484239, 11, 5, true);
    quad(g, tT, tR, tB, tL, 0xd5cebf, 1, INK, 1.5);

    // Monumental vaulted stone gate archway on front-left wall
    const a0 = lerpPt(left, bottom, 0.22);
    const a1 = lerpPt(left, bottom, 0.78);
    const aMid = lerpPt(a0, a1, 0.5);
    const archH = 54;
    const shoulderH = 38;

    // Authentic Attack on Titan red-brick lower gatehouse facade flanking the Inner Gate
    const bH = 44;
    const bL = left;
    const bR = bottom;
    quad(g, bL, bR, lift(bR, bH), lift(bL, bH), 0x8d4938, 1, INK, 1.1);
    // Horizontal brick mortar courses + stone cornice cap
    for (let bi = 1; bi <= 5; bi++) {
      const yOff = (bH * bi) / 6;
      const p0 = lift(bL, yOff);
      const p1 = lift(bR, yOff);
      g.moveTo(p0.x, p0.y).lineTo(p1.x, p1.y);
      g.stroke({ color: 0x5c2d21, width: 0.75, alpha: 0.55 });
    }
    quad(g, lift(bL, bH), lift(bR, bH), lift(bR, bH + 4), lift(bL, bH + 4), 0xc9b48d, 1, INK, 0.95);

    // Iconic Golden Wall Maria Shield Emblem carved directly above the Shiganshina gate arch
    const emb = lift(aMid, 78);
    g.poly([
      emb.x - 11, emb.y - 12,
      emb.x + 11, emb.y - 12,
      emb.x + 11, emb.y + 3,
      emb.x, emb.y + 13,
      emb.x - 11, emb.y + 3,
    ]);
    g.fill(0xb89352);
    g.stroke({ color: 0x4a3721, width: 1.4 });
    g.poly([
      emb.x - 8, emb.y - 9,
      emb.x + 8, emb.y - 9,
      emb.x + 8, emb.y + 1,
      emb.x, emb.y + 9,
      emb.x - 8, emb.y + 1,
    ]);
    g.fill(0xdcc288);
    // Relief crown silhouette inside Maria crest
    g.circle(emb.x, emb.y - 1, 4.2);
    g.fill(0x8e6b34);
    g.circle(emb.x - 0.8, emb.y - 1.8, 3.0);
    g.fill(0xebd49e);

    // Outer carved stone voussoir surround
    const s0 = lerpPt(left, bottom, 0.17);
    const s1 = lerpPt(left, bottom, 0.83);
    g.poly([
      s0.x, s0.y,
      s1.x, s1.y,
      s1.x, s1.y - shoulderH,
      aMid.x, aMid.y - archH - 8,
      s0.x, s0.y - shoulderH,
    ]);
    g.fill(0x9a896e);
    g.stroke({ color: INK, width: 1.2 });

    // Deep dark vaulted tunnel opening
    g.poly([
      a0.x, a0.y,
      a1.x, a1.y,
      a1.x, a1.y - shoulderH,
      aMid.x, aMid.y - archH,
      a0.x, a0.y - shoulderH,
    ]);
    g.fill(0x1b1815);
    g.stroke({ color: INK, width: 1.6 });

    // Heavy iron portcullis grille lowered across top half of arch
    for (let i = 1; i <= 6; i++) {
      const f = i / 7;
      const baseP = lerpPt(a0, a1, f);
      const archCurve = Math.sin(f * Math.PI) * (archH - shoulderH);
      const gTop = lift(baseP, shoulderH + archCurve - 2);
      const gBot = lift(baseP, 26);
      g.moveTo(gTop.x, gTop.y).lineTo(gBot.x, gBot.y);
      g.stroke({ color: 0x5c5853, width: 1.8 });
    }
    for (const barH of [30, 38]) {
      const bL = lift(a0, barH);
      const bR = lift(a1, barH);
      g.moveTo(bL.x, bL.y).lineTo(bR.x, bR.y);
      g.stroke({ color: 0x5c5853, width: 1.8 });
    }

    // Twin Garrison Regiment banners flanking the Inner Gate
    for (const frac of [0.11, 0.89]) {
      const bp = lift(lerpPt(left, bottom, frac), 76);
      g.poly([bp.x - 4.5, bp.y, bp.x + 4.5, bp.y, bp.x + 4.5, bp.y + 18, bp.x, bp.y + 23, bp.x - 4.5, bp.y + 18]);
      g.fill(0x7d322e);
      g.stroke({ color: INK, width: 0.9 });
      g.circle(bp.x, bp.y + 9, 2.2);
      g.fill(0xe8dec8);
    }

    // Top battlements over gatehouse
    for (let i = 0; i < 6; i++) {
      if (i % 2 === 1) continue;
      const m0 = lerpPt(tL, tB, i / 6);
      const m1 = lerpPt(tL, tB, (i + 0.78) / 6);
      quad(g, m0, m1, lift(m1, 10), lift(m0, 10), 0xdad3c4, 1, INK, 1.1);
    }

    container.addChild(g);
    return { container };
  }

  private buildMarketStall(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const variant = (obj.variant ?? 0) % 4;
    const canopyColors = [0xc23e36, 0x3b6796, 0x457d4b, 0xc78932];
    const canopy = canopyColors[variant];

    this.drawSoftGroundShadow(g, left, bottom, right, top);

    // Timber counter box
    const ch = 14;
    quad(g, left, bottom, lift(bottom, ch), lift(left, ch), 0x8a603b, 1, INK, 1.1);
    quad(g, bottom, right, lift(right, ch), lift(bottom, ch), 0x6e4a2b, 1, INK, 1.1);
    quad(g, lift(top, ch), lift(right, ch), lift(bottom, ch), lift(left, ch), 0xa8794d, 1, INK, 1.1);

    // Goods on counter (colorful produce/bread/cloth/spices)
    const goodsColors = [0xe8b55d, 0xd9483b, 0x6ba854, 0xf2d06b];
    for (let i = 0; i < 4; i++) {
      const gp = lift(lerpPt(lerpPt(left, top, 0.5), lerpPt(bottom, right, 0.5), 0.2 + i * 0.2), ch + 2);
      g.circle(gp.x, gp.y, 4.2);
      g.fill({ color: goodsColors[(variant + i) % goodsColors.length] });
      g.stroke({ color: INK, width: 0.8 });
    }

    // 4 wooden corner posts
    const ph = 32;
    for (const p of [left, bottom, right, top]) {
      g.moveTo(p.x, p.y).lineTo(p.x, p.y - ph);
      g.stroke({ color: 0x543822, width: 2.2 });
    }

    // Striped cloth canopy
    const cL = lift(left, ph - 2);
    const cB = lift(bottom, ph - 2);
    const cR = lift(right, ph + 4);
    const cT = lift(top, ph + 4);
    const stripes = 5;
    for (let i = 0; i < stripes; i++) {
      const t0 = i / stripes;
      const t1 = (i + 1) / stripes;
      quad(
        g,
        lerpPt(cL, cB, t0),
        lerpPt(cL, cB, t1),
        lerpPt(cT, cR, t1),
        lerpPt(cT, cR, t0),
        i % 2 === 0 ? canopy : 0xf5ecd8,
        1,
        INK,
        0.9
      );
    }

    container.addChild(g);
    return { container };
  }

  private buildFountain(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const water = new Graphics();

    // Soft shadow
    g.ellipse(4, 6, 44, 23);
    g.fill({ color: 0x161b22, alpha: 0.26 });

    // Outer carved octagonal stone basin
    g.ellipse(0, 2, 42, 21);
    g.fill({ color: 0x999184 });
    g.stroke({ color: INK, width: 1.4 });
    g.ellipse(0, -6, 42, 21);
    g.fill({ color: 0xd4cbb8 });
    g.stroke({ color: INK, width: 1.4 });

    // Inner sparkling turquoise water pool
    g.ellipse(0, -6, 34, 16);
    g.fill({ color: 0x3b96bd });
    g.stroke({ color: 0x70c7e6, width: 1.2 });

    // Central carved stone pedestal & upper bowl
    g.roundRect(-7, -28, 14, 22, 3);
    g.fill({ color: 0xc9c0ad });
    g.stroke({ color: INK, width: 1.2 });
    g.ellipse(0, -28, 15, 7.5);
    g.fill({ color: 0xded6c5 });
    g.stroke({ color: INK, width: 1.2 });
    g.ellipse(0, -28, 11, 5);
    g.fill({ color: 0x4fb3db });

    // Finial spout
    g.roundRect(-3.5, -40, 7, 13, 2);
    g.fill({ color: 0xd9d1c0 });
    g.stroke({ color: INK, width: 1.1 });

    container.addChild(g, water);
    return {
      container,
      fountainWater: water,
      fountainCenter: { x: anchor.x, y: anchor.y - 40 },
    };
  }

  private static treeTextureCache = new Map<string, Texture>();

  private getPainterlyTreeTexture(variant: number): Texture | null {
    const key = `aot_tree_v4_${variant}`;
    const cached = BuildingBuilder.treeTextureCache.get(key);
    if (cached) return cached;

    const canvas = document.createElement("canvas");
    const SS = 2;
    const w = 96;
    const h = 112;
    canvas.width = w * SS;
    canvas.height = h * SS;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;

    ctx.scale(SS, SS);
    const cx = w / 2;
    const baseY = h - 14;

    // Deterministic RNG
    let s = (variant + 1) * 9187 + 1337;
    const rnd = () => {
      s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
      return s / 4294967296;
    };

    // 1. Soft dappled anime ground shadow
    const shGrad = ctx.createRadialGradient(cx + 5, baseY + 3, 2, cx + 5, baseY + 3, variant === 1 ? 18 : 28);
    shGrad.addColorStop(0, "rgba(26, 33, 20, 0.42)");
    shGrad.addColorStop(0.65, "rgba(26, 33, 20, 0.22)");
    shGrad.addColorStop(1, "rgba(26, 33, 20, 0)");
    ctx.fillStyle = shGrad;
    ctx.beginPath();
    ctx.ellipse(cx + 5, baseY + 3, variant === 1 ? 18 : 28, variant === 1 ? 9 : 13, 0, 0, Math.PI * 2);
    ctx.fill();

    // 2. Gnarled bark trunk + root flare + visible inner branches
    const trunkH = variant === 1 ? 34 : 30;
    const trunkGrad = ctx.createLinearGradient(cx - 5, baseY, cx + 5, baseY);
    trunkGrad.addColorStop(0, "#7c5b3e");
    trunkGrad.addColorStop(0.45, "#5e432d");
    trunkGrad.addColorStop(1, "#3a281b");
    ctx.fillStyle = trunkGrad;
    ctx.beginPath();
    ctx.moveTo(cx - 6.5, baseY + 2);
    ctx.quadraticCurveTo(cx - 4, baseY - 6, cx - 3.2, baseY - trunkH);
    ctx.lineTo(cx + 3.0, baseY - trunkH);
    ctx.quadraticCurveTo(cx + 4.2, baseY - 6, cx + 6.8, baseY + 2);
    ctx.closePath();
    ctx.fill();

    // Subtle bark grain lines
    ctx.strokeStyle = "rgba(42, 27, 17, 0.45)";
    ctx.lineWidth = 0.8;
    for (let i = -2; i <= 2; i += 2) {
      ctx.beginPath();
      ctx.moveTo(cx + i, baseY);
      ctx.quadraticCurveTo(cx + i * 0.7, baseY - trunkH * 0.5, cx + i * 0.5, baseY - trunkH);
      ctx.stroke();
    }

    // Spreading upper branches peeking into canopy
    ctx.strokeStyle = "#4d3624";
    ctx.lineWidth = 2.2;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(cx, baseY - trunkH + 4);
    ctx.lineTo(cx - 11, baseY - trunkH - 9);
    ctx.moveTo(cx, baseY - trunkH + 3);
    ctx.lineTo(cx + 10, baseY - trunkH - 8);
    ctx.stroke();

    // 3. Painterly Studio Bihou / Attack on Titan multi-layered leaf clusters (ZERO cartoon circles!)
    const drawLeafCluster = (x: number, y: number, r: number, col: string) => {
      ctx.fillStyle = col;
      const leaves = 6 + ((r * 0.65) | 0);
      for (let i = 0; i < leaves; i++) {
        const ang = (i / leaves) * Math.PI * 2 + rnd() * 0.9;
        const dist = rnd() * r * 0.68;
        const lx = x + Math.cos(ang) * dist;
        const ly = y + Math.sin(ang) * dist * 0.85;
        const lr = 2.0 + rnd() * (r * 0.36);
        ctx.beginPath();
        ctx.ellipse(lx, ly, lr, lr * (0.68 + rnd() * 0.25), rnd() * Math.PI, 0, Math.PI * 2);
        ctx.fill();
      }
    };

    const canopyY = baseY - trunkH - 12;
    const isPoplar = variant === 1;
    const lobes = isPoplar
      ? [
          { x: 0, y: canopyY + 4, r: 15 },
          { x: -5, y: canopyY - 8, r: 13 },
          { x: 5, y: canopyY - 10, r: 12 },
          { x: 0, y: canopyY - 22, r: 11 },
          { x: 0, y: canopyY - 32, r: 8 },
        ]
      : [
          { x: -16, y: canopyY + 4, r: 15 },
          { x: 16, y: canopyY + 3, r: 14 },
          { x: 0, y: canopyY + 6, r: 16 },
          { x: -13, y: canopyY - 9, r: 15 },
          { x: 12, y: canopyY - 10, r: 14 },
          { x: 0, y: canopyY - 14, r: 17 },
          { x: -6, y: canopyY - 22, r: 13 },
          { x: 7, y: canopyY - 20, r: 12 },
        ];

    // Layer A: Deep forest shadow under-canopy
    for (const l of lobes) {
      drawLeafCluster(cx + l.x + 2.5, l.y + 3.5, l.r * 1.05, "#28381d");
    }
    // Layer B: Mid-shadow olive foliage
    for (const l of lobes) {
      drawLeafCluster(cx + l.x + 1, l.y + 1, l.r, "#3d5427");
    }
    // Layer C: Rich sunlit Attack on Titan meadow-oak green
    for (const l of lobes) {
      drawLeafCluster(cx + l.x - 1.5, l.y - 2, l.r * 0.9, variant === 2 ? "#5e7835" : "#546e31");
    }
    // Layer D: Warm golden-green upper-left sunlight dapples
    for (const l of lobes) {
      if (l.y <= canopyY - 2) {
        drawLeafCluster(cx + l.x - 3.5, l.y - 4.5, l.r * 0.65, variant === 2 ? "#8da64c" : "#7e9844");
        drawLeafCluster(cx + l.x - 4.5, l.y - 6.0, l.r * 0.38, "rgba(182, 198, 108, 0.78)");
      }
    }

    const tex = Texture.from(canvas);
    BuildingBuilder.treeTextureCache.set(key, tex);
    return tex;
  }

  private buildTree(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const anchor = this.grid.tileToScreen(obj.x, obj.y);
    container.position.set(anchor.x, anchor.y);

    const variant = (obj.variant ?? ((obj.x * 3 + obj.y * 5) % 3)) % 3;
    const canopy = new Container();
    const tex = this.getPainterlyTreeTexture(variant);

    if (tex) {
      const spr = new Sprite(tex);
      spr.anchor.set(0.5, 0.875);
      spr.scale.set(0.5, 0.5);
      canopy.addChild(spr);
    } else {
      // Fallback for headless jsdom tests (no Canvas2D)
      const fallback = new Graphics();
      fallback.circle(0, -24, 14);
      fallback.fill({ color: 0x4d6b30 });
      canopy.addChild(fallback);
    }

    container.addChild(canopy);
    return {
      container,
      swayNode: canopy,
      swayPhase: (obj.x * 1.3 + obj.y * 0.7) % (Math.PI * 2),
    };
  }

  private buildLamp(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const anchor = this.grid.tileToScreen(obj.x, obj.y);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    const halo = new Graphics();

    // Shadow & carved stone pedestal
    g.ellipse(2, 2, 7, 3.5);
    g.fill({ color: 0x161b22, alpha: 0.3 });
    g.roundRect(-3.5, -5, 7, 6, 1.5);
    g.fill({ color: 0x857e75 });
    g.stroke({ color: INK, width: 1 });

    // Slender wrought-iron post & curved bracket
    g.moveTo(0, -5).lineTo(0, -34);
    g.stroke({ color: 0x2c2e33, width: 2.4 });
    g.moveTo(0, -32).quadraticCurveTo(6, -37, 8, -32);
    g.stroke({ color: 0x2c2e33, width: 1.8 });

    // Lantern housing & warm flame
    g.roundRect(5, -32, 6, 8, 1.5);
    g.fill({ color: 0xffd778 });
    g.stroke({ color: 0x2c2e33, width: 1.2 });

    // Warm golden radial light halo (intensified dynamically at sunset/night)
    halo.circle(8, -28, 30);
    halo.fill({ color: 0xffc65c, alpha: 0.16 });
    halo.circle(8, -28, 16);
    halo.fill({ color: 0xffe08a, alpha: 0.28 });
    halo.alpha = 0.25;

    container.addChild(halo, g);
    return { container, lampHalo: halo };
  }

  private buildBridge(obj: MapObject): BuiltObjectResult {
    const container = new Container();
    const { anchor, top, right, bottom, left } = this.footprintCorners(obj);
    container.position.set(anchor.x, anchor.y);

    const g = new Graphics();
    // Deep water shadow & masonry arch underside
    quad(g, top, right, { x: bottom.x, y: bottom.y + 7 }, { x: left.x, y: left.y + 7 }, 0x142733, 0.52);
    quad(g, right, bottom, { x: bottom.x, y: bottom.y + 7 }, { x: right.x, y: right.y + 7 }, 0x5c5347, 1, INK, 1.1);

    // Stone bridge deck with subtle cobblestone courses
    quad(g, top, right, bottom, left, 0xb5aa96, 1, INK, 1.25);
    for (let i = 1; i <= 5; i++) {
      const t = i / 6;
      const a = lerpPt(top, left, t);
      const b = lerpPt(right, bottom, t);
      g.moveTo(a.x, a.y).lineTo(b.x, b.y).stroke({ color: 0x877d6d, width: 0.9, alpha: 0.65 });
    }
    for (let j = 1; j <= 3; j++) {
      const t = j / 4;
      const a = lerpPt(top, right, t);
      const b = lerpPt(left, bottom, t);
      g.moveTo(a.x, a.y).lineTo(b.x, b.y).stroke({ color: 0x928776, width: 0.8, alpha: 0.5 });
    }

    // Raised stone parapets along the canal water edges (top..left and right..bottom)
    // leaving north (top..right) and south (left..bottom) road approaches open
    const ph = 11;
    // Far-west parapet (top..left)
    quad(g, top, left, lift(left, ph), lift(top, ph), 0xa89e8c, 1, INK, 1.1);
    // Stone coping cap & masonry joints on far parapet
    for (let i = 1; i <= 3; i++) {
      const p = lerpPt(top, left, i / 4);
      g.moveTo(p.x, p.y).lineTo(p.x, p.y - ph).stroke({ color: 0x6f6557, width: 0.9, alpha: 0.7 });
    }
    g.moveTo(top.x, top.y - ph).lineTo(left.x, left.y - ph).stroke({ color: 0xd8cebc, width: 2.0, alpha: 0.9 });

    // Near-east parapet (right..bottom)
    quad(g, right, bottom, lift(bottom, ph), lift(right, ph), 0x8e8473, 1, INK, 1.15);
    for (let i = 1; i <= 3; i++) {
      const p = lerpPt(right, bottom, i / 4);
      g.moveTo(p.x, p.y).lineTo(p.x, p.y - ph).stroke({ color: 0x5c5347, width: 0.9, alpha: 0.75 });
    }
    g.moveTo(right.x, right.y - ph).lineTo(bottom.x, bottom.y - ph).stroke({ color: 0xc9bfa9, width: 2.0, alpha: 0.9 });

    // Four carved corner stone posts
    for (const c of [top, right, bottom, left]) {
      g.rect(c.x - 3, c.y - ph - 3, 6, ph + 4).fill({ color: 0x9b907f }).stroke({ color: INK, width: 1.0 });
      g.rect(c.x - 3.5, c.y - ph - 4.5, 7, 2.5).fill({ color: 0xd4cab8 }).stroke({ color: INK, width: 0.8 });
    }

    container.addChild(g);
    return { container };
  }
}
