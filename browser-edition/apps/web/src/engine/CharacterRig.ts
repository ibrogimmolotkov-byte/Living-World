import { Container, Graphics, Sprite, Text, TextStyle, type Texture } from "pixi.js";

export type FacingDir = "S" | "N" | "E" | "W";
export type AnimMode = "idle" | "walk" | "work" | "talk" | "rest";
export type HairStyle =
  | "spiky"
  | "bob"
  | "ponytail"
  | "braids"
  | "bun"
  | "parted"
  | "wavy"
  | "cap";

export type GarmentType = "trousers" | "skirt" | "garrison" | "coat";

export interface AnimeCharacterProfile {
  skin: number;
  skinShade: number;
  hair: number;
  hairShade: number;
  hairHighlight: number;
  hairStyle: HairStyle;
  eyeColor: number;
  shirt: number;
  tunic: number;
  tunicShade: number;
  tunicAccent: number;
  pants: number;
  pantsShade: number;
  boots: number;
  garment: GarmentType;
  heightScale: number;
  shoulderWidth: number;
  cloak?: number;
  apron?: number;
  shawl?: number;
  hasTool?: "hammer" | "bread" | "scroll" | "lantern" | "none";
}

// Wit Studio / Attack on Titan warm dark charcoal-sepia ink
const INK = 0x28332f;
const INK_SOFT = 0x46524a;

const LABEL_STYLE = new TextStyle({
  fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
  fontSize: 9,
  fontWeight: "600",
  fill: 0xf4ecdc,
  stroke: { color: 0x263a35, width: 2.1 },
});

