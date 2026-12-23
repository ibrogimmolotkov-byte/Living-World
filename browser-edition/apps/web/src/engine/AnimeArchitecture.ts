import { assetUrl } from "../services/browserEdition";
import { Assets,Container,Graphics,Sprite,type Texture } from "pixi.js";
import type { MapObject } from "@living-world/shared-types";
import type { IsometricGrid } from "./IsometricGrid";
import type { BuiltObjectResult } from "./BuildingBuilder";

export interface AnimeSpriteSpec {
  readonly id:string;
  readonly file:string;
  readonly kinds:readonly MapObject["kind"][];
  readonly groundWidth:number;
  readonly footX:number;
  readonly footY:number;
}
interface LoadedArt {spec:AnimeSpriteSpec;texture:Texture}

/** Project actual map geometry to the ground corner of the isolated artwork.
 * Source images are original transparent art; no sprite contains roads/terrain.
 * Artwork is scaled isotropically from its documented ground width so it never
 * changes the authoritative tile occupancy or front-most depth key. */
export function animePlacement(grid:IsometricGrid,obj:MapObject,spec:AnimeSpriteSpec){
 const center=grid.tileToScreen(obj.x+(obj.width-1)/2,obj.y+(obj.height-1)/2);
 const front=grid.tileToScreen(obj.x+obj.width-.5,obj.y+obj.height-.5);
 const isHouse=obj.kind==="house"||obj.kind==="shop"||obj.kind==="civic";
 const targetWidth=(obj.width+obj.height)*grid.tileWidth*.5*(isHouse?.86:.996);
 return {center,x:front.x-center.x,y:front.y-center.y,scale:targetWidth/spec.groundWidth};
}

export class AnimeArchitecture {
 private loaded:LoadedArt[]=[];
 constructor(private readonly grid:IsometricGrid){}
 async preload(specs:readonly AnimeSpriteSpec[]):Promise<void>{
  // Graceful per-file fallback. Shared Pixi textures remain owned by the asset
  // cache, not individual lazy scenery Containers.
  const loaded=await Promise.all(specs.map(async spec=>{
   try {const texture=await Assets.load<Texture>(assetUrl(spec.file));return {spec,texture};}
   catch {return null;}
  }));
  this.loaded=loaded.filter((a):a is LoadedArt=>a!==null);
 }
 resident(name:string,role:string,isPlayer:boolean):Texture|undefined{
  const lower=role.toLowerCase();
  const female=/(анна|мария|клара|эльза|грета|ханна|лина|марта|мина|нора|софи|тесса|anna|maria|clara|elsa|greta|hanna|lina|martha|mina|nora|sophie|tessa|petra|carla|sasha|historia|frieda)/i.test(name);
  const id=isPlayer?"traveler":/guard|watch|soldier/.test(lower)?"guard":female?"woman":/merchant|smith|baker|artisan|shop|trade/.test(lower)?"merchant":"guard";
  return this.loaded.find(a=>a.spec.id===id)?.texture;
 }
 build(obj:MapObject):BuiltObjectResult|null{
  if((obj.kind==="outer_gate"||obj.kind==="inner_gate")&&obj.blocksMovement)return null;
  const candidates=this.loaded.filter(a=>a.spec.kinds.includes(obj.kind)&&
   (obj.kind!=="wall_maria"||a.spec.id===(obj.width>=obj.height?"wall-dr":"wall-dl")));
  if(!candidates.length)return null;
  const selected=candidates[((obj.variant+obj.x*31+obj.y*17)>>>0)%candidates.length];
  const {spec,texture}=selected;
  const {center,x,y,scale}=animePlacement(this.grid,obj,spec);
  const container=new Container();container.position.set(center.x,center.y);
  const sprite=new Sprite(texture);sprite.anchor.set(spec.footX/texture.width,spec.footY/texture.height);
  sprite.position.set(x,y);sprite.scale.set(scale);
  const fort=obj.kind==="wall_maria"||obj.kind==="wall_tower"||obj.kind==="outer_gate"||obj.kind==="inner_gate";
  if(fort){sprite.height=(obj.kind==="wall_maria"?196:253)+(obj.width+obj.height)*this.grid.tileHeight*.25;}
  if(obj.kind==="tree"){sprite.scale.set(scale*1.35);}
  container.label="anime:"+spec.id;
  const shadow=new Graphics();
  const corners=[
   this.grid.tileToScreen(obj.x-.5,obj.y-.5),this.grid.tileToScreen(obj.x+obj.width-.5,obj.y-.5),
   this.grid.tileToScreen(obj.x+obj.width-.5,obj.y+obj.height-.5),this.grid.tileToScreen(obj.x-.5,obj.y+obj.height-.5)
  ];
  shadow.poly(corners.flatMap(p=>[(p.x-center.x)*.95+5,(p.y-center.y)*.95+4])).fill({color:0x273c35,alpha:.34});
  container.addChild(shadow,sprite);
  if(obj.kind==="tree")return{container,swayNode:sprite,swayPhase:(obj.x+obj.y)*.45};
  return {container};
 }
}
