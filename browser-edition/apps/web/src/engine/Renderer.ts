import { Container, Graphics } from "pixi.js";
import type {
  GridCoord,
  NpcState,
  PlayerState,
  WorldClock,
  WorldMap,
} from "@living-world/shared-types";
import { AtmosphereLayer } from "./AtmosphereLayer";
import { AnimeArchitecture } from "./AnimeArchitecture";
import { ANIME_ART } from "./AnimeAssets";
import { PaintedArchitecture } from "./PaintedArchitecture";
import type { BuiltObjectResult } from "./BuildingBuilder";
import { CharacterRig } from "./CharacterRig";
import { CityDecorBuilder } from "./CityDecorBuilder";
import { IsometricGrid } from "./IsometricGrid";
import { PaintedTerrain, intersectsView, type ViewBounds } from "./PaintedTerrain";

interface CharacterVisual {
  rig: CharacterRig;
  targetX: number;
  targetY: number;
  currentX: number;
  currentY: number;
  activity: string;
}

interface SwayTreeRecord {
  node: Container;
  phase: number;
}
interface StaticVisual {
  id:string;
  bounds:ViewBounds;
  create:()=>BuiltObjectResult;
  result:BuiltObjectResult|null;
  used:number;
}

/**
 * Storybook medieval art direction on the existing authoritative isometric map.
 * Deterministic painterly tile atlases, varied timber/stone architecture, articulated
 * characters and real day/night effects; no change to map or simulation semantics.
 */
export class Renderer {
  public readonly worldContainer = new Container();
  private readonly groundLayer = new Container();
  private readonly pathGraphics = new Graphics();
  private readonly objectLayer = new Container();
  private readonly atmosphereOverlay = new Graphics();

  private readonly grid = new IsometricGrid(64, 32);
  private readonly terrainLayer = new PaintedTerrain(this.grid);
  private readonly animeArchitecture = new AnimeArchitecture(this.grid);
  private readonly buildingBuilder = new PaintedArchitecture(this.grid);
  private readonly decorBuilder = new CityDecorBuilder(this.grid);
  private readonly atmosphere = new AtmosphereLayer();

  private map: WorldMap | null = null;
  private npcVisuals = new Map<string, CharacterVisual>();
  private playerVisual: CharacterVisual | null = null;
  private nightGlowLayers: Graphics[] = [];
  private lampHaloLayers: Graphics[] = [];
  private swayTrees: SwayTreeRecord[] = [];
  private fountainWaterGfx: Graphics | null = null;
  private staticVisuals:StaticVisual[]=[];
  private lazyStatics=false;
  private cullTick=0;
  private lastCullKey="";
  private lastEffectsKey="";

  private elapsedTime = 0;
  private lastAtmoTintKey = "";
  private lastNightFactor = -1;

  constructor() {
    this.objectLayer.sortableChildren = true;
    this.worldContainer.addChild(
      this.groundLayer,
      this.pathGraphics,
      this.objectLayer,
      this.atmosphere.worldParticlesContainer
    );
    this.atmosphereOverlay.eventMode = "none";
    // Lighting is drawn in the screen-space overlay, not an expensive
    // full-world filter: this preserves saturated hand-painted materials.
  }

  async preloadAnimeArt():Promise<void>{
    await Promise.all([this.animeArchitecture.preload(ANIME_ART),this.terrainLayer.preloadAnimeTextures()]);
  }

  getAtmosphereOverlay(): Graphics {
    return this.atmosphereOverlay;
  }

  getGrid(): IsometricGrid {
    return this.grid;
  }

