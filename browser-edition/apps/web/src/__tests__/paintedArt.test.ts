import { describe, expect, it, vi } from "vitest";
import { Container } from "pixi.js";
import type { MapObject, MapObjectKind, SurfaceType, WorldMap } from "@living-world/shared-types";
import { IsometricGrid } from "../engine/IsometricGrid";
import { PaintedTerrain, intersectsView } from "../engine/PaintedTerrain";
import { PaintedArchitecture } from "../engine/PaintedArchitecture";
import { buildCharacterProfile } from "../engine/CharacterRig";
import { AtmosphereLayer } from "../engine/AtmosphereLayer";
import { Renderer } from "../engine/Renderer";

describe("painted city art keeps simulation geometry authoritative",()=>{
  const grid=new IsometricGrid(64,32);
  it("draws every architectural kind, anchors it to the real footprint, and preserves special effects",()=>{
    const builder=new PaintedArchitecture(grid);
    const kinds:MapObjectKind[]=["house","shop","civic","wall_maria","wall_tower","outer_gate","inner_gate","market_stall","fountain","tree","lamp","bridge","crate"];
    for(const [i,kind] of kinds.entries()){
      const point=kind==="tree"||kind==="lamp";
      const obj:MapObject={id:`art-${i}`,kind,name:kind,x:4,y:7,width:point?1:2,height:point?1:3,blocksMovement:kind!=="fountain",variant:i%4};
      const copy=JSON.stringify(obj),art=builder.build(obj);
      const expected=grid.tileToScreen(obj.x+(obj.width-1)/2,obj.y+(obj.height-1)/2);
      expect(art.container.x).toBeCloseTo(expected.x);
      expect(art.container.y).toBeCloseTo(expected.y);
      expect(art.container.children.length).toBeGreaterThan(0);
      expect(JSON.stringify(obj)).toBe(copy);
      if(kind==="fountain"){expect(art.fountainWater).toBeDefined();expect(art.fountainCenter).toBeDefined();}
      if(kind==="tree")expect(art.swayNode).toBeDefined();
      if(kind==="lamp")expect(art.lampHalo).toBeDefined();
      if(kind==="house"||kind==="shop"||kind==="civic")expect(art.nightGlow).toBeDefined();
      art.container.destroy({children:true});
    }
  });

  it("renders deterministic atlas brush operations for all surface kinds without mutating world cells",()=>{
    const calls:string[]=[];
    const context=new Proxy<Record<string,unknown>>({},{
      get(target,key){
        if(typeof key!=="string")return undefined;
        if(!(key in target))target[key]=(...args:unknown[])=>{calls.push(key+":"+args.join(","))};
        return target[key];
      },
      set(target,key,value){if(typeof key==="string"){target[key]=value;calls.push(key+":"+String(value));}return true;}
    }) as unknown as CanvasRenderingContext2D;
    const spy=vi.spyOn(HTMLCanvasElement.prototype,"getContext").mockReturnValue(context as unknown as ReturnType<HTMLCanvasElement["getContext"]>);
    const surfaces:SurfaceType[]=["grass","dirt","cobblestone","plaza","water","wall_base","gate_floor","building_floor"];
    const map:WorldMap={worldId:"00000000-0000-0000-0000-000000000010",location:"Шиганшина",width:4,height:2,tileWidth:64,tileHeight:32,objects:[],
      tiles:surfaces.map((surface,i)=>({x:i%4,y:Math.floor(i/4),surface,walkable:surface!=="water",elevation:0}))};
    const before=JSON.stringify(map),terrain=new PaintedTerrain(grid),firstGround=new Container();
    terrain.build(map,firstGround);
    expect(firstGround.children.length).toBeGreaterThan(0);
    expect(JSON.stringify(map)).toBe(before);
    const first=calls.join("\n");calls.length=0;
    const secondGround=new Container();
    terrain.build(map,secondGround);
    expect(secondGround.children.length).toBe(firstGround.children.length);
    expect(calls.join("\n")).toBe(first);
    // Offscreen chunks lose only draw visibility, not data; pan back restores them.
    terrain.cullViewport({left:50000,top:50000,right:50100,bottom:50100});
    expect(secondGround.children.every(child=>!child.visible)).toBe(true);
    terrain.cullViewport({left:-10000,top:-10000,right:10000,bottom:10000});
    expect(secondGround.children.every(child=>child.visible)).toBe(true);
    terrain.destroy();spy.mockRestore();
  });

  it("retains edge-touching and partially visible art when panning or zooming",()=>{
    const art={left:-100,top:-150,right:100,bottom:50};
    expect(intersectsView(art,{left:100,top:-20,right:400,bottom:200})).toBe(true);
    expect(intersectsView(art,{left:101,top:-20,right:400,bottom:200})).toBe(false);
    expect(intersectsView(art,{left:-400,top:-300,right:400,bottom:300})).toBe(true);
    expect(intersectsView(art,{left:0,top:0,right:50,bottom:20})).toBe(true);
  });

  it("panning culls distant static art, restores visible objects and retains the authoritative map",()=>{
    const renderer=new Renderer();
    const near:MapObject={id:"near",kind:"house",name:"Дом",x:3,y:3,width:2,height:2,blocksMovement:true,variant:0};
    const far:MapObject={id:"far",kind:"wall_tower",name:"Башня",x:59,y:59,width:3,height:3,blocksMovement:true,variant:0};
    const map:WorldMap={worldId:"00000000-0000-0000-0000-000000000010",location:"Шиганшина",width:64,height:64,tileWidth:64,tileHeight:32,objects:[near,far],tiles:[]};
    const spy=vi.spyOn(HTMLCanvasElement.prototype,"getContext").mockReturnValue(null);
    renderer.loadMap(map);
    const layer=renderer.worldContainer.children[2] as Container;
    renderer.cullViewport({left:-200,top:-100,right:200,bottom:450});
    expect(layer.children[0].visible).toBe(true);
    expect(layer.children[1].visible).toBe(false);
    renderer.cullViewport({left:-200,top:1660,right:200,bottom:2150});
    expect(layer.children[0].visible).toBe(false);
    expect(layer.children[1].visible).toBe(true);
    expect(renderer.getMap()?.objects).toEqual([near,far]);
    renderer.destroy();spy.mockRestore();
  });

  it("preserves differentiated inhabitants and clock-driven night lighting without sepia wash",()=>{
    const player=buildCharacterProfile("Странник","player",true);
    expect(player.cloak).toBeDefined();
    const inhabitants=["Clara Hoffmann","Marta Braun","Anton Kruger","Felix Wagner","Lina Schulz"].map(name=>buildCharacterProfile(name,"Citizen",false));
    expect(new Set(inhabitants.map(x=>x.tunic)).size).toBeGreaterThan(1);
    const atmosphere=new AtmosphereLayer();
    const clock={currentDate:"0844-04-01",currentTime:"09:00",isoTimestamp:"0844-04-01T09:00:00",speed:1 as const,paused:false};
    expect(atmosphere.computeLightingTint(clock).alpha).toBeLessThan(.08);
    expect(atmosphere.computeNightFactor({...clock,currentTime:"23:00"})).toBe(1);
    expect(atmosphere.computeLightingTint({...clock,currentTime:"23:00"}).alpha).toBeGreaterThan(.3);
  });
});