function hashString(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/**
 * Deterministic Attack on Titan 19th-century Shiganshina appearance generator
 * for the Player and all 20 real NPCs (realistic proportions, muted European palette).
 */
export function buildCharacterProfile(
  name: string,
  role: string,
  isPlayer: boolean
): AnimeCharacterProfile {
  const hash = hashString(`${name}:${role}`);

  if (isPlayer) {
    return {
      skin: 0xf1d6be,
      skinShade: 0xd9b597,
      hair: 0x2f2621,
      hairShade: 0x1e1814,
      hairHighlight: 0x52443b,
      hairStyle: "parted",
      eyeColor: 0x4b6b59,
      shirt: 0xe6decb,
      tunic: 0x43756e,
      tunicShade: 0x31544e,
      tunicAccent: 0xc7a16c,
      pants: 0x46545a,
      pantsShade: 0x2e3c42,
      boots: 0x3b281c,
      garment: "trousers",
      heightScale: 1.0,
      shoulderWidth: 1.0,
      cloak: 0x366154,
      hasTool: "none",
    };
  }

  // Natural European Attack on Titan hair palette (no neon fantasy colors)
  const hairPalette: Array<[number, number, number]> = [
    [0x2b231e, 0x1b1512, 0x4c3f37], // dark espresso
    [0x5c3e2c, 0x402a1d, 0x805a42], // chestnut brown
    [0x8f6b43, 0x6b4e2e, 0xb38d61], // muted warm brown
    [0xbfa273, 0x967c52, 0xd9c094], // wheat blonde
    [0x733e2c, 0x522a1d, 0x965742], // muted auburn
    [0x45403c, 0x2e2a27, 0x66605a], // iron brown-grey
    [0x9a948c, 0x767069, 0xbbb5ad], // elder silver-grey
    [0x3c322b, 0x27201b, 0x5e5045], // umber brown
  ];

  const skinPalette: Array<[number, number]> = [
    [0xf3dac3, 0xdab89b],
    [0xedd0b6, 0xd2ae90],
    [0xe8c7ab, 0xcba586],
    [0xf5dfca, 0xdec0a4],
  ];

  const eyePalette = [0x4c5f4e, 0x5b4a3a, 0x4a5b6b, 0x6b583e, 0x3e4a47];

  const [hair, hairShade, hairHighlight] = hairPalette[hash % hairPalette.length];
  const [skin, skinShade] = skinPalette[(hash >>> 3) % skinPalette.length];
  const eyeColor = eyePalette[(hash >>> 6) % eyePalette.length];

  const lowerRole = role.toLowerCase();
  const isFemaleName =
    /(анна|мария|клара|эльза|грета|ханна|лина|марта|мина|нора|софи|тесса|anna|maria|clara|elsa|greta|hanna|lina|martha|mina|nora|sophie|tessa|petra|carla|sasha|historia|frieda)/i.test(
      name
    );

  // Garrison Regiment (Wall Maria / Shiganshina Guard)
  if (lowerRole.includes("guard") || lowerRole.includes("watch") || lowerRole.includes("soldier")) {
    return {
      skin,
      skinShade,
      hair,
      hairShade,
      hairHighlight,
      hairStyle: isFemaleName ? "ponytail" : hash % 2 === 0 ? "parted" : "spiky",
      eyeColor,
      shirt: 0xe6dfd0,
      tunic: 0x9b805c, // iconic Garrison khaki-tan short jacket
      tunicShade: 0x7b6344,
      tunicAccent: 0x8f3a36, // Garrison Rose accent
      pants: 0xded7c8, // cream riding breeches
      pantsShade: 0xc2b9a7,
      boots: 0x442d1e,
      garment: "garrison",
      heightScale: isFemaleName ? 0.97 : 1.04,
      shoulderWidth: isFemaleName ? 0.92 : 1.06,
      hasTool: "lantern",
    };
  }

  // Blacksmith / Artisan
  if (lowerRole.includes("blacksmith") || lowerRole.includes("smith")) {
    return {
      skin,
      skinShade,
      hair,
      hairShade,
      hairHighlight,
      hairStyle: "spiky",
      eyeColor,
      shirt: 0xdcd2be,
      tunic: 0x524943,
      tunicShade: 0x39322e,
      tunicAccent: 0x6b452d,
      pants: 0x3b3733,
      pantsShade: 0x282522,
      boots: 0x2e2017,
      garment: "trousers",
      heightScale: 1.05,
      shoulderWidth: 1.12,
      apron: 0x5c3d28, // heavy leather smithing apron
      hasTool: "hammer",
    };
  }

  // Baker
  if (lowerRole.includes("baker")) {
    return {
      skin,
      skinShade,
      hair,
      hairShade,
      hairHighlight,
      hairStyle: isFemaleName ? "bun" : "cap",
      eyeColor,
      shirt: 0xebe3d3,
      tunic: 0xa76a41,
      tunicShade: 0x75492e,
      tunicAccent: 0xc5aa84,
      pants: 0x574c41,
      pantsShade: 0x3f362e,
      boots: 0x463223,
      garment: isFemaleName ? "skirt" : "trousers",
      heightScale: isFemaleName ? 0.95 : 1.0,
      shoulderWidth: isFemaleName ? 0.9 : 1.02,
      apron: 0xede7da, // flour-dusted linen apron
      hasTool: "bread",
    };
  }

  // Doctor / Scholar / Clerk / Teacher
  if (
    lowerRole.includes("doctor") ||
    lowerRole.includes("teacher") ||
    lowerRole.includes("clerk") ||
    lowerRole.includes("scholar") ||
    lowerRole.includes("mayor")
  ) {
    return {
      skin,
      skinShade,
      hair,
      hairShade,
      hairHighlight,
      hairStyle: isFemaleName ? "bun" : "parted",
      eyeColor,
      shirt: 0xede8dc,
      tunic: 0x46637c, // 19th-century dark slate frock coat
      tunicShade: 0x344959,
      tunicAccent: 0x826c52,
      pants: 0x3c3e42,
      pantsShade: 0x292b2e,
      boots: 0x2e231c,
      garment: isFemaleName ? "skirt" : "coat",
      heightScale: isFemaleName ? 0.96 : 1.02,
      shoulderWidth: isFemaleName ? 0.9 : 1.0,
      hasTool: "scroll",
    };
  }

  // Merchant / Shopkeeper / Tavern / Herbalist / Civilian Townsfolk
  const mutedVestPalettes: Array<[number, number, number, number, number]> = [
    // [tunic, shade, accent, pants/skirt, pantsShade]
    [0x9e694d, 0x724638, 0xd4b384, 0x515d60, 0x35454b], // terracotta and blue slate
    [0x587d5c, 0x3c5949, 0xc8b57c, 0x79664c, 0x554a39], // moss and oat
    [0x9e4e50, 0x743b43, 0xe0c38a, 0x66706b, 0x434d47], // burgundy
    [0x52768e, 0x3a5368, 0xd2b68a, 0x66584a, 0x453e35], // river blue
    [0xb58f4e, 0x80613d, 0x524b39, 0x526153, 0x384b40], // ochre
    [0x826080, 0x5d455e, 0xd4b399, 0x5b5d6b, 0x3f414b], // plum and charcoal
  ];

  const [tunic, tunicShade, tunicAccent, pants, pantsShade] =
    mutedVestPalettes[(hash >>> 9) % mutedVestPalettes.length];

  const femaleHairs: HairStyle[] = ["bun", "braids", "bob", "wavy", "ponytail"];
  const maleHairs: HairStyle[] = ["parted", "spiky", "cap", "wavy"];
  const hairStyle = isFemaleName
    ? femaleHairs[(hash >>> 12) % femaleHairs.length]
    : maleHairs[(hash >>> 12) % maleHairs.length];

  const isShopOrInn =
    lowerRole.includes("merchant") ||
    lowerRole.includes("tavern") ||
    lowerRole.includes("inn") ||
    lowerRole.includes("herbal") ||
    lowerRole.includes("vendor");

  return {
    skin,
    skinShade,
    hair,
    hairShade,
    hairHighlight,
    hairStyle,
    eyeColor,
    shirt: (hash%3===0?0xd4c5a0:hash%3===1?0xe0dccb:0xc3d2bf),
    tunic,
    tunicShade,
    tunicAccent,
    pants,
    pantsShade,
    boots: 0x3e2c1f,
    garment: isFemaleName ? "skirt" : isShopOrInn && hash % 2 === 0 ? "coat" : "trousers",
    heightScale: isFemaleName ? 0.94 + ((hash % 5) * 0.012) : 0.99 + ((hash % 5) * 0.014),
    shoulderWidth: isFemaleName ? 0.88 : 1.02,
    apron: isShopOrInn || (isFemaleName && hash % 3 === 0) ? 0xded6c5 : undefined,
    shawl: isFemaleName && hash % 2 === 1 ? tunicShade : undefined,
    hasTool: lowerRole.includes("merchant") ? "scroll" : "none",
  };
}

/**
 * Realistic Attack on Titan articulated anime character rig (~1:6.5 head-to-body ratio, NO chibi).
 * Uses crisp Wit Studio ink linework, muted 19th-century European clothing,
 * expressive directional ground shadow, 4-direction turning, and procedural activity animations.
 */
export class CharacterRig {
  public readonly container: Container;
  public readonly profile: AnimeCharacterProfile;
  private readonly bodyRoot: Container;
  private readonly shadow: Graphics;
  private readonly backLayer: Graphics;
  private readonly leftLeg: Graphics;
  private readonly rightLeg: Graphics;
  private readonly skirtLayer: Graphics;
  private readonly torso: Graphics;
  private readonly leftArm: Graphics;
  private readonly rightArm: Graphics;
  private readonly headGroup: Container;
  private readonly faceG: Graphics;
  private readonly hairFrontG: Graphics;
  private readonly emoteG: Graphics;
  private readonly selectionRing: Graphics;
  private readonly label: Text;

  private facing: FacingDir = "S";
  private mode: AnimMode = "idle";
  private animTime = 0;
  private blinkTimer = 2.0 + Math.random() * 3.0;
  private isBlinking = false;
  private isSelected = false;
  private readonly isPlayer: boolean;
  private animeSprite:Sprite|null=null;

  constructor(name: string, role: string, isPlayer = false, animeTexture?:Texture) {
    this.isPlayer = isPlayer;
    this.profile = buildCharacterProfile(name, role, isPlayer);

    this.container = new Container();
    this.container.sortableChildren = false;

    this.selectionRing = new Graphics();
    this.container.addChild(this.selectionRing);

    this.shadow = new Graphics();
    this.container.addChild(this.shadow);

    this.bodyRoot = new Container();
    this.bodyRoot.scale.set(this.profile.heightScale, this.profile.heightScale);
    this.container.addChild(this.bodyRoot);

    this.backLayer = new Graphics();
    this.leftLeg = new Graphics();
    this.rightLeg = new Graphics();
    this.skirtLayer = new Graphics();
    this.torso = new Graphics();
    this.leftArm = new Graphics();
    this.rightArm = new Graphics();
    this.headGroup = new Container();
    this.faceG = new Graphics();
    this.hairFrontG = new Graphics();
    this.headGroup.addChild(this.faceG, this.hairFrontG);

    this.emoteG = new Graphics();

    // Realistic tall anime anatomy anchors (feet at y = 0, total height ~56px):
    // Hip at y = -24, Shoulder at y = -39, Head center at y = -47.5
    this.leftLeg.position.set(-2.7, -23.5);
    this.rightLeg.position.set(2.7, -23.5);
    this.leftArm.position.set(-6.4 * this.profile.shoulderWidth, -38.5);
    this.rightArm.position.set(6.4 * this.profile.shoulderWidth, -38.5);
    this.headGroup.position.set(0, -47.5);
    this.emoteG.position.set(0, -61);

    this.bodyRoot.addChild(
      this.backLayer,
      this.leftLeg,
      this.rightLeg,
      this.skirtLayer,
      this.leftArm,
      this.torso,
      this.rightArm,
      this.headGroup,
      this.emoteG
    );

    if(animeTexture){
      this.bodyRoot.visible=false;
      this.animeSprite=new Sprite(animeTexture);
      this.animeSprite.anchor.set(.5,.99);
      this.animeSprite.scale.set(58*this.profile.heightScale/animeTexture.height);
      this.animeSprite.label="anime-resident";
      this.container.addChild(this.animeSprite);
    }

    this.label = new Text({
      text: isPlayer ? "Игрок" : name,
      style: LABEL_STYLE,
    });
    this.label.anchor.set(0.5, 1);
    this.label.position.set(0, -58 * this.profile.heightScale);
    this.container.addChild(this.label);

    this.drawDirectionalShadow();
    this.redrawStaticParts();
    this.redrawSelectionRing();
  }

  public setSelected(selected: boolean): void {
    if (this.isSelected === selected) return;
    this.isSelected = selected;
    this.redrawSelectionRing();
  }

  public setLabelVisible(visible: boolean): void {
    this.label.visible = visible || this.isPlayer || this.isSelected;
  }

  public setActivityState(
    activity: string,
    isMoving: boolean,
    vx: number,
    vy: number
  ): void {
    let nextFacing = this.facing;
    if (isMoving && (Math.abs(vx) > 0.001 || Math.abs(vy) > 0.001)) {
      // Isometric screen projection: dx = vx - vy, dy = vx + vy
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

  public setState(facing: FacingDir, mode: AnimMode): void {
    const facingChanged = this.facing !== facing;
    const modeChanged = this.mode !== mode;
    this.facing = facing;
    this.mode = mode;
    if (facingChanged) {
      this.redrawStaticParts();
    }
    if (modeChanged) {
      this.redrawEmote();
    }
  }

  public update(dtSec: number): void {
    this.animTime += dtSec;

    if(this.animeSprite){
      const moving=this.mode==="walk",t=this.animTime;
      const scale=58*this.profile.heightScale/this.animeSprite.texture.height;
      this.animeSprite.scale.set(this.facing==="W"?-scale:scale,scale*(1+Math.sin(t*2)*.009));
      this.animeSprite.y=moving?-Math.abs(Math.sin(t*8))*1.9:Math.sin(t*1.8)*.35;
      this.animeSprite.rotation=moving?Math.sin(t*8)*.025:0;
      return;
    }
    // Natural eye blink
    this.blinkTimer -= dtSec;
    if (this.blinkTimer <= 0) {
      if (!this.isBlinking) {
        this.isBlinking = true;
        this.blinkTimer = 0.11;
        this.redrawFace();
      } else {
        this.isBlinking = false;
        this.blinkTimer = 2.6 + Math.random() * 3.8;
        this.redrawFace();
      }
    }

    const t = this.animTime;
    const sw = this.profile.shoulderWidth;

    if (this.mode === "walk") {
      const cycle = t * 7.8;
      const stride = Math.sin(cycle);
      const liftBob = Math.abs(Math.cos(cycle)) * 1.3;

      this.bodyRoot.y = -liftBob;
      this.leftLeg.rotation = stride * 0.38;
      this.rightLeg.rotation = -stride * 0.38;
      this.leftArm.rotation = -stride * 0.32;
      this.rightArm.rotation = stride * 0.32;
      this.skirtLayer.skew.x = stride * 0.04;
      this.headGroup.y = -47.5 + Math.sin(cycle * 2) * 0.25;
      this.headGroup.rotation = stride * 0.02;
    } else if (this.mode === "work") {
      const workCycle = t * 4.8;
      const swing = Math.sin(workCycle);
      this.bodyRoot.y = Math.sin(workCycle * 2) * 0.45;
      this.leftLeg.rotation = 0.05;
      this.rightLeg.rotation = -0.05;
      this.skirtLayer.skew.x = 0;
      this.leftArm.rotation = -0.22 + swing * 0.16;
      this.rightArm.rotation = -0.45 + Math.abs(swing) * 0.58;
      this.headGroup.y = -47.2;
      this.headGroup.rotation = 0.05 + swing * 0.025;
    } else if (this.mode === "talk") {
      const talkCycle = t * 3.6;
      this.bodyRoot.y = Math.sin(talkCycle * 0.5) * 0.35;
      this.leftLeg.rotation = 0;
      this.rightLeg.rotation = 0;
      this.skirtLayer.skew.x = 0;
      this.leftArm.rotation = -0.18 + Math.sin(talkCycle) * 0.16;
      this.rightArm.rotation = 0.16 + Math.cos(talkCycle * 1.15) * 0.16;
      this.headGroup.y = -47.5;
      this.headGroup.rotation = Math.sin(talkCycle * 0.65) * 0.04;
    } else if (this.mode === "rest") {
      const breathe = Math.sin(t * 1.5);
      this.bodyRoot.y = 1.6 + breathe * 0.35;
      this.leftLeg.rotation = 0.08;
      this.rightLeg.rotation = -0.08;
      this.skirtLayer.skew.x = 0;
      this.leftArm.rotation = 0.06;
      this.rightArm.rotation = -0.06;
      this.headGroup.y = -47.2 + breathe * 0.2;
      this.headGroup.rotation = 0.05;
    } else {
      // Natural standing idle
      const breathe = Math.sin(t * 1.9);
      this.bodyRoot.y = breathe * 0.3;
      this.leftLeg.rotation = 0;
      this.rightLeg.rotation = 0;
      this.skirtLayer.skew.x = 0;
      this.leftArm.rotation = 0.04 + breathe * 0.02;
      this.rightArm.rotation = -0.04 - breathe * 0.02;
      this.headGroup.y = -47.5 + breathe * 0.18;
      this.headGroup.rotation = 0;
    }

    // Keep arm horizontal pivots matched to shoulder width & facing
    const isSide = this.facing === "E" || this.facing === "W";
    this.leftArm.x = isSide ? -2.2 : -6.2 * sw;
    this.rightArm.x = isSide ? 2.2 : 6.2 * sw;

    if (this.emoteG.visible) {
      this.emoteG.y = -60 + Math.sin(t * 3.0) * 1.4;
    }
  }

  /** Expressive angled directional sunlight shadow projecting down-right onto cobblestones. */
  private drawDirectionalShadow(): void {
    const s = this.shadow;
    s.clear();
    const h = this.profile.heightScale;
    // Contact ambient occlusion right under boots
    s.ellipse(0, 1, 7.5, 3.2);
    s.fill({ color: 0x253a31, alpha: 0.32 });
    // Long directional sunlight cast shadow (down-right at ~30 deg)
    s.poly([
      -5, 0.5,
      5, 0.5,
      20 * h, 8.5 * h,
      14 * h, 11.5 * h,
      -2, 3.2,
    ]);
    s.fill({ color: 0x304b44, alpha: 0.23 });
  }

  private redrawSelectionRing(): void {
    const g = this.selectionRing;
    g.clear();
    if (!this.isSelected && !this.isPlayer) return;
    const color = this.isSelected ? 0xf1c578 : 0x9bd1b1;
    g.ellipse(0, 1, 11.5, 5.2);
    g.stroke({ color, width: this.isSelected ? 1.8 : 1.1, alpha: this.isSelected ? 0.92 : 0.55 });
  }

  private redrawStaticParts(): void {
    const p = this.profile;
    const facingBack = this.facing === "N";
    const facingSide = this.facing === "E" || this.facing === "W";
    const flipX = this.facing === "W" ? -1 : 1;
    const sw = p.shoulderWidth;

    this.bodyRoot.scale.x = flipX * p.heightScale;

    // 1. Back layer: long hair back / cloak / coat tails
    this.backLayer.clear();
    if (p.cloak !== undefined) {
      this.backLayer.poly([
        -6.5 * sw, -39,
        6.5 * sw, -39,
        9.8 * sw, -12,
        2.2 * sw, -9.5,
        -9.6 * sw, -13,
      ]);
      this.backLayer.fill(p.cloak);
      this.backLayer.stroke({ color: INK, width: .9 });
      this.backLayer.poly([2,-38,6.5*sw,-39,9.8*sw,-12,2.2*sw,-9.5]);
      this.backLayer.fill({color:0x24463e,alpha:.68});
      this.backLayer.moveTo(-4,-37).lineTo(-7,-14).stroke({color:0x81a38a,width:1.0,alpha:.75});
    }
    if (p.hairStyle === "wavy" || p.hairStyle === "braids" || p.hairStyle === "ponytail") {
      const len = p.hairStyle === "wavy" ? -28 : -31;
      this.backLayer.roundRect(-5.2, -48, 10.4, 48 + len, 3.5);
      this.backLayer.fill(p.hairShade);
      this.backLayer.stroke({ color: INK, width: 0.95 });
    }

    // 2. Legs (long, realistic 19th-century trousers & tall leather boots)
    const drawLeg = (g: Graphics, isShadedSide: boolean) => {
      g.clear();
      const legW = facingSide ? 4.2 : 4.4;
      const pantCol = isShadedSide ? p.pantsShade : p.pants;
      // Upper trouser / thigh to calf
      g.roundRect(-legW / 2, 0, legW, 13.5, 1.4);
      g.fill(pantCol);
      g.stroke({ color: INK, width: 0.95 });
      // Knee crease line
      g.moveTo(-legW / 2 + 0.6, 9);
      g.lineTo(legW / 2 - 0.6, 9);
      g.stroke({ color: INK_SOFT, width: 0.6, alpha: 0.45 });
      // Tall 19th-century leather boot (calf to sole)
      g.roundRect(-legW / 2 - 0.2, 12.5, legW + 0.4, 10.8, 1.4);
      g.fill(p.boots);
      g.stroke({ color: INK, width: 0.95 });
      // Boot cuff trim
      g.rect(-legW / 2 - 0.2, 12.5, legW + 0.4, 2.0);
      g.fill({ color: 0x000000, alpha: 0.18 });
      // Boot toe cap
      g.roundRect(-legW / 2 - 0.3, 21.2, legW + 1.0, 2.4, 1.1);
      g.fill(0x231710);
    };
    drawLeg(this.leftLeg, false);
    drawLeg(this.rightLeg, true);

    // 3. Long 19th-century European skirt (for townswomen)
    this.skirtLayer.clear();
    if (p.garment === "skirt") {
      const topW = facingSide ? 5.2 : 5.4;
      const botW = facingSide ? 7.8 : 8.6;
      this.skirtLayer.poly([
        -topW, -25,
        topW, -25,
        botW, -4.5,
        -botW, -4.5,
      ]);
      this.skirtLayer.fill(p.pants);
      // Right-side cel shading fold
      this.skirtLayer.poly([
        1.2, -25,
        topW, -25,
        botW, -4.5,
        2.0, -4.5,
      ]);
      this.skirtLayer.fill({ color: p.pantsShade, alpha: 0.8 });
      // Pleat lines
      this.skirtLayer.moveTo(-2.2, -24);
      this.skirtLayer.lineTo(-3.4, -5.2);
      this.skirtLayer.moveTo(1.8, -24);
      this.skirtLayer.lineTo(2.8, -5.2);
      this.skirtLayer.stroke({ color: INK_SOFT, width: 0.65, alpha: 0.45 });
      // Outer crisp ink contour
      this.skirtLayer.poly([
        -topW, -25,
        topW, -25,
        botW, -4.5,
        -botW, -4.5,
      ]);
      this.skirtLayer.stroke({ color: INK, width: 1.05 });

      // Linen apron over skirt
      if (p.apron !== undefined && !facingBack) {
        const aw = facingSide ? 3.8 : 4.8;
        this.skirtLayer.poly([
          -aw * 0.72, -25,
          aw * 0.72, -25,
          aw, -8.5,
          -aw, -8.5,
        ]);
        this.skirtLayer.fill(p.apron);
        this.skirtLayer.stroke({ color: INK, width: 0.8 });
      }
    }

    // 4. Torso: realistic slender waist, shoulders, collar, 19th-century waistcoat / Garrison jacket
    this.torso.clear();
    const shW = (facingSide ? 4.4 : 6.0) * sw;
    const waW = (facingSide ? 3.8 : 4.8) * sw;

    // Neck
    this.torso.rect(-1.8, -42.5, 3.6, 3.8);
    this.torso.fill(p.skinShade);
    this.torso.stroke({ color: INK, width: 0.8 });

    // Base torso shape
    this.torso.poly([
      -shW, -39.5,
      shW, -39.5,
      waW, -24.0,
      -waW, -24.0,
    ]);
    this.torso.fill(p.tunic);

    // Bright cloth edge and slim seam create a painted silhouette.
    this.torso.moveTo(-shW+.8,-38.7).lineTo(-waW+.6,-26.9);
    this.torso.stroke({color:p.tunicAccent,width:.75,alpha:.65});

    // Cel-shaded right half of torso
    this.torso.poly([
      0.8, -39.5,
      shW, -39.5,
      waW, -24.0,
      0.8, -24.0,
    ]);
    this.torso.fill({ color: p.tunicShade, alpha: 0.75 });

    // 19th-century frock coat tail extension
    if (p.garment === "coat") {
      this.torso.poly([
        -waW, -24.2,
        waW, -24.2,
        waW + 1.3, -14.0,
        -waW - 1.3, -14.0,
      ]);
      this.torso.fill(p.tunicShade);
      this.torso.stroke({ color: INK, width: 0.95 });
    }

    if (!facingBack) {
      // Collared linen shirt V-opening + lapel folds & brass waistcoat buttons
      this.torso.poly([
        -2.7, -39.5,
        2.7, -39.5,
        0, -31.8,
      ]);
      this.torso.fill(p.shirt);
      this.torso.stroke({ color: INK_SOFT, width: 0.75 });
      // Collar wings
      this.torso.moveTo(-2.7, -39.5).lineTo(-3.6, -36.6).lineTo(-1.2, -35.8);
      this.torso.moveTo(2.7, -39.5).lineTo(3.6, -36.6).lineTo(1.2, -35.8);
      this.torso.stroke({ color: INK, width: 0.75 });
      if (p.garment !== "garrison") {
        // Subtle 19th-century waistcoat buttons
        this.torso.circle(0, -30.0, 0.55);
        this.torso.circle(0, -27.8, 0.55);
        this.torso.fill(0xc4a468);
      }

      // Garrison Regiment leather harness straps & rose crest
      if (p.garment === "garrison") {
        // Crossed chest straps
        this.torso.moveTo(-shW + 1.2, -39.2);
        this.torso.lineTo(-waW + 1.2, -25.2);
        this.torso.moveTo(shW - 1.2, -39.2);
        this.torso.lineTo(waW - 1.2, -25.2);
        this.torso.stroke({ color: 0x3f2a1d, width: 1.5 });
        // Horizontal chest strap
        this.torso.rect(-waW - 0.2, -32.5, (waW + 0.2) * 2, 1.6);
        this.torso.fill(0x3f2a1d);
        // Rose emblem pocket patch
        this.torso.rect(1.4, -36.5, 2.2, 2.4);
        this.torso.fill(p.tunicAccent);
      }

      // Leather belt & brass buckle
      this.torso.rect(-waW - 0.3, -26.2, (waW + 0.3) * 2, 2.2);
      this.torso.fill(0x3a281c);
      this.torso.rect(-1.2, -26.0, 2.4, 1.8);
      this.torso.fill(0xb9985a);

      if(this.isPlayer){
        // Traveler's stitched leather shoulder bag; recognizable player silhouette.
        this.torso.moveTo(-shW+.8,-39).lineTo(waW-.3,-25).stroke({color:0x8b633f,width:1.7});
        this.torso.roundRect(waW-2.7,-27,4.9,5.8,1.2).fill(0xaa754b).stroke({color:0x4f3d31,width:.7});
        this.torso.rect(waW-1,-25,1.1,.8).fill(0xe0ba72);
      }
      // Work apron bib (blacksmith / baker / shop)
      if (p.apron !== undefined && p.garment !== "skirt") {
        this.torso.roundRect(-waW * 0.78, -33.0, waW * 1.56, 17.5, 1.4);
        this.torso.fill(p.apron);
        this.torso.stroke({ color: INK, width: 0.85 });
      }
    } else if (p.garment === "garrison") {
      // Garrison emblem on back of cropped jacket
      this.torso.roundRect(-2.4, -36.5, 4.8, 5.2, 1.0);
      this.torso.fill(p.tunicAccent);
      this.torso.stroke({ color: INK, width: 0.65 });
    }

    // Shawl across shoulders for some townswomen
    if (p.shawl !== undefined) {
      this.torso.poly([
        -shW - 0.4, -39.2,
        shW + 0.4, -39.2,
        waW + 0.6, -33.2,
        -waW - 0.6, -33.2,
      ]);
      this.torso.fill({ color: p.shawl, alpha: 0.92 });
      this.torso.stroke({ color: INK, width: 0.85 });
    }

    // Crisp outer torso ink contour
    this.torso.poly([
      -shW, -39.5,
      shW, -39.5,
      waW, -24.0,
      -waW, -24.0,
    ]);
    this.torso.stroke({ color: INK, width: 1.05 });

    // 5. Arms (slender realistic sleeves + cuffs + hands + tools)
    const drawArm = (g: Graphics, withTool: boolean, shaded: boolean) => {
      g.clear();
      const sleeveCol = p.garment === "garrison" ? (shaded ? p.tunicShade : p.tunic) : p.shirt;
      // Upper sleeve + forearm
      g.roundRect(-1.7, 0, 3.4, 13.0, 1.4);
      g.fill(sleeveCol);
      g.stroke({ color: INK, width: 0.9 });
      // Hand
      g.circle(0, 14.2, 1.75);
      g.fill(shaded ? p.skinShade : p.skin);
      g.stroke({ color: INK, width: 0.8 });

      if (withTool && p.hasTool && p.hasTool !== "none") {
        if (p.hasTool === "hammer") {
          g.rect(-0.7, 13.5, 1.4, 7.5);
          g.fill(0x5c3e28);
          g.rect(-2.8, 19.5, 5.6, 2.8);
          g.fill(0x4b525a);
          g.stroke({ color: INK, width: 0.8 });
        } else if (p.hasTool === "bread") {
          g.ellipse(1.2, 15.0, 4.0, 2.2);
          g.fill(0xc48b48);
          g.stroke({ color: INK, width: 0.8 });
        } else if (p.hasTool === "scroll") {
          g.roundRect(-1.5, 13.2, 3.4, 5.5, 0.8);
          g.fill(0xeae0c8);
          g.stroke({ color: INK, width: 0.8 });
        } else if (p.hasTool === "lantern") {
          g.rect(-1.7, 15.0, 3.4, 4.8);
          g.fill(0xe4b55c);
          g.stroke({ color: INK, width: 0.85 });
        }
      }
    };
    drawArm(this.leftArm, false, false);
    drawArm(this.rightArm, true, true);

    // 6. Head & Hair (realistic Attack on Titan oval/angular anime head)
    this.redrawFace();
    this.redrawHairFront();
    this.redrawEmote();
  }

  private redrawFace(): void {
    const g = this.faceG;
    const p = this.profile;
    g.clear();

    // Realistic tapered anime head silhouette (rx=4.5, ry=5.3 with subtle chin point)
    g.poly([
      -4.3, -2.5,
      -4.5, 1.2,
      -3.2, 4.0,
      0, 5.4,
      3.2, 4.0,
      4.5, 1.2,
      4.3, -2.5,
      2.6, -5.0,
      -2.6, -5.0,
    ]);
    g.fill(p.skin);

    // Subtle right-side cheek/jaw shading
    g.poly([
      1.6, -4.6,
      4.3, -2.5,
      4.5, 1.2,
      3.2, 4.0,
      0, 5.4,
      1.4, 2.8,
    ]);
    g.fill({ color: p.skinShade, alpha: 0.55 });

    // Crisp head outline
    g.poly([
      -4.3, -2.5,
      -4.5, 1.2,
      -3.2, 4.0,
      0, 5.4,
      3.2, 4.0,
      4.5, 1.2,
      4.3, -2.5,
      2.6, -5.0,
      -2.6, -5.0,
    ]);
    g.stroke({ color: INK, width: 0.95 });

    if (this.facing === "N") return;

    const sideOffset = this.facing === "E" || this.facing === "W" ? 1.5 : 0;
    const leftEyeX = -1.7 + sideOffset * 0.7;
    const rightEyeX = 1.7 + sideOffset * 0.6;
    const eyeY = 0.6;

    // Sharp realistic Attack on Titan anime eyes (narrower, focused, NOT big chibi circles)
    if (this.isBlinking || this.mode === "rest") {
      g.moveTo(leftEyeX - 1.1, eyeY);
      g.lineTo(leftEyeX + 1.0, eyeY);
      if (this.facing === "S") {
        g.moveTo(rightEyeX - 1.0, eyeY);
        g.lineTo(rightEyeX + 1.1, eyeY);
      }
      g.stroke({ color: INK, width: 1.0 });
    } else {
      const drawEye = (ex: number) => {
        // Sclera
        g.rect(ex - 1.0, eyeY - 0.75, 2.0, 1.5);
        g.fill(0xf7f4ee);
        // Iris + pupil + crisp anime catchlight
        g.circle(ex, eyeY + 0.05, 0.82);
        g.fill(p.eyeColor);
        g.circle(ex, eyeY + 0.1, 0.36);
        g.fill(0x161210);
        g.circle(ex - 0.35, eyeY - 0.25, 0.28);
        g.fill(0xffffff);
        // Upper dark lash line (Wit Studio signature)
        g.moveTo(ex - 1.25, eyeY - 0.85);
        g.lineTo(ex + 1.25, eyeY - 0.75);
        g.stroke({ color: INK, width: 1.2 });
        // Eyebrow
        g.moveTo(ex - 1.1, eyeY - 1.9);
        g.lineTo(ex + 1.0, eyeY - 1.7);
        g.stroke({ color: p.hairShade, width: 0.75 });
      };
      drawEye(leftEyeX);
      if (this.facing === "S") {
        drawEye(rightEyeX);
      }
    }

    // Subtle nose & mouth line
    g.moveTo(sideOffset * 0.5, 2.1);
    g.lineTo(sideOffset * 0.5 + 0.4, 2.5);
    g.stroke({ color: p.skinShade, width: 0.7 });

    g.moveTo(-0.9 + sideOffset * 0.4, 3.5);
    g.lineTo(0.9 + sideOffset * 0.4, 3.5);
    g.stroke({ color: 0x8f5d4b, width: 0.75 });
  }

  private redrawHairFront(): void {
    const g = this.hairFrontG;
    const p = this.profile;
    g.clear();

    if (this.facing === "N") {
      // Back of head covered in shaded hair
      g.ellipse(0, -0.4, 4.9, 5.5);
      g.fill(p.hair);
      g.ellipse(1.5, 0, 3.0, 4.8);
      g.fill({ color: p.hairShade, alpha: 0.65 });
      g.ellipse(0, -0.4, 4.9, 5.5);
      g.stroke({ color: INK, width: 0.95 });

      if (p.hairStyle === "bun") {
        g.circle(0, -3.5, 2.6);
        g.fill(p.hairShade);
        g.stroke({ color: INK, width: 0.9 });
      }
      return;
    }

    // Upper hair crown
    g.poly([
      -4.8, -0.4,
      -4.8, -3.6,
      -2.4, -5.8,
      2.4, -5.8,
      4.8, -3.6,
      4.8, -0.4,
      3.5, -2.1,
      0.8, -1.3,
      -1.8, -2.0,
      -3.8, -1.0,
    ]);
    g.fill(p.hair);
    g.stroke({ color: INK, width: 0.95 });

    // Subtle matte highlight streak
    g.moveTo(-2.8, -4.0);
    g.lineTo(1.8, -4.0);
    g.stroke({ color: p.hairHighlight, width: 1.0, alpha: 0.55 });

    if (p.hairStyle === "spiky") {
      g.poly([-3.8, -4.5, -1.8, -6.8, -0.4, -4.6, 1.4, -6.6, 3.0, -4.4]);
      g.fill(p.hair);
      g.stroke({ color: INK, width: 0.85 });
    } else if (p.hairStyle === "bob" || p.hairStyle === "wavy") {
      g.roundRect(-5.0, -2.5, 1.7, 7.2, 0.8);
      g.roundRect(3.3, -2.5, 1.7, 7.2, 0.8);
      g.fill(p.hairShade);
      g.stroke({ color: INK, width: 0.8 });
    } else if (p.hairStyle === "bun") {
      g.circle(0, -6.6, 2.3);
      g.fill(p.hair);
      g.stroke({ color: INK, width: 0.9 });
    } else if (p.hairStyle === "cap") {
      // 19th-century European newsboy / baker flat cap
      g.ellipse(0, -4.8, 5.4, 2.2);
      g.fill(0x5e5347);
      g.stroke({ color: INK, width: 0.95 });
      g.rect(-4.6, -3.9, 9.2, 1.3);
      g.fill(0x3f362d);
    }
  }

  private redrawEmote(): void {
    const g = this.emoteG;
    g.clear();
    if (this.mode === "talk") {
      g.visible = true;
      g.roundRect(-6.5, -5, 13, 8.5, 3);
      g.fill({ color: 0xf4ecdc, alpha: 0.92 });
      g.stroke({ color: INK, width: 0.9 });
      g.circle(-2.8, -0.8, 0.9);
      g.circle(0, -0.8, 0.9);
      g.circle(2.8, -0.8, 0.9);
      g.fill(INK_SOFT);
    } else if (this.mode === "work") {
      g.visible = true;
      g.circle(0, -1, 4.5);
      g.fill({ color: 0x3b3128, alpha: 0.86 });
      g.stroke({ color: 0xc9a363, width: 0.9 });
      g.rect(-1.8, -1.6, 3.6, 1.3);
      g.fill(0xf4ecdc);
    } else {
      g.visible = false;
    }
  }
}
