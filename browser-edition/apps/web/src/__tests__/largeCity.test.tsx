import { describe,expect,it,vi } from "vitest";
import { act,fireEvent,render,screen } from "@testing-library/react";
import { Container } from "pixi.js";
import type { MapObject,WorldMap } from "@living-world/shared-types";
import { IsometricGrid } from "../engine/IsometricGrid";
import { PaintedTerrain } from "../engine/PaintedTerrain";
import { Renderer } from "../engine/Renderer";
import { CityOverview,paintOverview } from "../features/map/CityOverview";
import { GameHUD } from "../components/GameHUD/GameHUD";
import { useWorldStore } from "../stores/worldStore";
import { usePlayerStore } from "../stores/playerStore";

const near:MapObject={id:"near",kind:"house",name:"Дом",x:4,y:4,width:3,height:2,blocksMovement:true,variant:1};
const far:MapObject={id:"far",kind:"wall_tower",name:"Башня",x:145,y:145,width:3,height:3,blocksMovement:true,variant:0};
const gate:MapObject={id:"gate",kind:"outer_gate",name:"Ворота",x:79,y:150,width:3,height:1,blocksMovement:false,variant:0};
const wall:MapObject={id:"wall",kind:"wall_maria",name:"Стена",x:70,y:150,width:9,height:1,blocksMovement:true,variant:0};
const largeMap:WorldMap={worldId:"00000000-0000-0000-0000-000000000010",location:"Шиганшина",width:160,height:160,tileWidth:64,tileHeight:32,objects:[near,far,gate,wall],
  tiles:[{x:80,y:105,surface:"water",walkable:false,elevation:0},{x:80,y:80,surface:"plaza",walkable:true,elevation:0}]};
function canvasMock(){
 const fillRect=vi.fn(),strokeRect=vi.fn(),ctx=new Proxy<Record<string,unknown>>({fillRect,strokeRect},{
   get(target,key){if(typeof key!=="string")return undefined;if(!(key in target))target[key]=vi.fn();return target[key]},
   set(target,key,value){if(typeof key==="string"){target[key]=value;}return true;}
 }) as unknown as CanvasRenderingContext2D;
 const spy=vi.spyOn(HTMLCanvasElement.prototype,"getContext").mockReturnValue(ctx as unknown as ReturnType<HTMLCanvasElement["getContext"]>);
 return {ctx,fillRect,strokeRect,spy};
}

describe("large authoritative city navigation and bounded art allocation",()=>{
 it("plans the 160×160 terrain without creating all textures and lazily restores local chunks",()=>{
   const {spy}=canvasMock();const terrain=new PaintedTerrain(new IsometricGrid(64,32)),ground=new Container();
   terrain.build(largeMap,ground);
   expect(ground.children).toHaveLength(0);
   terrain.cullViewport({left:-220,right:220,top:60,bottom:500});
   expect(ground.children.length).toBeGreaterThan(0);
   expect(ground.children.length).toBeLessThan(12);
   const first=ground.children.slice();
   terrain.cullViewport({left:-220,right:220,top:4550,bottom:5100});
   expect(first.every(c=>!c.visible)).toBe(true);
   expect(ground.children.some(c=>c.visible)).toBe(true);
   terrain.cullViewport({left:-220,right:220,top:60,bottom:500});
   expect(first.some(c=>c.visible)).toBe(true);
   expect(ground.children.length).toBeLessThanOrEqual(30);
   terrain.destroy();spy.mockRestore();
 });
 it("builds only nearby static objects, then restores a different district without changing the authoritative map",()=>{
   const spy=vi.spyOn(HTMLCanvasElement.prototype,"getContext").mockReturnValue(null);
   const renderer=new Renderer();renderer.loadMap(largeMap);
   const layer=renderer.worldContainer.children[2] as Container;
   expect(layer.children).toHaveLength(0);
   renderer.cullViewport({left:-220,right:220,top:60,bottom:500});
   expect(layer.children).toHaveLength(1);
   const first=layer.children[0];expect(first.visible).toBe(true);
   const farPt=new IsometricGrid().tileToScreen(145,145);
   renderer.cullViewport({left:farPt.x-220,right:farPt.x+220,top:farPt.y-200,bottom:farPt.y+200});
   expect(first.visible).toBe(false);
   expect(layer.children.some(c=>c!==first&&c.visible)).toBe(true);
   expect(renderer.getMap()?.objects).toEqual(largeMap.objects);
   renderer.destroy();spy.mockRestore();
 });
 it("draws actual walls, gates, water and roof footprints in the overview; leaves map unchanged",()=>{
   const {ctx,fillRect,spy}=canvasMock(),before=JSON.stringify(largeMap);
   paintOverview(ctx,largeMap,960,960);
   expect(fillRect).toHaveBeenCalledWith(80,105,1.015,1.015);
   expect(fillRect).toHaveBeenCalledWith(wall.x,wall.y,wall.width,wall.height);
   expect(fillRect).toHaveBeenCalledWith(gate.x,gate.y,gate.width,gate.height);
   expect(JSON.stringify(largeMap)).toBe(before);spy.mockRestore();
 });
 it("overview click focuses the chosen tile and does not change player coordinates",()=>{
   const {spy}=canvasMock();useWorldStore.getState().setMap(largeMap);
   const player={id:"00000000-0000-0000-0000-000000000011",worldId:largeMap.worldId,name:"Странник",position:{x:80,y:83},direction:0,movementState:"idle" as const};
   usePlayerStore.getState().setPlayer(player);
   const focus=vi.fn(),close=vi.fn();const view=render(<CityOverview onFocus={focus} onClose={close}/>);
   expect(screen.getByText(/160 × 160 клеток/)).toBeVisible();
   const mapButton=screen.getByRole("button",{name:"Выбрать район на карте"});
   vi.spyOn(mapButton,"getBoundingClientRect").mockReturnValue({left:10,top:20,width:320,height:320,right:330,bottom:340,x:10,y:20,toJSON:()=>({})});
   fireEvent.click(mapButton,{clientX:170,clientY:180,detail:1});
   expect(focus).toHaveBeenCalledWith(80,80);
   expect(usePlayerStore.getState().player?.position).toEqual(player.position);
   fireEvent.click(screen.getByRole("button",{name:"К моему персонажу"}));
   expect(focus).toHaveBeenLastCalledWith(80,83);
   view.unmount();spy.mockRestore();act(()=>{useWorldStore.getState().reset();usePlayerStore.getState().reset()});
 });
 it("the preserved HUD opens the real overview action when provided",()=>{
   const open=vi.fn();render(<GameHUD onSelectSpeed={vi.fn()} onCenterPlayer={vi.fn()} onSaveNow={vi.fn()} onOpenOverview={open}/>);
   fireEvent.click(screen.getByRole("button",{name:"Обзор города"}));expect(open).toHaveBeenCalledOnce();
 });
});
