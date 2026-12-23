import { Container, Graphics, Sprite, Text, TextStyle, Texture } from "pixi.js";
import type { AnimMode, FacingDir } from "./CharacterRig";

export type HeroArchetypeId = "hans_garrison" | "greta_baker" | "albrecht_doctor";
export type FacialExpression = "calm" | "happy" | "anxious" | "sad" | "surprised";

export interface HeroCharacterSpec {
  id: string;
  archetype: HeroArchetypeId;
  name: string;
  role: string;
  age: number;
  titleRu: string;
  descriptionRu: string;
  heightScale: number;
  shoulderScale: number;
  skin: string;
  skinLight: string;
  skinShade: string;
  skinBlush: string;
  hair: string;
  hairShade: string;
  hairHighlight: string;
  eyeColor: string;
  eyeDark: string;
  shirt: string;
  shirtShade: string;
  outer: string;
  outerLight: string;
  outerShade: string;
  accent: string;
  lower: string;
  lowerShade: string;
  boots: string;
  bootsLight: string;
  bootsShade: string;
}

export const HERO_PROTOTYPE_SPECS: HeroCharacterSpec[] = [
  {
    id: "npc-guard-1",
    archetype: "hans_garrison",
    name: "Ханс Крюгер",
    role: "guard",
    age: 34,
    titleRu: "Офицер Гарнизона · 34 года",
    descriptionRu:
      "Ветеран дозора Стены Мария. Короткая куртка Гарнизона с эмблемой двух роз, кожаная портупея с пряжками, бриджи, высокие шнурованные сапоги и латунный фонарь.",
    heightScale: 1.05,
    shoulderScale: 1.08,
    skin: "#e9ccb0",
    skinLight: "#f4dec7",
    skinShade: "#c49c79",
    skinBlush: "#d6947c",
    hair: "#3c2b21",
    hairShade: "#211610",
    hairHighlight: "#705543",
    eyeColor: "#855c32",
    eyeDark: "#382411",
    shirt: "#ece4d4",
    shirtShade: "#ccc1ab",
    outer: "#9b7f59",
    outerLight: "#b49770",
    outerShade: "#725b3d",
    accent: "#8c332e",
    lower: "#dfd7c4",
    lowerShade: "#bab09a",
    boots: "#4a301f",
    bootsLight: "#694630",
    bootsShade: "#2b1a10",
  },
  {
    id: "npc-baker-1",
    archetype: "greta_baker",
    name: "Грета Шнайдер",
    role: "baker",
    age: 23,
    titleRu: "Пекарь Северной улицы · 23 года",
    descriptionRu:
      "Молодая хозяйка пекарни. Медно-русый пучок с тонкими прядями и лентой, блуза со складками, шнурованный корсаж, многослойная юбка, фартук и корзина с хлебом.",
    heightScale: 0.96,
    shoulderScale: 0.87,
    skin: "#f3dac4",
    skinLight: "#fceadb",
    skinShade: "#d4ae90",
    skinBlush: "#e59c8b",
    hair: "#915433",
    hairShade: "#5d321c",
    hairHighlight: "#cb875a",
    eyeColor: "#4f724d",
    eyeDark: "#243823",
    shirt: "#f4ede0",
    shirtShade: "#d6cbb8",
    outer: "#784a3a",
    outerLight: "#94614f",
    outerShade: "#523024",
    accent: "#cfa97c",
    lower: "#5d5246",
    lowerShade: "#3d352c",
    boots: "#4e3626",
    bootsLight: "#6d4e39",
    bootsShade: "#2e1e14",
  },
  {
    id: "npc-doctor-1",
    archetype: "albrecht_doctor",
    name: "Доктор Альбрехт",
    role: "doctor",
    age: 52,
    titleRu: "Городской лекарь · 52 года",
    descriptionRu:
      "Опытный врач Сигансины. Седо-пепельные волосы с прядями и пробором, круглые очки XIX века, длинный грифельный сюртук с лацканами, цепочка часов и кожаный саквояж.",
    heightScale: 1.03,
    shoulderScale: 0.96,
    skin: "#ebd1ba",
    skinLight: "#f6e2cf",
    skinShade: "#c7a588",
    skinBlush: "#cf9d8a",
    hair: "#8c8983",
    hairShade: "#595752",
    hairHighlight: "#c2bfb8",
    eyeColor: "#506575",
    eyeDark: "#26333d",
    shirt: "#f2eee4",
    shirtShade: "#d3cdc0",
    outer: "#3f464e",
    outerLight: "#555f69",
    outerShade: "#262b30",
    accent: "#c4a059",
    lower: "#35393e",
    lowerShade: "#202327",
    boots: "#2d231d",
    bootsLight: "#493a31",
    bootsShade: "#17110e",
  },
];

// Supersampling resolution for painterly Canvas2D sprites (4x = razor-sharp close-ups!)
const SS = 4;
const INK = "#1c1511";
const INK_SOFT = "#352820";

const NAMEPLATE_STYLE = new TextStyle({
  fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
  fontSize: 12,
  fontWeight: "600",
  fill: 0xf7efe0,
  stroke: { color: 0x16120e, width: 3.5 },
});

/** Helper to paint a supersampled 4x Canvas2D texture for a character body segment. */
function makePaintedSprite(
  logicalW: number,
  logicalH: number,
  anchorX: number,
  anchorY: number,
  drawFn: (ctx: CanvasRenderingContext2D, ox: number, oy: number) => void
): { sprite: Sprite; texture: Texture } {
  if (typeof document === "undefined") {
    const spr = new Sprite(Texture.WHITE);
    return { sprite: spr, texture: Texture.WHITE };
  }
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(logicalW * SS);
  canvas.height = Math.ceil(logicalH * SS);
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    const spr = new Sprite(Texture.WHITE);
    return { sprite: spr, texture: Texture.WHITE };
  }

  ctx.save();
  ctx.scale(SS, SS);
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  drawFn(ctx, logicalW * anchorX, logicalH * anchorY);
  ctx.restore();

  const texture = Texture.from(canvas);
  const sprite = new Sprite(texture);
  sprite.anchor.set(anchorX, anchorY);
  sprite.scale.set(1 / SS, 1 / SS);
  return { sprite, texture };
}

/**
 * Character Art 2.0 — High-craft painterly PixiJS 8 articulated anime character rig
 * tuned to Attack on Titan proportions (~1:7.3 head-to-body ratio, NO chibi, NO pixel art).
 *
 * Uses 4x supersampled Canvas2D cel-shaded textures with fabric folds, seams, buttons,
 * multi-strand hair, laced leather boots, 5 live facial expressions, blinking, lip-sync,
 * 4-direction turning (S/E/N/W), and multi-joint knee/elbow skeletal animations.
 *
 * Logical height at 1.0 scale: ~86px (feet at y=0, crown at y=-86, head height ~11.5px).
 */
export class AoTCharacterRig {
  public readonly container = new Container();
  public readonly spec: HeroCharacterSpec;

  private readonly selectionRing = new Graphics();
  private readonly shadowGfx = new Graphics();
  private readonly bodyRoot = new Container();

  // Articulated skeletal nodes
  private readonly backFlowNode = new Container();
  private readonly leftLegRoot = new Container();
  private readonly leftCalfRoot = new Container();
  private readonly rightLegRoot = new Container();
  private readonly rightCalfRoot = new Container();
  private readonly skirtNode = new Container();

  private readonly torsoGroup = new Container();
  private readonly torsoArtNode = new Container();
  private readonly backArmRoot = new Container();
  private readonly backForearmRoot = new Container();
  private readonly frontArmRoot = new Container();
  private readonly frontForearmRoot = new Container();

  private readonly headPivot = new Container();
  private readonly headArtNode = new Container();
  private readonly faceOverlayNode = new Container();
  private readonly hairFrontNode = new Container();

  private readonly emoteGfx = new Graphics();
  public readonly labelContainer = new Container();
  private readonly labelBg = new Graphics();
  private readonly labelText: Text;

  private ownedTextures: Texture[] = [];
  private faceTexture: Texture | null = null;

  private facing: FacingDir = "S";
  private mode: AnimMode = "idle";
  private expression: FacialExpression = "calm";
  private animTime = Math.random() * 6;
  private blinkTimer = 2.0 + Math.random() * 3.0;
  private isBlinking = false;
  private mouthOpen = false;
  private isSelected = false;

  constructor(spec: HeroCharacterSpec) {
    this.spec = spec;
    this.container.sortableChildren = false;

    this.container.addChild(this.selectionRing, this.shadowGfx, this.bodyRoot);
    this.bodyRoot.scale.set(spec.heightScale, spec.heightScale);

    // Realistic ~1:7.3 Attack on Titan anatomical joint coordinates (feet at y=0):
    // Pelvis/hips: y=-42, Knee: +19.5 (world -22.5), Boot sole: +22.5 (world 0)
    // Waist/torso base: y=-42, Shoulders: -25 (world -67), Head center: -32.5 (world -74.5, crown ~-84)
    this.leftLegRoot.position.set(-3.1, -42);
    this.leftCalfRoot.position.set(0, 19.5);
    this.leftLegRoot.addChild(this.leftCalfRoot);

    this.rightLegRoot.position.set(3.1, -42);
    this.rightCalfRoot.position.set(0, 19.5);
    this.rightLegRoot.addChild(this.rightCalfRoot);

    this.skirtNode.position.set(0, -43);
    this.torsoGroup.position.set(0, -42);

    const shX = 7.4 * spec.shoulderScale;
    this.backArmRoot.position.set(-shX, -24.5);
    this.backForearmRoot.position.set(0, 13.0);
    this.backArmRoot.addChild(this.backForearmRoot);

    this.frontArmRoot.position.set(shX, -24.5);
    this.frontForearmRoot.position.set(0, 13.0);
    this.frontArmRoot.addChild(this.frontForearmRoot);

    this.headPivot.position.set(0, -32.5);
    this.headPivot.addChild(this.headArtNode, this.faceOverlayNode, this.hairFrontNode);

    this.torsoGroup.addChild(
      this.backArmRoot,
      this.torsoArtNode,
      this.headPivot,
      this.frontArmRoot
    );

    this.emoteGfx.position.set(0, -88);

    this.bodyRoot.addChild(
      this.backFlowNode,
      this.leftLegRoot,
      this.rightLegRoot,
      this.skirtNode,
      this.torsoGroup,
      this.emoteGfx
    );

    // Crisp inverse-scaled nameplate (stays compact & legible at any zoom, never balloons!)
    this.labelText = new Text({ text: spec.name, style: NAMEPLATE_STYLE });
    this.labelText.anchor.set(0.5, 0.5);
    this.labelContainer.addChild(this.labelBg, this.labelText);
    this.redrawNameplateBadge();
    this.labelContainer.position.set(0, -89 * spec.heightScale);
    this.container.addChild(this.labelContainer);

    this.drawDirectionalShadow();
    this.rebuildAllSprites();
    this.redrawSelectionRing();
  }