  loadMap(map: WorldMap): void {
    this.map = map;
    this.groundLayer.removeChildren().forEach((c) => c.destroy({ children: true }));
    this.objectLayer.removeChildren().forEach((c) => c.destroy({ children: true }));
    this.npcVisuals.clear();
    this.playerVisual = null;
    this.nightGlowLayers = [];
    this.lampHaloLayers = [];
    this.swayTrees = [];
    this.fountainWaterGfx = null;
    this.staticVisuals = [];
    this.atmosphere.resetEmitters();

    // New deterministic painterly atlas: every actual tile remains in
    // world coordinates, with brushwork rather than pixelwise noise.
    this.terrainLayer.build(map, this.groundLayer);

    // The authoritative map includes every structure even when its visual
    // is not yet allocated. Large cities only construct local scenery.
    this.lazyStatics=map.width>64||map.height>64;
    this.cullTick=0;this.lastCullKey="";this.lastEffectsKey="";
    for(const obj of map.objects){
      const corners=[
        this.grid.tileToScreen(obj.x-.5,obj.y-.5),
        this.grid.tileToScreen(obj.x+obj.width-.5,obj.y-.5),
        this.grid.tileToScreen(obj.x+obj.width-.5,obj.y+obj.height-.5),
        this.grid.tileToScreen(obj.x-.5,obj.y+obj.height-.5),
      ];
      const descriptor:StaticVisual={
        id:"object:"+obj.id,result:null,used:0,
        bounds:{left:Math.min(...corners.map(p=>p.x))-105,
          top:Math.min(...corners.map(p=>p.y))-410,
          right:Math.max(...corners.map(p=>p.x))+105,
          bottom:Math.max(...corners.map(p=>p.y))+85},
        create:()=>{
          const built=this.animeArchitecture.build(obj)??this.buildingBuilder.build(obj);
          built.container.zIndex=this.grid.depthKey(obj.x+obj.width-1,obj.y+obj.height-1,obj.kind==="bridge"?-40:20);
          return built;
        },
      };
      this.staticVisuals.push(descriptor);
      if(!this.lazyStatics)this.materializeStatic(descriptor);
    }
    for(const [i,plan] of this.decorBuilder.plan(map).entries()){
      const p=this.grid.tileToScreen(plan.x,plan.y);
      const descriptor:StaticVisual={
        id:"decor:"+i,result:null,used:0,
        bounds:{left:p.x-45,right:p.x+45,top:p.y-55,bottom:p.y+35},
        create:()=>({container:this.decorBuilder.build(plan)}),
      };
      this.staticVisuals.push(descriptor);
      if(!this.lazyStatics)this.materializeStatic(descriptor);
    }
    if(!this.lazyStatics)this.refreshStaticEffects(this.staticVisuals);
  }

  private materializeStatic(visual:StaticVisual):BuiltObjectResult {
    if(!visual.result){visual.result=visual.create();this.objectLayer.addChild(visual.result.container);}
    return visual.result;
  }

  private refreshStaticEffects(visuals:StaticVisual[]):void {
    this.nightGlowLayers=[];this.lampHaloLayers=[];this.swayTrees=[];this.fountainWaterGfx=null;
    this.atmosphere.resetEmitters();
    const night=Math.max(0,this.lastNightFactor);
    for(const visual of visuals){
      const built=visual.result;if(!built)continue;
      if(built.nightGlow){built.nightGlow.alpha=night;this.nightGlowLayers.push(built.nightGlow);}
      if(built.lampHalo){built.lampHalo.alpha=.2+night*.8;this.lampHaloLayers.push(built.lampHalo);}
      if(built.swayNode)this.swayTrees.push({node:built.swayNode,phase:built.swayPhase??0});
      if(built.smokeAnchor)this.atmosphere.addSmokeEmitter(built.smokeAnchor);
      if(built.forgeAnchor)this.atmosphere.addForgeEmitter(built.forgeAnchor);
      if(built.fountainCenter)this.atmosphere.setFountainCenter(built.fountainCenter);
      if(built.fountainWater)this.fountainWaterGfx=built.fountainWater;
    }
  }

