import { Assets,Texture,Sprite } from "pixi.js";
import { describe,it,expect,vi } from "vitest";
import type { MapObject } from "@living-world/shared-types";
import { ANIME_ART } from "../engine/AnimeAssets";
import { AnimeArchitecture,animePlacement } from "../engine/AnimeArchitecture";
import { IsometricGrid } from "../engine/IsometricGrid";
import { CharacterRig } from "../engine/CharacterRig";
const base:MapObject={id:"a",kind:"house",name:"House",x:4,y:5,width:3,height:3,variant:0,blocksMovement:true};
describe("original anime raster assets",()=>{
 it("contains actual distinct architecture, props, fortification and resident art with explicit ground anchors",()=>{
   expect(ANIME_ART).toHaveLength(20);
   expect(new Set(ANIME_ART.map(x=>x.file)).size).toBe(20);
   expect(ANIME_ART.filter(x=>x.kinds.includes("house"))).toHaveLength(4);
   expect(ANIME_ART.filter(x=>x.kinds.includes("wall_maria"))).toHaveLength(2);
   expect(ANIME_ART.filter(x=>x.kinds.length===0)).toHaveLength(4);
   for(const a of ANIME_ART){expect(a.groundWidth).toBeGreaterThan(0);expect(a.footY).toBeGreaterThan(0);expect(a.footX).toBeGreaterThan(0);}
 });
 it("anchors isolated art to exact authoritative map geometry and retains collision metadata",()=>{
   const grid=new IsometricGrid(),spec=ANIME_ART[0],before=JSON.stringify(base);
   const place=animePlacement(grid,base,spec);
   expect(place.center).toEqual(grid.tileToScreen(5,6));
   expect(place.y).toBe(48);expect(place.x).toBe(0);
   expect(place.scale).toBeGreaterThan(0);
   expect(JSON.stringify(base)).toBe(before);
 });
 it("builds real loaded sprites, respects wall orientations and closed gate fallback, and retains resident selection/movement",async()=>{
   const load=vi.spyOn(Assets,"load").mockResolvedValue(Texture.WHITE as unknown as Record<string, unknown>);
   const art=new AnimeArchitecture(new IsometricGrid());await art.preload(ANIME_ART);
   const h=art.build(base);
   expect(h?.container.label).toMatch(/^anime:/);
   expect(h?.container.children.some(x=>x instanceof Sprite)).toBe(true);
   expect(art.build({...base,kind:"wall_maria",width:7,height:2})?.container.label).toBe("anime:wall-dr");
   expect(art.build({...base,kind:"wall_maria",width:2,height:7})?.container.label).toBe("anime:wall-dl");
   expect(art.build({...base,kind:"outer_gate",blocksMovement:true})).toBeNull();
   expect(art.build({...base,kind:"outer_gate",blocksMovement:false})?.container.label).toBe("anime:gate");
   const rig=new CharacterRig("Игрок","player",true,art.resident("Игрок","player",true));
   const sprite=rig.container.children.find(x=>x.label==="anime-resident") as Sprite;
   expect(sprite).toBeDefined();rig.setState("W","walk");rig.update(.2);expect(sprite.scale.x).toBeLessThan(0);expect(sprite.y).toBeLessThan(0);
   load.mockRestore();
 });
 it("keeps procedural fallback possible when all source assets fail",async()=>{
   const load=vi.spyOn(Assets,"load").mockRejectedValue(new Error("offline"));
   const art=new AnimeArchitecture(new IsometricGrid());await art.preload(ANIME_ART);
   expect(art.build(base)).toBeNull();expect(art.resident("Игрок","player",true)).toBeUndefined();load.mockRestore();
 });
});