  public setSelected(selected: boolean): void {
    if (this.isSelected === selected) return;
    this.isSelected = selected;
    this.redrawSelectionRing();
    this.redrawNameplateBadge();
  }

  public setExpression(expr: FacialExpression): void {
    if (this.expression === expr) return;
    this.expression = expr;
    this.rebuildFaceOverlay();
  }

  public setLabelVisible(visible: boolean): void {
    this.labelContainer.visible = visible || this.isSelected;
  }

  /** Keeps nameplate at a crisp fixed screen size regardless of camera zoom, plus collision offset. */
  public updateLabelTransform(cameraZoom: number, extraOffsetY = 0): void {
    const inv = 1 / Math.max(0.75, cameraZoom);
    this.labelContainer.scale.set(inv, inv);
    this.labelContainer.position.set(0, -88 * this.spec.heightScale + extraOffsetY * inv);
  }

  public setState(facing: FacingDir, mode: AnimMode): void {
    const facingChanged = this.facing !== facing;
    const modeChanged = this.mode !== mode;
    this.facing = facing;
    this.mode = mode;
    if (facingChanged) {
      this.rebuildAllSprites();
    }
    if (modeChanged) {
      this.redrawEmote();
      this.rebuildFaceOverlay();
    }
  }

  public setActivityState(
    activity: string,
    isMoving: boolean,
    vx: number,
    vy: number
  ): void {
    let nextFacing = this.facing;
    if (isMoving && (Math.abs(vx) > 0.001 || Math.abs(vy) > 0.001)) {
      const sx = vx - vy;
      const sy = vx + vy;
      if (Math.abs(sx) > Math.abs(sy)) {
        nextFacing = sx >= 0 ? "E" : "W";
      } else {
        nextFacing = sy >= 0 ? "S" : "N";
      }
    }

    let nextMode: AnimMode = "idle";
    if (isMoving) {
      nextMode = "walk";
    } else {
      const act = activity.toLowerCase();
      if (act.includes("work")) nextMode = "work";
      else if (act.includes("talk") || act.includes("social")) nextMode = "talk";
      else if (act.includes("rest") || act.includes("sleep")) nextMode = "rest";
      else nextMode = "idle";
    }
    this.setState(nextFacing, nextMode);
  }

  public update(dtSec: number): void {
    this.animTime += dtSec;

    // Natural eye blinking
    this.blinkTimer -= dtSec;
    if (this.blinkTimer <= 0) {
      if (!this.isBlinking) {
        this.isBlinking = true;
        this.blinkTimer = 0.11;
        this.rebuildFaceOverlay();
      } else {
        this.isBlinking = false;
        this.blinkTimer = 2.6 + Math.random() * 3.8;
        this.rebuildFaceOverlay();
      }
    }

    // Lip-sync while talking
    const nextMouthOpen = this.mode === "talk" && Math.sin(this.animTime * 11.2) > 0.15;
    if (nextMouthOpen !== this.mouthOpen) {
      this.mouthOpen = nextMouthOpen;
      this.rebuildFaceOverlay();
    }

    const t = this.animTime;
    const isSide = this.facing === "E" || this.facing === "W";
    const isSkirt = this.spec.archetype === "greta_baker";
    // Snug shoulder & hip joints tucked slightly inside jacket/pelvis seams so limbs never detach
    const shX = isSide ? 1.4 : 6.2 * this.spec.shoulderScale;
    this.backArmRoot.x = -shX;
    this.frontArmRoot.x = shX;
    this.leftLegRoot.x = isSide ? -1.1 : -2.6;
    this.rightLegRoot.x = isSide ? 1.1 : 2.6;
    this.leftLegRoot.y = -42.0;
    this.rightLegRoot.y = -42.0;
    this.leftLegRoot.scale.set(1, 1);
    this.rightLegRoot.scale.set(1, 1);
    this.backArmRoot.scale.set(1, 1);
    this.frontArmRoot.scale.set(1, 1);

    if (this.mode === "walk") {
      const c = t * 6.4;
      const stride = Math.sin(c);
      const stepL = Math.max(0, stride);
      const stepR = Math.max(0, -stride);
      const lift = Math.abs(Math.sin(c)) * 1.35;

      this.bodyRoot.y = -lift;
      this.torsoGroup.rotation = stride * 0.02;

      if (isSide) {
        // Natural profile stride (bounded so legs & skirt stay realistic and connected)
        const legAmp = isSkirt ? 0.14 : 0.25;
        const kneeAmp = isSkirt ? 0.14 : 0.24;
        this.leftLegRoot.rotation = stride * legAmp;
        this.leftCalfRoot.rotation = Math.max(0, -Math.cos(c)) * kneeAmp;

        this.rightLegRoot.rotation = -stride * legAmp;
        this.rightCalfRoot.rotation = Math.max(0, Math.cos(c)) * kneeAmp;

        this.backArmRoot.rotation = -stride * 0.24;
        this.backForearmRoot.rotation = -0.14 - stepR * 0.18;

        this.frontArmRoot.rotation = stride * 0.24;
        this.frontForearmRoot.rotation = -0.16 - stepL * 0.18;
      } else {
        // Front/Back walk uses natural depth foreshortening & vertical foot lift (NO sideways split!)
        const liftScale = isSkirt ? 2.1 : 3.2;
        this.leftLegRoot.y = -42.0 - stepL * liftScale;
        this.rightLegRoot.y = -42.0 - stepR * liftScale;
        this.leftLegRoot.scale.y = 1 - stepL * 0.08;
        this.rightLegRoot.scale.y = 1 - stepR * 0.08;
        this.leftLegRoot.rotation = stride * (isSkirt ? 0.02 : 0.045);
        this.rightLegRoot.rotation = -stride * (isSkirt ? 0.02 : 0.045);
        this.leftCalfRoot.rotation = 0;
        this.rightCalfRoot.rotation = 0;

        // Subtle forward/back arm swing without detaching from shoulders
        this.backArmRoot.rotation = -stride * 0.07;
        this.backArmRoot.scale.y = 1 - stepR * 0.05;
        this.backForearmRoot.rotation = -0.10 - stepR * 0.08;

        this.frontArmRoot.rotation = stride * 0.07;
        this.frontArmRoot.scale.y = 1 - stepL * 0.05;
        this.frontForearmRoot.rotation = -0.12 - stepL * 0.08;
      }

      this.skirtNode.skew.x = stride * 0.028;
      this.backFlowNode.skew.x = -stride * 0.035;
      this.headPivot.rotation = -stride * 0.015;
      this.headPivot.y = -32.5 + Math.sin(c * 2) * 0.28;
    } else if (this.mode === "work") {
      const w = t * 4.0;
      const pulse = Math.sin(w);
      this.bodyRoot.y = Math.sin(w * 2) * 0.45;
      this.torsoGroup.rotation = 0.04 + pulse * 0.02;
      this.leftLegRoot.rotation = 0.05;
      this.leftCalfRoot.rotation = 0.04;
      this.rightLegRoot.rotation = -0.05;
      this.rightCalfRoot.rotation = 0.04;
      this.skirtNode.skew.x = 0;
      this.backFlowNode.skew.x = Math.sin(t * 2.0) * 0.02;

      if (this.spec.archetype === "hans_garrison") {
        this.frontArmRoot.rotation = -0.55 + pulse * 0.14;
        this.frontForearmRoot.rotation = -0.58 + pulse * 0.12;
        this.backArmRoot.rotation = 0.14;
        this.backForearmRoot.rotation = -0.24;
        this.headPivot.rotation = pulse * 0.07;
      } else if (this.spec.archetype === "greta_baker") {
        this.frontArmRoot.rotation = -0.34 + pulse * 0.16;
        this.frontForearmRoot.rotation = -0.60 + Math.abs(pulse) * 0.14;
        this.backArmRoot.rotation = -0.26 - pulse * 0.14;
        this.backForearmRoot.rotation = -0.45;
        this.headPivot.rotation = 0.05 + pulse * 0.035;
      } else {
        this.frontArmRoot.rotation = -0.40 + pulse * 0.10;
        this.frontForearmRoot.rotation = -0.74 + Math.sin(w * 2) * 0.13;
        this.backArmRoot.rotation = -0.24;
        this.backForearmRoot.rotation = -0.54;
        this.headPivot.rotation = 0.08 + pulse * 0.02;
      }
      this.headPivot.y = -32.3;
    } else if (this.mode === "talk") {
      const k = t * 3.4;
      this.bodyRoot.y = Math.sin(k * 0.7) * 0.35;
      this.torsoGroup.rotation = Math.sin(k * 0.6) * 0.028;
      this.leftLegRoot.rotation = 0.02;
      this.leftCalfRoot.rotation = 0;
      this.rightLegRoot.rotation = -0.02;
      this.rightCalfRoot.rotation = 0;
      this.skirtNode.skew.x = 0;
      this.backFlowNode.skew.x = Math.sin(t * 1.8) * 0.02;

      this.frontArmRoot.rotation = -0.26 + Math.sin(k) * 0.22;
      this.frontForearmRoot.rotation = -0.50 + Math.cos(k * 1.2) * 0.24;
      this.backArmRoot.rotation = 0.10 + Math.cos(k * 0.9) * 0.15;
      this.backForearmRoot.rotation = -0.30 + Math.sin(k * 1.1) * 0.16;
      this.headPivot.rotation = Math.sin(k * 0.85) * 0.06;
      this.headPivot.y = -32.5 + Math.sin(k * 1.7) * 0.3;
    } else if (this.mode === "rest") {
      const b = Math.sin(t * 1.4);
      this.bodyRoot.y = 3.2 + b * 0.4;
      this.torsoGroup.rotation = 0.05;
      this.leftLegRoot.rotation = 0.11;
      this.leftCalfRoot.rotation = 0.14;
      this.rightLegRoot.rotation = -0.09;
      this.rightCalfRoot.rotation = 0.12;
      this.skirtNode.skew.x = 0.02;
      this.backFlowNode.skew.x = 0;

      this.frontArmRoot.rotation = 0.07 + b * 0.03;
      this.frontForearmRoot.rotation = -0.24;
      this.backArmRoot.rotation = -0.05 - b * 0.03;
      this.backForearmRoot.rotation = -0.18;
      this.headPivot.rotation = 0.07 + b * 0.025;
      this.headPivot.y = -32.0 + b * 0.2;
    } else {
      const b = Math.sin(t * 1.8);
      this.bodyRoot.y = b * 0.35;
      this.torsoGroup.rotation = Math.sin(t * 0.9) * 0.01;
      this.leftLegRoot.rotation = 0.02;
      this.leftCalfRoot.rotation = 0;
      this.rightLegRoot.rotation = -0.02;
      this.rightCalfRoot.rotation = 0;
      this.skirtNode.skew.x = Math.sin(t * 1.4) * 0.012;
      this.backFlowNode.skew.x = Math.sin(t * 1.4) * 0.02;

      this.frontArmRoot.rotation = -0.04 + b * 0.022;
      this.frontForearmRoot.rotation = -0.16;
      this.backArmRoot.rotation = 0.04 - b * 0.022;
      this.backForearmRoot.rotation = -0.13;
      this.headPivot.rotation = Math.sin(t * 0.72) * 0.028;
      this.headPivot.y = -32.5 + b * 0.22;
    }

    if (this.emoteGfx.visible) {
      this.emoteGfx.y = -88 + Math.sin(t * 3.1) * 1.5;
    }
  }