  /** Projection-space draw culling with a conservative padding and bounded
   * local static cache. Neither culling nor visual eviction mutates the map. */
  cullViewport(view:ViewBounds):void {
    if(![view.left,view.top,view.right,view.bottom].every(Number.isFinite))return;
    const key=[view.left,view.top,view.right,view.bottom].map(x=>Math.floor(x/24)).join(":");
    if(key===this.lastCullKey)return;this.lastCullKey=key;this.cullTick++;
    // Quantization is always smaller than the extra overdraw margin.
    const padded={left:view.left-120,top:view.top-120,right:view.right+120,bottom:view.bottom+120};
    this.terrainLayer.cullViewport(padded);
    const visible:StaticVisual[]=[];
    for(const visual of this.staticVisuals){
      const show=intersectsView(visual.bounds,padded);
      if(show){
        const result=this.materializeStatic(visual);result.container.visible=true;visual.used=this.cullTick;visible.push(visual);
      }else if(visual.result)visual.result.container.visible=false;
    }
    if(this.lazyStatics){
      const effectsKey=visible.map(v=>v.id).join("|");
      if(effectsKey!==this.lastEffectsKey){this.lastEffectsKey=effectsKey;this.refreshStaticEffects(visible);}
      let count=this.staticVisuals.filter(v=>v.result).length;
      if(count>180){
        const evict=this.staticVisuals.filter(v=>v.result&&!v.result.container.visible).sort((a,b)=>a.used-b.used);
        for(const visual of evict){
          if(count<=180)break;
          if(visual.result){this.objectLayer.removeChild(visual.result.container);visual.result.container.destroy({children:true});visual.result=null;count--;}
        }
      }
    }
  }

  syncPlayer(player: PlayerState | null, activePath: GridCoord[]): void {
    // Draw glowing golden A* movement path breadcrumbs
    this.pathGraphics.clear();
    if (player && activePath.length > 0) {
      const start = this.grid.tileToScreen(player.position.x, player.position.y);
      this.pathGraphics.moveTo(start.x, start.y);
      for (const step of activePath) {
        const pt = this.grid.tileToScreen(step.x, step.y);
        this.pathGraphics.lineTo(pt.x, pt.y);
      }
      this.pathGraphics.stroke({ color: 0xf2c572, width: 2.8, alpha: 0.78 });

      const last = activePath[activePath.length - 1];
      const dest = this.grid.tileToScreen(last.x, last.y);
      this.pathGraphics.ellipse(dest.x, dest.y, 12, 6);
      this.pathGraphics.stroke({ color: 0xf2c572, width: 2.2, alpha: 0.92 });
      this.pathGraphics.ellipse(dest.x, dest.y, 5, 2.5);
      this.pathGraphics.fill({ color: 0xf2c572, alpha: 0.7 });
    }

    if (!player) return;

    if (!this.playerVisual) {
      const rig = new CharacterRig("Игрок", "player", true,this.animeArchitecture.resident("Игрок","player",true));
      const pt = this.grid.tileToScreen(player.position.x, player.position.y);
      rig.container.position.set(pt.x, pt.y);
      rig.container.zIndex = this.grid.depthKey(player.position.x, player.position.y, 45);
      this.objectLayer.addChild(rig.container);
      this.playerVisual = {
        rig,
        currentX: player.position.x,
        currentY: player.position.y,
        targetX: player.position.x,
        targetY: player.position.y,
        activity: "Idle",
      };
    } else {
      this.playerVisual.targetX = player.position.x;
      this.playerVisual.targetY = player.position.y;
    }
  }

  syncNpcs(npcs: NpcState[]): void {
    const activeIds = new Set<string>();

    for (const npc of npcs) {
      activeIds.add(npc.id);
      const existing = this.npcVisuals.get(npc.id);
      if (!existing) {
        const rig = new CharacterRig(npc.name, npc.role ?? "Citizen", false,this.animeArchitecture.resident(npc.name,npc.role??"Citizen",false));
        const pt = this.grid.tileToScreen(npc.positionX, npc.positionY);
        rig.container.position.set(pt.x, pt.y);
        rig.container.zIndex = this.grid.depthKey(npc.positionX, npc.positionY, 35);
        this.objectLayer.addChild(rig.container);
        this.npcVisuals.set(npc.id, {
          rig,
          currentX: npc.positionX,
          currentY: npc.positionY,
          targetX: npc.positionX,
          targetY: npc.positionY,
          activity: npc.currentActivity ?? "Idle",
        });
      } else {
        existing.targetX = npc.positionX;
        existing.targetY = npc.positionY;
        existing.activity = npc.currentActivity ?? "Idle";
      }
    }

    for (const [id, vis] of this.npcVisuals.entries()) {
      if (!activeIds.has(id)) {
        this.objectLayer.removeChild(vis.rig.container);
        vis.rig.container.destroy({ children: true });
        this.npcVisuals.delete(id);
      }
    }
  }