  public destroy(): void {
    this.clearOwnedTextures();
    if (this.faceTexture && this.faceTexture !== Texture.WHITE) {
      this.faceTexture.destroy(true);
      this.faceTexture = null;
    }
    this.container.destroy({ children: true });
  }

  private clearOwnedTextures(): void {
    for (const tex of this.ownedTextures) {
      if (tex !== Texture.WHITE) tex.destroy(true);
    }
    this.ownedTextures = [];
  }

  private addPainted(
    parent: Container,
    w: number,
    h: number,
    ax: number,
    ay: number,
    drawFn: (ctx: CanvasRenderingContext2D, ox: number, oy: number) => void
  ): void {
    const { sprite, texture } = makePaintedSprite(w, h, ax, ay, drawFn);
    if (texture !== Texture.WHITE) this.ownedTextures.push(texture);
    parent.addChild(sprite);
  }

  private redrawNameplateBadge(): void {
    const padX = 7;
    const padY = 3;
    const w = this.labelText.width + padX * 2;
    const h = this.labelText.height + padY * 2;
    this.labelBg.clear();
    this.labelBg.roundRect(-w / 2, -h / 2, w, h, 5);
    this.labelBg.fill({ color: 0x181410, alpha: this.isSelected ? 0.92 : 0.76 });
    this.labelBg.stroke({
      color: this.isSelected ? 0xe3b868 : 0xbfa372,
      width: this.isSelected ? 1.4 : 0.85,
      alpha: this.isSelected ? 0.95 : 0.55,
    });
  }

  private drawDirectionalShadow(): void {
    const s = this.shadowGfx;
    s.clear();
    const h = this.spec.heightScale;
    s.ellipse(0, 1.5, 9.5, 3.6);
    s.fill({ color: 0x18130e, alpha: 0.36 });
    s.poly([-6, 0.5, 6, 0.5, 28 * h, 12 * h, 19 * h, 15.5 * h, -3, 3.6]);
    s.fill({ color: 0x1c1712, alpha: 0.23 });
  }

  private redrawSelectionRing(): void {
    const g = this.selectionRing;
    g.clear();
    if (!this.isSelected) return;
    g.ellipse(0, 1.5, 13.5, 5.6);
    g.stroke({ color: 0xe3b868, width: 2.0, alpha: 0.95 });
  }

  private rebuildAllSprites(): void {
    this.clearOwnedTextures();

    const clearKeep = (c: Container, keep?: Container) => {
      for (let i = c.children.length - 1; i >= 0; i--) {
        if (c.children[i] !== keep) c.removeChildAt(i);
      }
    };

    clearKeep(this.backFlowNode);
    clearKeep(this.leftLegRoot, this.leftCalfRoot);
    clearKeep(this.leftCalfRoot);
    clearKeep(this.rightLegRoot, this.rightCalfRoot);
    clearKeep(this.rightCalfRoot);
    clearKeep(this.skirtNode);
    clearKeep(this.torsoArtNode);
    clearKeep(this.backArmRoot, this.backForearmRoot);
    clearKeep(this.backForearmRoot);
    clearKeep(this.frontArmRoot, this.frontForearmRoot);
    clearKeep(this.frontForearmRoot);
    clearKeep(this.headArtNode);
    clearKeep(this.hairFrontNode);

    const flipX = this.facing === "W" ? -1 : 1;
    this.bodyRoot.scale.x = flipX * this.spec.heightScale;

    this.paintBackFlow();
    this.paintLegs();
    this.paintSkirt();
    this.paintTorso();
    this.paintArms();
    this.paintHeadAndHair();
    this.rebuildFaceOverlay();
    this.redrawEmote();
  }

  private paintBackFlow(): void {
    const p = this.spec;
    const isSide = this.facing === "E" || this.facing === "W";

    this.addPainted(this.backFlowNode, 28, 36, 0.5, 1.0, (ctx, ox, oy) => {
      const topY = oy - 44;
      if (p.archetype === "albrecht_doctor") {
        // Layered 19th-century frock coat tails with center vent & shaded folds
        const w = isSide ? 6.5 : 9.4;
        const grad = ctx.createLinearGradient(ox - w, topY, ox + w, topY + 28);
        grad.addColorStop(0, p.outer);
        grad.addColorStop(0.65, p.outerShade);
        grad.addColorStop(1, "#1c2024");
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.moveTo(ox - w * 0.72, topY);
        ctx.lineTo(ox + w * 0.72, topY);
        ctx.quadraticCurveTo(ox + w * 1.04, topY + 14, ox + w, topY + 27);
        ctx.lineTo(ox + 1.2, topY + 27);
        ctx.lineTo(ox, topY + 18);
        ctx.lineTo(ox - 1.2, topY + 27);
        ctx.lineTo(ox - w, topY + 27);
        ctx.quadraticCurveTo(ox - w * 1.04, topY + 14, ox - w * 0.72, topY);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.9;
        ctx.stroke();
      } else if (p.archetype === "hans_garrison") {
        // Garrison leather-trimmed waist skirt-cloth with fold creases
        const w = isSide ? 6.0 : 8.6;
        const grad = ctx.createLinearGradient(ox - w, topY, ox + w, topY + 15);
        grad.addColorStop(0, "#7c6548");
        grad.addColorStop(1, "#52412c");
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.moveTo(ox - w * 0.82, topY);
        ctx.lineTo(ox + w * 0.82, topY);
        ctx.lineTo(ox + w, topY + 14.5);
        ctx.lineTo(ox - w, topY + 14.5);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();
        // Fabric fold lines
        ctx.strokeStyle = "rgba(28, 21, 17, 0.38)";
        ctx.lineWidth = 0.65;
        ctx.beginPath();
        ctx.moveTo(ox - w * 0.35, topY + 1);
        ctx.lineTo(ox - w * 0.45, topY + 14);
        ctx.moveTo(ox + w * 0.3, topY + 1);
        ctx.lineTo(ox + w * 0.4, topY + 14);
        ctx.stroke();
      } else if (p.archetype === "greta_baker" && (this.facing === "N" || isSide)) {
        // Soft trailing linen apron ribbon tails
        ctx.fillStyle = "#ebe4d6";
        ctx.beginPath();
        ctx.moveTo(ox - 2.2, topY);
        ctx.lineTo(ox + 2.2, topY);
        ctx.lineTo(ox + 4.4, topY + 15);
        ctx.lineTo(ox + 0.8, topY + 13);
        ctx.lineTo(ox - 0.8, topY + 13);
        ctx.lineTo(ox - 4.4, topY + 15);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.75;
        ctx.stroke();
      }
    });
  }

  private paintLegs(): void {
    const p = this.spec;
    const isSide = this.facing === "E" || this.facing === "W";

    const buildLeg = (legRoot: Container, calfRoot: Container, shaded: boolean) => {
      // Upper trouser / thigh (natural tapered anatomy)
      this.addPainted(legRoot, 14, 24, 0.5, 0.1, (ctx, ox, oy) => {
        const topW = isSide ? 4.8 : 5.2;
        const kneeW = isSide ? 4.1 : 4.3;
        const grad = ctx.createLinearGradient(ox - topW / 2, oy, ox + topW / 2, oy);
        grad.addColorStop(0, shaded ? p.lowerShade : p.lower);
        grad.addColorStop(1, p.lowerShade);
        ctx.fillStyle = grad;

        ctx.beginPath();
        ctx.moveTo(ox - topW / 2, oy);
        ctx.lineTo(ox + topW / 2, oy);
        ctx.quadraticCurveTo(ox + topW * 0.48, oy + 10, ox + kneeW / 2, oy + 20.5);
        ctx.lineTo(ox - kneeW / 2, oy + 20.5);
        ctx.quadraticCurveTo(ox - topW * 0.48, oy + 10, ox - topW / 2, oy);
        ctx.closePath();
        ctx.fill();

        // Subtle trouser seam & knee fabric crease
        ctx.strokeStyle = "rgba(28, 21, 17, 0.35)";
        ctx.lineWidth = 0.6;
        ctx.beginPath();
        ctx.moveTo(ox - 0.4, oy + 2);
        ctx.lineTo(ox - 0.2, oy + 18);
        ctx.moveTo(ox - kneeW * 0.35, oy + 16.5);
        ctx.quadraticCurveTo(ox, oy + 17.5, ox + kneeW * 0.35, oy + 16.2);
        ctx.stroke();

        // Garrison leather thigh harness straps + silver buckle
        if (p.archetype === "hans_garrison") {
          ctx.fillStyle = "#3d2719";
          ctx.fillRect(ox - topW / 2 - 0.3, oy + 5.5, topW + 0.6, 2.0);
          ctx.fillRect(ox - kneeW / 2 - 0.4, oy + 13.0, kneeW + 0.8, 1.8);
          ctx.fillStyle = "#c4a05b";
          ctx.fillRect(ox - 0.8, oy + 5.6, 1.6, 1.8);
        }

        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.beginPath();
        ctx.moveTo(ox - topW / 2, oy);
        ctx.lineTo(ox + topW / 2, oy);
        ctx.quadraticCurveTo(ox + topW * 0.48, oy + 10, ox + kneeW / 2, oy + 20.5);
        ctx.lineTo(ox - kneeW / 2, oy + 20.5);
        ctx.quadraticCurveTo(ox - topW * 0.48, oy + 10, ox - topW / 2, oy);
        ctx.closePath();
        ctx.stroke();
      });

      // Lower leg: sculpted calf & tall knee-high laced 19th-century leather boot
      this.addPainted(calfRoot, 16, 28, 0.5, 0.08, (ctx, ox, oy) => {
        const topW = isSide ? 4.4 : 4.6;
        const ankW = isSide ? 3.5 : 3.8;
        const bGrad = ctx.createLinearGradient(ox - topW / 2, oy, ox + topW / 2, oy);
        bGrad.addColorStop(0, shaded ? p.boots : p.bootsLight);
        bGrad.addColorStop(0.55, p.boots);
        bGrad.addColorStop(1, p.bootsShade);
        ctx.fillStyle = bGrad;

        // Boot shaft with natural calf taper
        ctx.beginPath();
        ctx.moveTo(ox - topW / 2, oy);
        ctx.lineTo(ox + topW / 2, oy);
        ctx.quadraticCurveTo(ox + topW * 0.52, oy + 8, ox + ankW / 2, oy + 19.5);
        ctx.lineTo(ox - ankW / 2, oy + 19.5);
        ctx.quadraticCurveTo(ox - topW * 0.48, oy + 8, ox - topW / 2, oy);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();

        // Folded leather knee cuff
        ctx.fillStyle = p.bootsLight;
        ctx.beginPath();
        ctx.roundRect(ox - topW / 2 - 0.5, oy - 0.8, topW + 1.0, 3.3, 1.0);
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.75;
        ctx.stroke();

        // Boot leather creases & subtle front lacing stitches
        ctx.strokeStyle = "rgba(255, 240, 220, 0.26)";
        ctx.lineWidth = 0.55;
        for (let ly = oy + 5.5; ly <= oy + 14; ly += 2.6) {
          ctx.beginPath();
          ctx.moveTo(ox - 1.0, ly);
          ctx.lineTo(ox + 1.0, ly);
          ctx.stroke();
        }

        // Sculpted boot foot, toe cap & dark heel sole
        const toeExt = isSide ? 3.2 : 1.0;
        ctx.fillStyle = p.bootsShade;
        ctx.beginPath();
        ctx.moveTo(ox - ankW / 2 - 0.4, oy + 18.8);
        ctx.lineTo(ox + ankW / 2 + toeExt, oy + 19.4);
        ctx.quadraticCurveTo(ox + ankW / 2 + toeExt + 1.0, oy + 21.8, ox + ankW / 2 + toeExt - 0.3, oy + 22.6);
        ctx.lineTo(ox - ankW / 2 - 0.5, oy + 22.6);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();
      });

      // Keep calfRoot in front of thigh sprite
      legRoot.setChildIndex(calfRoot, legRoot.children.length - 1);
    };

    buildLeg(this.leftLegRoot, this.leftCalfRoot, false);
    buildLeg(this.rightLegRoot, this.rightCalfRoot, true);
  }