  tickFrame(deltaSeconds: number): void {
    this.elapsedTime += deltaSeconds;
    const lerpFactor = Math.min(1, deltaSeconds * 11);

    if (this.playerVisual) {
      this.stepVisual(this.playerVisual, lerpFactor, deltaSeconds, 45);
    }
    for (const vis of this.npcVisuals.values()) {
      this.stepVisual(vis, lerpFactor, deltaSeconds, 35);
    }

    // Gentle wind sway on anime tree canopies
    for (const tree of this.swayTrees) {
      tree.node.rotation = Math.sin(this.elapsedTime * 1.35 + tree.phase) * 0.032;
    }

    // Step live WebGL particles (chimney smoke, blacksmith embers, fountain water)
    this.atmosphere.tick(deltaSeconds, this.fountainWaterGfx);
  }

  private stepVisual(
    vis: CharacterVisual,
    lerpFactor: number,
    dt: number,
    bias: number
  ): void {
    const prevScreen = this.grid.tileToScreen(vis.currentX, vis.currentY);
    const dxTile = vis.targetX - vis.currentX;
    const dyTile = vis.targetY - vis.currentY;
    const dist = Math.hypot(dxTile, dyTile);

    if (dist > 0.004) {
      vis.currentX += dxTile * lerpFactor;
      vis.currentY += dyTile * lerpFactor;
    } else {
      vis.currentX = vis.targetX;
      vis.currentY = vis.targetY;
    }

    const nextScreen = this.grid.tileToScreen(vis.currentX, vis.currentY);
    const vx = nextScreen.x - prevScreen.x;
    const vy = nextScreen.y - prevScreen.y;
    const isMoving = dist > 0.02;

    vis.rig.container.position.set(nextScreen.x, nextScreen.y);
    vis.rig.container.zIndex = this.grid.depthKey(vis.currentX, vis.currentY, bias);
    vis.rig.setActivityState(vis.activity, isMoving, vx, vy);
    vis.rig.update(dt);
  }

  /** Shows/hides NPC floating name labels based on camera zoom so screen stays clean. */
  setShowNpcLabels(show: boolean): void {
    for (const vis of this.npcVisuals.values()) {
      const close = this.playerVisual &&
        Math.hypot(vis.currentX - this.playerVisual.currentX, vis.currentY - this.playerVisual.currentY) <= 1.65;
      vis.rig.setLabelVisible(show || Boolean(close));
    }
  }

  invalidateCachedOverlays(): void {
    this.lastAtmoTintKey = "";
    this.lastNightFactor = -1;
  }

  updateAtmosphere(clock: WorldClock | null, width: number, height: number): void {
    // 1. Update warm night windows & streetlamp halos
    const nightFactor = this.atmosphere.computeNightFactor(clock);
    if (Math.abs(nightFactor - this.lastNightFactor) > 0.015) {
      this.lastNightFactor = nightFactor;
      for (const glow of this.nightGlowLayers) {
        glow.alpha = nightFactor;
      }
      for (const halo of this.lampHaloLayers) {
        halo.alpha = 0.2 + nightFactor * 0.8;
      }
    }

    // 2. Update screen-space dawn / day / sunset / night color tint & diagonal sunbeams
    const tint = this.atmosphere.computeLightingTint(clock);
    const key = `${tint.color}:${tint.alpha.toFixed(2)}:${tint.sunbeamAlpha.toFixed(2)}:${width}x${height}`;
    if (key === this.lastAtmoTintKey) return;
    this.lastAtmoTintKey = key;

    this.atmosphere.drawAtmosphereOverlay(this.atmosphereOverlay, clock, width, height);
  }

  getMap(): WorldMap | null {
    return this.map;
  }

  destroy(): void {
    this.terrainLayer.destroy();
    this.worldContainer.destroy({ children: true });
    this.atmosphereOverlay.destroy();
  }
}