  private paintSkirt(): void {
    const p = this.spec;
    if (p.archetype !== "greta_baker") return;

    const isSide = this.facing === "E" || this.facing === "W";
    const facingBack = this.facing === "N";

    this.addPainted(this.skirtNode, 34, 46, 0.5, 0.05, (ctx, ox, oy) => {
      const topW = isSide ? 5.8 : 6.4;
      const botW = isSide ? 11.4 : 12.6;
      const len = 37.5;

      // Soft cel-shaded wool skirt with natural A-line flare
      const grad = ctx.createLinearGradient(ox - botW, oy, ox + botW, oy);
      grad.addColorStop(0, "#716456");
      grad.addColorStop(0.5, p.lower);
      grad.addColorStop(1, p.lowerShade);
      ctx.fillStyle = grad;

      ctx.beginPath();
      ctx.moveTo(ox - topW, oy);
      ctx.lineTo(ox + topW, oy);
      ctx.quadraticCurveTo(ox + botW * 0.92, oy + len * 0.55, ox + botW, oy + len);
      ctx.quadraticCurveTo(ox, oy + len + 1.6, ox - botW, oy + len);
      ctx.quadraticCurveTo(ox - botW * 0.92, oy + len * 0.55, ox - topW, oy);
      ctx.closePath();
      ctx.fill();

      // Deep painterly vertical drapery pleats & shadow valleys
      const pleats = [-0.62, -0.28, 0.06, 0.38, 0.68];
      for (const f of pleats) {
        ctx.strokeStyle = f > 0 ? "rgba(28, 21, 17, 0.45)" : "rgba(240, 228, 210, 0.16)";
        ctx.lineWidth = f > 0 ? 0.95 : 0.7;
        ctx.beginPath();
        ctx.moveTo(ox + topW * f, oy + 1.5);
        ctx.quadraticCurveTo(
          ox + botW * f * 0.9,
          oy + len * 0.55,
          ox + botW * f * 1.02,
          oy + len - 0.5
        );
        ctx.stroke();
      }

      // Woven hem trim band
      ctx.strokeStyle = "rgba(35, 28, 22, 0.55)";
      ctx.lineWidth = 2.0;
      ctx.beginPath();
      ctx.moveTo(ox - botW * 0.96, oy + len - 2.2);
      ctx.quadraticCurveTo(ox, oy + len - 0.8, ox + botW * 0.96, oy + len - 2.2);
      ctx.stroke();

      // Crisp Wit Studio skirt contour
      ctx.strokeStyle = INK;
      ctx.lineWidth = 0.95;
      ctx.beginPath();
      ctx.moveTo(ox - topW, oy);
      ctx.lineTo(ox + topW, oy);
      ctx.quadraticCurveTo(ox + botW * 0.92, oy + len * 0.55, ox + botW, oy + len);
      ctx.quadraticCurveTo(ox, oy + len + 1.6, ox - botW, oy + len);
      ctx.quadraticCurveTo(ox - botW * 0.92, oy + len * 0.55, ox - topW, oy);
      ctx.closePath();
      ctx.stroke();

      // Flour-dusted layered linen apron with gathers & stitched hem
      if (!facingBack) {
        const awTop = isSide ? 4.0 : 5.0;
        const awBot = isSide ? 6.8 : 8.2;
        const aLen = len - 6.5;
        const aGrad = ctx.createLinearGradient(ox - awBot, oy, ox + awBot, oy);
        aGrad.addColorStop(0, "#f5f0e4");
        aGrad.addColorStop(0.6, "#ebe4d5");
        aGrad.addColorStop(1, "#cfc6b4");
        ctx.fillStyle = aGrad;
        ctx.beginPath();
        ctx.moveTo(ox - awTop, oy + 0.5);
        ctx.lineTo(ox + awTop, oy + 0.5);
        ctx.lineTo(ox + awBot, oy + aLen);
        ctx.quadraticCurveTo(ox, oy + aLen + 1.2, ox - awBot, oy + aLen);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.8;
        ctx.stroke();

        // Subtle apron pocket & gather lines
        ctx.strokeStyle = "rgba(45, 36, 28, 0.35)";
        ctx.lineWidth = 0.6;
        ctx.strokeRect(ox - 2.8, oy + 11, 5.6, 5.2);
      } else {
        // Tied linen apron bow at back of waist
        ctx.fillStyle = "#efe9dc";
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.8;
        ctx.beginPath();
        ctx.ellipse(ox - 3.3, oy + 2.2, 3.4, 1.8, -0.15, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.ellipse(ox + 3.3, oy + 2.2, 3.4, 1.8, 0.15, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
    });
  }

  private paintTorso(): void {
    const p = this.spec;
    const isSide = this.facing === "E" || this.facing === "W";
    const facingBack = this.facing === "N";
    const sw = p.shoulderScale;

    this.addPainted(this.torsoArtNode, 30, 40, 0.5, 0.92, (ctx, ox, oy) => {
      const shW = (isSide ? 5.0 : 7.8) * sw;
      const waW = (isSide ? 4.2 : 5.6) * sw;
      const topY = oy - 25.5;

      // Sculpted neck with clavicle & chin cast shadow
      const nGrad = ctx.createLinearGradient(ox - 2.2, topY - 6, ox + 2.2, topY);
      nGrad.addColorStop(0, p.skin);
      nGrad.addColorStop(1, p.skinShade);
      ctx.fillStyle = nGrad;
      ctx.beginPath();
      ctx.roundRect(ox - 2.1, topY - 6.2, 4.2, 7.2, 1.2);
      ctx.fill();
      // Chin shadow under jawline
      ctx.fillStyle = "rgba(110, 74, 52, 0.35)";
      ctx.fillRect(ox - 2.0, topY - 6.0, 4.0, 2.4);
      ctx.strokeStyle = INK;
      ctx.lineWidth = 0.8;
      ctx.strokeRect(ox - 2.1, topY - 6.2, 4.2, 6.8);

      // Base garment gradient (cel-shaded sunlit left -> shaded right)
      const gGrad = ctx.createLinearGradient(ox - shW, topY, ox + shW, oy);
      gGrad.addColorStop(0, p.outerLight);
      gGrad.addColorStop(0.55, p.outer);
      gGrad.addColorStop(1, p.outerShade);
      ctx.fillStyle = gGrad;

      ctx.beginPath();
      ctx.moveTo(ox - shW, topY + 1.2);
      ctx.quadraticCurveTo(ox, topY - 1.2, ox + shW, topY + 1.2);
      ctx.quadraticCurveTo(ox + shW * 0.9, topY + 13, ox + waW, oy);
      ctx.lineTo(ox - waW, oy);
      ctx.quadraticCurveTo(ox - shW * 0.9, topY + 13, ox - shW, topY + 1.2);
      ctx.closePath();
      ctx.fill();

      // Natural garment fabric creases near waist & chest
      ctx.strokeStyle = "rgba(28, 21, 17, 0.30)";
      ctx.lineWidth = 0.65;
      ctx.beginPath();
      ctx.moveTo(ox - waW * 0.6, oy - 3);
      ctx.quadraticCurveTo(ox - waW * 0.2, oy - 7, ox - shW * 0.45, topY + 9);
      ctx.moveTo(ox + waW * 0.55, oy - 4);
      ctx.quadraticCurveTo(ox + waW * 0.15, oy - 8, ox + shW * 0.4, topY + 10);
      ctx.stroke();

      if (p.archetype === "hans_garrison") {
        if (!facingBack) {
          // Collared linen shirt V-neck + shaded shirt folds
          ctx.fillStyle = p.shirt;
          ctx.beginPath();
          ctx.moveTo(ox - 2.8, topY);
          ctx.lineTo(ox + 2.8, topY);
          ctx.lineTo(ox, topY + 9.5);
          ctx.closePath();
          ctx.fill();
          ctx.strokeStyle = INK_SOFT;
          ctx.lineWidth = 0.7;
          ctx.stroke();

          // Tailored Garrison jacket lapels with stitching
          ctx.fillStyle = p.outerLight;
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.75;
          ctx.beginPath();
          ctx.moveTo(ox - 2.8, topY);
          ctx.lineTo(ox - 5.4, topY + 5.2);
          ctx.lineTo(ox - 1.6, topY + 7.2);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
          ctx.beginPath();
          ctx.moveTo(ox + 2.8, topY);
          ctx.lineTo(ox + 5.4, topY + 5.2);
          ctx.lineTo(ox + 1.6, topY + 7.2);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();

          // Crossed dark leather ODM/Garrison chest harness straps + brass buckles
          ctx.strokeStyle = "#3c2618";
          ctx.lineWidth = 2.0;
          ctx.beginPath();
          ctx.moveTo(ox - shW + 1.5, topY + 0.8);
          ctx.lineTo(ox - waW + 1.5, oy - 1.5);
          ctx.moveTo(ox + shW - 1.5, topY + 0.8);
          ctx.lineTo(ox + waW - 1.5, oy - 1.5);
          ctx.stroke();

          ctx.fillStyle = "#3c2618";
          ctx.fillRect(ox - waW - 0.5, oy - 12.5, (waW + 0.5) * 2, 2.0);
          ctx.fillStyle = "#cfa95e";
          ctx.fillRect(ox - 1.3, oy - 12.7, 2.6, 2.4);

          // Garrison Rose crest badge on breast pocket
          ctx.fillStyle = p.accent;
          ctx.beginPath();
          ctx.roundRect(ox + 1.8, topY + 5.2, 3.4, 4.0, 0.8);
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.6;
          ctx.stroke();
          ctx.fillStyle = "#f5ecd9";
          ctx.beginPath();
          ctx.arc(ox + 3.5, topY + 7.2, 1.05, 0, Math.PI * 2);
          ctx.fill();
        } else {
          // Large Garrison Regiment Twin-Rose Shield on back of cropped jacket
          ctx.fillStyle = p.accent;
          ctx.beginPath();
          ctx.moveTo(ox - 4.2, topY + 4.5);
          ctx.lineTo(ox + 4.2, topY + 4.5);
          ctx.lineTo(ox + 3.7, topY + 13.5);
          ctx.lineTo(ox, topY + 17.5);
          ctx.lineTo(ox - 3.7, topY + 13.5);
          ctx.closePath();
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.85;
          ctx.stroke();
          ctx.fillStyle = "#f5ecd9";
          ctx.beginPath();
          ctx.arc(ox - 1.5, topY + 9.2, 1.5, 0, Math.PI * 2);
          ctx.arc(ox + 1.5, topY + 11.8, 1.5, 0, Math.PI * 2);
          ctx.fill();
        }

        // Heavy leather waist belt + brass buckle
        ctx.fillStyle = "#362215";
        ctx.fillRect(ox - waW - 0.6, oy - 3.0, (waW + 0.6) * 2, 3.2);
        ctx.fillStyle = "#cfa95e";
        ctx.fillRect(ox - 1.7, oy - 2.7, 3.4, 2.6);
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.7;
        ctx.strokeRect(ox - 1.7, oy - 2.7, 3.4, 2.6);
      } else if (p.archetype === "greta_baker") {
        // White gathered linen blouse upper yoke with soft collar folds
        const bGrad = ctx.createLinearGradient(ox - shW, topY, ox + shW, topY + 9);
        bGrad.addColorStop(0, p.shirt);
        bGrad.addColorStop(1, p.shirtShade);
        ctx.fillStyle = bGrad;
        ctx.beginPath();
        ctx.moveTo(ox - shW, topY + 1.0);
        ctx.quadraticCurveTo(ox, topY - 1.0, ox + shW, topY + 1.0);
        ctx.lineTo(ox + shW * 0.84, topY + 9.0);
        ctx.quadraticCurveTo(ox, topY + 10.6, ox - shW * 0.84, topY + 9.0);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.8;
        ctx.stroke();

        if (!facingBack) {
          // Crisp bodice lacing & brass eyelets
          ctx.strokeStyle = "#eadbc1";
          ctx.lineWidth = 0.85;
          for (let i = 0; i < 4; i++) {
            const ly = topY + 10.5 + i * 3.1;
            ctx.beginPath();
            ctx.moveTo(ox - 2.0, ly);
            ctx.lineTo(ox + 2.0, ly + 2.1);
            ctx.moveTo(ox + 2.0, ly);
            ctx.lineTo(ox - 2.0, ly + 2.1);
            ctx.stroke();
          }
          // Linen apron waist sash
          ctx.fillStyle = "#f2ece0";
          ctx.fillRect(ox - waW - 0.3, oy - 2.6, (waW + 0.3) * 2, 2.8);
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.75;
          ctx.strokeRect(ox - waW - 0.3, oy - 2.6, (waW + 0.3) * 2, 2.8);
        }
      } else {
        // Dr. Albrecht: 19th-century dark slate frock coat, tailored lapels, silk cravat & pocket watch chain
        if (!facingBack) {
          ctx.fillStyle = p.shirt;
          ctx.beginPath();
          ctx.moveTo(ox - 3.0, topY);
          ctx.lineTo(ox + 3.0, topY);
          ctx.lineTo(ox, topY + 12.0);
          ctx.closePath();
          ctx.fill();
          // Silk burgundy-umber cravat & stickpin
          ctx.fillStyle = "#593834";
          ctx.beginPath();
          ctx.moveTo(ox - 1.1, topY + 1.5);
          ctx.lineTo(ox + 1.1, topY + 1.5);
          ctx.lineTo(ox + 1.6, topY + 9.2);
          ctx.lineTo(ox, topY + 11.2);
          ctx.lineTo(ox - 1.6, topY + 9.2);
          ctx.closePath();
          ctx.fill();
          ctx.fillStyle = p.accent;
          ctx.beginPath();
          ctx.arc(ox, topY + 5.2, 0.75, 0, Math.PI * 2);
          ctx.fill();

          // Coat lapels with subtle highlight edge
          ctx.fillStyle = p.outerShade;
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.8;
          ctx.beginPath();
          ctx.moveTo(ox - 3.0, topY);
          ctx.lineTo(ox - 5.4, topY + 7.5);
          ctx.lineTo(ox - 1.8, topY + 12.2);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
          ctx.beginPath();
          ctx.moveTo(ox + 3.0, topY);
          ctx.lineTo(ox + 5.4, topY + 7.5);
          ctx.lineTo(ox + 1.8, topY + 12.2);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();

          // Brass pocket watch chain draped across waistcoat + waistcoat buttons
          ctx.strokeStyle = p.accent;
          ctx.lineWidth = 1.15;
          ctx.beginPath();
          ctx.moveTo(ox - 3.4, oy - 5.8);
          ctx.quadraticCurveTo(ox, oy - 2.2, ox + 3.6, oy - 5.5);
          ctx.stroke();
          ctx.fillStyle = p.accent;
          for (const by of [oy - 10.5, oy - 7.5, oy - 4.5]) {
            ctx.beginPath();
            ctx.arc(ox, by, 0.65, 0, Math.PI * 2);
            ctx.fill();
          }
        } else {
          // Tailored back center seam & shoulder yoke
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.75;
          ctx.beginPath();
          ctx.moveTo(ox, topY + 1);
          ctx.lineTo(ox, oy);
          ctx.stroke();
        }
      }

      // Crisp Wit Studio outer torso contour
      ctx.strokeStyle = INK;
      ctx.lineWidth = 0.95;
      ctx.beginPath();
      ctx.moveTo(ox - shW, topY + 1.2);
      ctx.quadraticCurveTo(ox, topY - 1.2, ox + shW, topY + 1.2);
      ctx.quadraticCurveTo(ox + shW * 0.9, topY + 13, ox + waW, oy);
      ctx.lineTo(ox - waW, oy);
      ctx.quadraticCurveTo(ox - shW * 0.9, topY + 13, ox - shW, topY + 1.2);
      ctx.closePath();
      ctx.stroke();
    });
  }

  private paintArms(): void {
    const p = this.spec;

    const buildArm = (
      armRoot: Container,
      foreRoot: Container,
      shaded: boolean,
      withProp: boolean
    ) => {
      // Upper arm sleeve with natural taper & elbow crease
      this.addPainted(armRoot, 14, 20, 0.5, 0.14, (ctx, ox, oy) => {
        const uw = p.archetype === "greta_baker" ? 4.8 : 4.1;
        const grad = ctx.createLinearGradient(ox - uw / 2, oy, ox + uw / 2, oy);
        if (p.archetype === "greta_baker") {
          grad.addColorStop(0, shaded ? p.shirtShade : p.shirt);
          grad.addColorStop(1, p.shirtShade);
        } else {
          grad.addColorStop(0, shaded ? p.outer : p.outerLight);
          grad.addColorStop(1, p.outerShade);
        }
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.roundRect(ox - uw / 2, oy - 1, uw, 14.5, 2.1);
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();
      });

      // Forearm + cuff + sculpted hand + detailed period accessory
      this.addPainted(foreRoot, 24, 34, 0.5, 0.08, (ctx, ox, oy) => {
        const fw = 3.4;
        if (p.archetype === "greta_baker") {
          // Rolled sleeve cuff + slender forearm
          const sGrad = ctx.createLinearGradient(ox - fw / 2, oy, ox + fw / 2, oy);
          sGrad.addColorStop(0, shaded ? p.skinShade : p.skin);
          sGrad.addColorStop(1, p.skinShade);
          ctx.fillStyle = sGrad;
          ctx.beginPath();
          ctx.roundRect(ox - fw / 2, oy, fw, 11.5, 1.5);
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.8;
          ctx.stroke();
        } else {
          const cGrad = ctx.createLinearGradient(ox - fw / 2, oy, ox + fw / 2, oy);
          cGrad.addColorStop(0, shaded ? p.outer : p.outerLight);
          cGrad.addColorStop(1, p.outerShade);
          ctx.fillStyle = cGrad;
          ctx.beginPath();
          ctx.roundRect(ox - fw / 2, oy, fw, 10.6, 1.4);
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.85;
          ctx.stroke();
          // Crisp white shirt cuff
          ctx.fillStyle = p.shirt;
          ctx.fillRect(ox - fw / 2 - 0.1, oy + 9.2, fw + 0.2, 1.8);
        }

        // Sculpted hand
        ctx.fillStyle = shaded ? p.skinShade : p.skin;
        ctx.beginPath();
        ctx.ellipse(ox, oy + 12.6, 1.9, 2.2, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.8;
        ctx.stroke();

        // Detailed period props
        if (withProp) {
          if (p.archetype === "hans_garrison") {
            // Brass Garrison patrol lantern with warm glowing glass & bail handle
            ctx.strokeStyle = "#3a291a";
            ctx.lineWidth = 1.1;
            ctx.beginPath();
            ctx.arc(ox, oy + 15.0, 2.0, Math.PI, 0);
            ctx.stroke();

            const lGrad = ctx.createRadialGradient(ox, oy + 19.8, 0.5, ox, oy + 19.8, 4.2);
            lGrad.addColorStop(0, "#fff8cf");
            lGrad.addColorStop(0.55, "#f5be51");
            lGrad.addColorStop(1, "#b87928");
            ctx.fillStyle = lGrad;
            ctx.beginPath();
            ctx.roundRect(ox - 3.0, oy + 16.2, 6.0, 7.6, 1.0);
            ctx.fill();
            ctx.strokeStyle = INK;
            ctx.lineWidth = 0.85;
            ctx.stroke();
            // Brass top/bottom caps & cage bars
            ctx.fillStyle = "#4d3c28";
            ctx.fillRect(ox - 3.6, oy + 15.2, 7.2, 1.6);
            ctx.fillRect(ox - 3.6, oy + 23.2, 7.2, 1.6);
          } else if (p.archetype === "greta_baker") {
            // Woven wicker basket with golden crusty Shiganshina loaf & cloth liner
            ctx.fillStyle = "#cc8c43";
            ctx.beginPath();
            ctx.ellipse(ox + 1.8, oy + 14.2, 5.2, 2.9, -0.06, 0, Math.PI * 2);
            ctx.fill();
            ctx.strokeStyle = INK;
            ctx.lineWidth = 0.8;
            ctx.stroke();
            // Crust score marks on loaf
            ctx.strokeStyle = "#8c5620";
            ctx.lineWidth = 0.7;
            ctx.beginPath();
            ctx.moveTo(ox - 0.8, oy + 13.0);
            ctx.lineTo(ox + 0.6, oy + 15.0);
            ctx.moveTo(ox + 2.2, oy + 12.8);
            ctx.lineTo(ox + 3.6, oy + 14.8);
            ctx.stroke();

            // Woven basket body
            ctx.fillStyle = "#9d7444";
            ctx.beginPath();
            ctx.moveTo(ox - 5.2, oy + 14.6);
            ctx.lineTo(ox + 8.6, oy + 14.6);
            ctx.lineTo(ox + 6.8, oy + 20.0);
            ctx.lineTo(ox - 3.4, oy + 20.0);
            ctx.closePath();
            ctx.fill();
            ctx.strokeStyle = INK;
            ctx.lineWidth = 0.85;
            ctx.stroke();
            // Basket weave lines
            ctx.strokeStyle = "rgba(45, 30, 16, 0.45)";
            ctx.lineWidth = 0.6;
            ctx.beginPath();
            ctx.moveTo(ox - 4.4, oy + 17.2);
            ctx.lineTo(ox + 7.6, oy + 17.2);
            ctx.stroke();
          } else {
            // 19th-century leather doctor's satchel with stitched flap & brass clasp
            const sGrad = ctx.createLinearGradient(ox - 5, oy + 14, ox + 5, oy + 22);
            sGrad.addColorStop(0, "#6b472d");
            sGrad.addColorStop(1, "#3f2717");
            ctx.fillStyle = sGrad;
            ctx.beginPath();
            ctx.roundRect(ox - 5.0, oy + 14.2, 10.0, 8.2, 1.8);
            ctx.fill();
            ctx.strokeStyle = INK;
            ctx.lineWidth = 0.85;
            ctx.stroke();
            // Flap seam & brass lock
            ctx.fillStyle = "#362012";
            ctx.fillRect(ox - 5.0, oy + 16.4, 10.0, 1.3);
            ctx.fillStyle = "#d1ab60";
            ctx.fillRect(ox - 1.3, oy + 15.8, 2.6, 2.4);
          }
        }
      });

      armRoot.setChildIndex(foreRoot, armRoot.children.length - 1);
    };

    buildArm(this.backArmRoot, this.backForearmRoot, false, false);
    buildArm(this.frontArmRoot, this.frontForearmRoot, true, true);
  }

  private paintHeadAndHair(): void {
    const p = this.spec;
    const isSide = this.facing === "E" || this.facing === "W";
    const facingBack = this.facing === "N";

    // 1. Sculpted mature Attack on Titan head (proportioned ~1:7.3: rx=4.7, ry=5.8)
    this.addPainted(this.headArtNode, 20, 22, 0.5, 0.5, (ctx, ox, oy) => {
      if (isSide) {
        const grad = ctx.createLinearGradient(ox - 4, oy - 5, ox + 5, oy + 5);
        grad.addColorStop(0, p.skinLight);
        grad.addColorStop(0.65, p.skin);
        grad.addColorStop(1, p.skinShade);
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.moveTo(ox - 4.2, oy - 3.8);
        ctx.quadraticCurveTo(ox - 4.6, oy + 1.5, ox - 2.6, oy + 4.4);
        ctx.lineTo(ox + 1.2, oy + 5.7); // angular chin
        ctx.lineTo(ox + 3.4, oy + 3.8);
        ctx.lineTo(ox + 4.1, oy + 2.0);
        ctx.lineTo(ox + 5.2, oy + 0.9); // sculpted anime nose tip
        ctx.lineTo(ox + 4.1, oy - 0.5);
        ctx.lineTo(ox + 4.0, oy - 3.8);
        ctx.quadraticCurveTo(ox + 1.8, oy - 5.8, ox - 1.8, oy - 5.8);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();

        // Ear with inner contour
        ctx.fillStyle = p.skinShade;
        ctx.beginPath();
        ctx.ellipse(ox - 1.1, oy + 1.0, 1.1, 1.8, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else {
        // Subtle ears
        ctx.fillStyle = p.skinShade;
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.7;
        ctx.beginPath();
        ctx.ellipse(ox - 4.7, oy + 0.9, 1.0, 1.6, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.ellipse(ox + 4.7, oy + 0.9, 1.0, 1.6, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();

        // Slender sculpted Attack on Titan face with soft cel-shading
        const jaw = p.archetype === "hans_garrison" ? 3.7 : 3.2;
        const grad = ctx.createLinearGradient(ox - 4.5, oy - 4, ox + 4.5, oy + 5);
        grad.addColorStop(0, p.skinLight);
        grad.addColorStop(0.58, p.skin);
        grad.addColorStop(1, p.skinShade);
        ctx.fillStyle = grad;

        ctx.beginPath();
        ctx.moveTo(ox - 4.6, oy - 2.6);
        ctx.quadraticCurveTo(ox - 4.8, oy + 1.4, ox - jaw, oy + 4.1);
        ctx.quadraticCurveTo(ox - 1.4, oy + 5.7, ox, oy + 5.9);
        ctx.quadraticCurveTo(ox + 1.4, oy + 5.7, ox + jaw, oy + 4.1);
        ctx.quadraticCurveTo(ox + 4.8, oy + 1.4, ox + 4.6, oy - 2.6);
        ctx.quadraticCurveTo(ox + 2.6, oy - 5.5, ox, oy - 5.5);
        ctx.quadraticCurveTo(ox - 2.6, oy - 5.5, ox - 4.6, oy - 2.6);
        ctx.closePath();
        ctx.fill();

        if (!facingBack) {
          // Subtle cheek warmth / character-specific age traits
          if (p.archetype === "greta_baker") {
            ctx.fillStyle = "rgba(229, 156, 139, 0.32)";
            ctx.beginPath();
            ctx.ellipse(ox - 2.6, oy + 2.3, 1.3, 0.65, 0, 0, Math.PI * 2);
            ctx.ellipse(ox + 2.6, oy + 2.3, 1.3, 0.65, 0, 0, Math.PI * 2);
            ctx.fill();
          } else if (p.archetype === "albrecht_doctor") {
            // Subtle nasolabial & crow's-feet age lines for 52yo Dr. Albrecht
            ctx.strokeStyle = "rgba(155, 118, 92, 0.72)";
            ctx.lineWidth = 0.6;
            ctx.beginPath();
            ctx.moveTo(ox - 2.3, oy + 2.6);
            ctx.lineTo(ox - 1.5, oy + 3.9);
            ctx.moveTo(ox + 2.3, oy + 2.6);
            ctx.lineTo(ox + 1.5, oy + 3.9);
            ctx.stroke();
          } else if (p.archetype === "hans_garrison") {
            // Subtle jaw shadow / rugged veteran stubble
            ctx.fillStyle = "rgba(86, 66, 52, 0.18)";
            ctx.beginPath();
            ctx.moveTo(ox - 3.0, oy + 3.7);
            ctx.quadraticCurveTo(ox, oy + 5.8, ox + 3.0, oy + 3.7);
            ctx.quadraticCurveTo(ox, oy + 4.6, ox - 3.0, oy + 3.7);
            ctx.fill();
          }

          // Expressive anime nose bridge & subtle shadow
          ctx.strokeStyle = p.skinShade;
          ctx.lineWidth = 0.75;
          ctx.beginPath();
          ctx.moveTo(ox, oy + 1.4);
          ctx.lineTo(ox + 0.55, oy + 2.6);
          ctx.lineTo(ox - 0.2, oy + 2.8);
          ctx.stroke();
        }

        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.beginPath();
        ctx.moveTo(ox - 4.6, oy - 2.6);
        ctx.quadraticCurveTo(ox - 4.8, oy + 1.4, ox - jaw, oy + 4.1);
        ctx.quadraticCurveTo(ox - 1.4, oy + 5.7, ox, oy + 5.9);
        ctx.quadraticCurveTo(ox + 1.4, oy + 5.7, ox + jaw, oy + 4.1);
        ctx.quadraticCurveTo(ox + 4.8, oy + 1.4, ox + 4.6, oy - 2.6);
        ctx.quadraticCurveTo(ox + 2.6, oy - 5.5, ox, oy - 5.5);
        ctx.quadraticCurveTo(ox - 2.6, oy - 5.5, ox - 4.6, oy - 2.6);
        ctx.closePath();
        ctx.stroke();
      }
    });

    // 2. Multi-strand painted anime hair with soft highlight ribbon & individual locks
    this.addPainted(this.hairFrontNode, 24, 26, 0.5, 0.52, (ctx, ox, oy) => {
      const hGrad = ctx.createLinearGradient(ox - 5, oy - 7, ox + 5, oy + 4);
      hGrad.addColorStop(0, p.hairHighlight);
      hGrad.addColorStop(0.45, p.hair);
      hGrad.addColorStop(1, p.hairShade);
      ctx.fillStyle = hGrad;

      if (facingBack) {
        // Back of head layered hair with strand lines
        ctx.beginPath();
        ctx.ellipse(ox, oy - 0.6, 5.2, 5.9, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.85;
        ctx.stroke();

        // Fine painted hair strand grooves
        ctx.strokeStyle = p.hairShade;
        ctx.lineWidth = 0.6;
        for (const sx of [-2.4, -0.8, 0.9, 2.5]) {
          ctx.beginPath();
          ctx.moveTo(ox + sx * 0.6, oy - 5.4);
          ctx.quadraticCurveTo(ox + sx, oy, ox + sx * 0.85, oy + 4.5);
          ctx.stroke();
        }

        if (p.archetype === "greta_baker") {
          // Braided copper bun + linen hair ribbon
          ctx.fillStyle = hGrad;
          ctx.beginPath();
          ctx.arc(ox, oy - 5.6, 3.1, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 0.8;
          ctx.stroke();
          ctx.fillStyle = "#efe8da";
          ctx.beginPath();
          ctx.ellipse(ox, oy - 3.1, 3.4, 0.95, 0, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
        return;
      }

      // Sculpted anime crown + individually tapered curved bangs (Wit Studio style!)
      ctx.beginPath();
      ctx.moveTo(ox - 5.2, oy - 0.2);
      ctx.quadraticCurveTo(ox - 5.5, oy - 4.4, ox - 2.8, oy - 6.6);
      ctx.quadraticCurveTo(ox, oy - 7.3, ox + 2.8, oy - 6.6);
      ctx.quadraticCurveTo(ox + 5.5, oy - 4.4, ox + 5.2, oy - 0.2);
      // Individual swept bang tips
      ctx.lineTo(ox + 4.1, oy - 1.8);
      ctx.lineTo(ox + 3.2, oy + 0.1);
      ctx.lineTo(ox + 1.8, oy - 2.2);
      ctx.lineTo(ox + 0.5, oy - 0.1);
      ctx.lineTo(ox - 0.9, oy - 2.3);
      ctx.lineTo(ox - 2.3, oy - 0.2);
      ctx.lineTo(ox - 3.8, oy - 2.0);
      ctx.lineTo(ox - 4.6, oy - 0.4);
      ctx.closePath();
      ctx.fill();
      ctx.strokeStyle = INK;
      ctx.lineWidth = 0.85;
      ctx.stroke();

      // Anisotropic anime hair sheen ribbon
      ctx.strokeStyle = p.hairHighlight;
      ctx.lineWidth = 1.25;
      ctx.globalAlpha = 0.62;
      ctx.beginPath();
      ctx.moveTo(ox - 3.2, oy - 4.4);
      ctx.quadraticCurveTo(ox, oy - 5.2, ox + 3.0, oy - 4.2);
      ctx.stroke();
      ctx.globalAlpha = 1;

      if (p.archetype === "hans_garrison") {
        // Tousled rugged top locks + silver temple streaks
        ctx.fillStyle = hGrad;
        ctx.beginPath();
        ctx.moveTo(ox - 3.8, oy - 5.0);
        ctx.lineTo(ox - 2.2, oy - 8.1);
        ctx.lineTo(ox - 0.5, oy - 5.6);
        ctx.lineTo(ox + 1.4, oy - 7.9);
        ctx.lineTo(ox + 3.2, oy - 5.1);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.75;
        ctx.stroke();
        // Silver veteran temples
        ctx.fillStyle = "#8a857e";
        ctx.fillRect(ox - 4.9, oy - 1.0, 1.0, 3.0);
        ctx.fillRect(ox + 3.9, oy - 1.0, 1.0, 3.0);
      } else if (p.archetype === "greta_baker") {
        // High copper bun + linen headband + slender curving cheek locks
        ctx.fillStyle = hGrad;
        ctx.beginPath();
        ctx.arc(ox, oy - 7.5, 2.9, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.8;
        ctx.stroke();

        // Linen headband
        ctx.strokeStyle = "#f2ebdc";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(ox - 4.3, oy - 4.6);
        ctx.quadraticCurveTo(ox, oy - 5.7, ox + 4.3, oy - 4.6);
        ctx.stroke();

        // Slender curved side locks framing cheeks
        ctx.fillStyle = p.hairShade;
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.7;
        ctx.beginPath();
        ctx.moveTo(ox - 5.0, oy - 1.4);
        ctx.quadraticCurveTo(ox - 5.6, oy + 2.4, ox - 4.5, oy + 5.6);
        ctx.quadraticCurveTo(ox - 3.8, oy + 2.4, ox - 4.0, oy - 1.2);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(ox + 5.0, oy - 1.4);
        ctx.quadraticCurveTo(ox + 5.6, oy + 2.4, ox + 4.5, oy + 5.6);
        ctx.quadraticCurveTo(ox + 3.8, oy + 2.4, ox + 4.0, oy - 1.2);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      } else {
        // Dr. Albrecht: neat silver-grey parted gentleman's hair + sculpted sideburns
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.75;
        ctx.beginPath();
        ctx.moveTo(ox - 1.9, oy - 6.2);
        ctx.lineTo(ox - 1.2, oy - 2.1);
        ctx.stroke();
        ctx.fillStyle = p.hairShade;
        ctx.fillRect(ox - 4.9, oy - 0.8, 1.2, 3.6);
        ctx.fillRect(ox + 3.7, oy - 0.8, 1.2, 3.6);
      }
    });
  }

  /** Repaints only the live expressive eyes, eyebrows, glasses & mouth (5 expressions + blink + talk). */
  private rebuildFaceOverlay(): void {
    this.faceOverlayNode.removeChildren();
    if (this.faceTexture && this.faceTexture !== Texture.WHITE) {
      this.faceTexture.destroy(true);
      this.faceTexture = null;
    }
    if (this.facing === "N") return;

    const p = this.spec;
    const isSide = this.facing === "E" || this.facing === "W";
    const expr = this.expression;

    const { sprite, texture } = makePaintedSprite(18, 18, 0.5, 0.5, (ctx, ox, oy) => {
      const eyeY = oy + 0.5;
      const positions = isSide ? [ox + 1.9] : [ox - 2.0, ox + 2.0];

      // 1. Eyes & Eyebrows tuned to the 5 facial expressions
      for (const ex of positions) {
        const isLeft = ex < ox;
        const ew = isSide ? 1.6 : 2.15;
        let eh = p.archetype === "greta_baker" ? 1.85 : 1.55;
        if (expr === "surprised") eh *= 1.25;
        if (expr === "anxious") eh *= 0.88;

        if (this.isBlinking || this.mode === "rest") {
          ctx.strokeStyle = INK;
          ctx.lineWidth = 1.05;
          ctx.beginPath();
          ctx.moveTo(ex - ew / 2, eyeY + 0.2);
          ctx.quadraticCurveTo(ex, eyeY + 0.8, ex + ew / 2, eyeY + 0.2);
          ctx.stroke();
        } else if (expr === "happy") {
          // Warm happy smiling eyes
          ctx.fillStyle = "#faf8f4";
          ctx.beginPath();
          ctx.roundRect(ex - ew / 2, eyeY - eh * 0.45, ew, eh * 0.85, 0.6);
          ctx.fill();
          ctx.fillStyle = p.eyeColor;
          ctx.beginPath();
          ctx.arc(ex, eyeY + 0.05, eh * 0.42, 0, Math.PI * 2);
          ctx.fill();
          ctx.fillStyle = "#ffffff";
          ctx.beginPath();
          ctx.arc(ex - 0.38, eyeY - 0.28, 0.34, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = INK;
          ctx.lineWidth = 1.15;
          ctx.beginPath();
          ctx.moveTo(ex - ew / 2 - 0.2, eyeY - 0.3);
          ctx.quadraticCurveTo(ex, eyeY - eh * 0.72, ex + ew / 2 + 0.2, eyeY - 0.3);
          ctx.stroke();
        } else {
          // Detailed multi-tone anime iris + pupil + dual specular catchlights
          ctx.fillStyle = "#faf8f4";
          ctx.beginPath();
          ctx.roundRect(ex - ew / 2, eyeY - eh / 2, ew, eh, 0.6);
          ctx.fill();

          const irisR = expr === "surprised" ? eh * 0.34 : eh * 0.44;
          const pupilY = expr === "sad" ? eyeY + 0.25 : eyeY + 0.05;
          ctx.fillStyle = p.eyeColor;
          ctx.beginPath();
          ctx.arc(ex, pupilY, irisR, 0, Math.PI * 2);
          ctx.fill();
          ctx.fillStyle = p.eyeDark;
          ctx.beginPath();
          ctx.arc(ex, pupilY - 0.1, irisR * 0.62, 0, Math.PI * 2);
          ctx.fill();

          // Dual anime specular catchlights
          ctx.fillStyle = "#ffffff";
          ctx.beginPath();
          ctx.arc(ex - 0.35, pupilY - 0.3, 0.32, 0, Math.PI * 2);
          ctx.fill();
          ctx.globalAlpha = 0.72;
          ctx.beginPath();
          ctx.arc(ex + 0.32, pupilY + 0.28, 0.18, 0, Math.PI * 2);
          ctx.fill();
          ctx.globalAlpha = 1;

          // Thick Wit Studio upper lash curve
          ctx.strokeStyle = INK;
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.moveTo(ex - ew / 2 - 0.25, eyeY - eh / 2 + 0.1);
          ctx.quadraticCurveTo(ex, eyeY - eh / 2 - 0.4, ex + ew / 2 + 0.25, eyeY - eh / 2 + 0.15);
          ctx.stroke();
        }

        // Expressive eyebrows driven by FacialExpression
        ctx.strokeStyle = p.hairShade;
        ctx.lineWidth = 0.85;
        let innerOff = 0;
        let outerOff = 0;
        if (expr === "anxious") {
          innerOff = 0.65;
          outerOff = -0.3;
        } else if (expr === "sad") {
          innerOff = -0.55;
          outerOff = 0.5;
        } else if (expr === "surprised") {
          innerOff = -0.7;
          outerOff = -0.65;
        } else if (expr === "happy") {
          innerOff = -0.35;
          outerOff = -0.2;
        } else if (p.archetype === "hans_garrison") {
          innerOff = 0.25;
        }

        const browY = eyeY - eh / 2 - 1.35;
        const leftY = isLeft ? browY + outerOff : browY + innerOff;
        const rightY = isLeft ? browY + innerOff : browY + outerOff;
        ctx.beginPath();
        ctx.moveTo(ex - 1.2, leftY);
        ctx.lineTo(ex + 1.2, rightY);
        ctx.stroke();
      }

      // Subtle sweat drop on anxious expression
      if (expr === "anxious" && !isSide) {
        ctx.fillStyle = "rgba(182, 224, 245, 0.85)";
        ctx.strokeStyle = INK_SOFT;
        ctx.lineWidth = 0.45;
        ctx.beginPath();
        ctx.moveTo(ox + 3.4, oy - 1.6);
        ctx.quadraticCurveTo(ox + 4.1, oy - 0.2, ox + 3.4, oy + 0.1);
        ctx.quadraticCurveTo(ox + 2.7, oy - 0.2, ox + 3.4, oy - 1.6);
        ctx.fill();
        ctx.stroke();
      }

      // Round 19th-century wire-frame spectacles with glass reflection for Dr. Albrecht
      if (p.archetype === "albrecht_doctor") {
        for (const ex of positions) {
          ctx.fillStyle = "rgba(220, 240, 255, 0.20)";
          ctx.strokeStyle = "#363028";
          ctx.lineWidth = 0.72;
          ctx.beginPath();
          ctx.arc(ex, eyeY + 0.1, 1.65, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
          // Diagonal lens glint
          ctx.strokeStyle = "rgba(255,255,255,0.55)";
          ctx.lineWidth = 0.45;
          ctx.beginPath();
          ctx.moveTo(ex - 0.9, eyeY - 0.7);
          ctx.lineTo(ex - 0.2, eyeY - 1.1);
          ctx.stroke();
        }
        if (!isSide) {
          ctx.strokeStyle = "#363028";
          ctx.lineWidth = 0.72;
          ctx.beginPath();
          ctx.moveTo(ox - 0.35, eyeY);
          ctx.lineTo(ox + 0.35, eyeY);
          ctx.stroke();
        }
      }

      // 2. Expressive Mouth (live expression + talk lip-sync)
      const mx = isSide ? ox + 2.8 : ox;
      const my = oy + 3.9;

      if (this.mouthOpen) {
        ctx.fillStyle = "#6e3830";
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.65;
        ctx.beginPath();
        ctx.ellipse(mx, my, 1.15, 0.85, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else if (expr === "surprised") {
        ctx.fillStyle = "#6e3830";
        ctx.strokeStyle = INK;
        ctx.lineWidth = 0.65;
        ctx.beginPath();
        ctx.ellipse(mx, my + 0.1, 0.85, 1.0, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else if (expr === "happy") {
        ctx.strokeStyle = "#8a4d40";
        ctx.lineWidth = 0.85;
        ctx.beginPath();
        ctx.moveTo(mx - 1.35, my - 0.2);
        ctx.quadraticCurveTo(mx, my + 0.95, mx + 1.35, my - 0.2);
        ctx.stroke();
      } else if (expr === "sad" || expr === "anxious") {
        ctx.strokeStyle = "#7c473b";
        ctx.lineWidth = 0.82;
        ctx.beginPath();
        ctx.moveTo(mx - 1.15, my + 0.35);
        ctx.quadraticCurveTo(mx, my - 0.45, mx + 1.15, my + 0.35);
        ctx.stroke();
      } else {
        ctx.strokeStyle = "#7e4c3f";
        ctx.lineWidth = 0.82;
        ctx.beginPath();
        ctx.moveTo(mx - 1.05, my);
        ctx.quadraticCurveTo(mx, my + (p.archetype === "greta_baker" ? 0.45 : 0.05), mx + 1.05, my);
        ctx.stroke();
      }
    });

    if (texture !== Texture.WHITE) this.faceTexture = texture;
    this.faceOverlayNode.addChild(sprite);
  }

  private redrawEmote(): void {
    const g = this.emoteGfx;
    g.clear();
    if (this.mode === "talk") {
      g.visible = true;
      g.roundRect(-7, -5, 14, 9, 3);
      g.fill({ color: 0xf6eedf, alpha: 0.94 });
      g.stroke({ color: 0x1c1511, width: 0.9 });
      g.circle(-3, -0.5, 0.95);
      g.circle(0, -0.5, 0.95);
      g.circle(3, -0.5, 0.95);
      g.fill(0x352820);
    } else if (this.mode === "work") {
      g.visible = true;
      g.circle(0, -1, 4.6);
      g.fill({ color: 0x352c24, alpha: 0.88 });
      g.stroke({ color: 0xd4ad66, width: 0.9 });
      g.rect(-1.9, -1.6, 3.8, 1.3);
      g.fill(0xf6eedf);
    } else {
      g.visible = false;
    }
  }
}
