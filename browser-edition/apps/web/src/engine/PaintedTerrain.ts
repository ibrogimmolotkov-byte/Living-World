import { assetUrl } from "../services/browserEdition";
import { Container, Sprite, Texture } from "pixi.js";
import type { SurfaceType, WorldMap } from "@living-world/shared-types";
import type { IsometricGrid } from "./IsometricGrid";

type Pt = {x:number;y:number};
type Tile = {x:number;y:number;surface:SurfaceType};
export type ViewBounds = {left:number;top:number;right:number;bottom:number};
export function intersectsView(a:ViewBounds,b:ViewBounds):boolean {
  return !(a.right<b.left || a.left>b.right || a.bottom<b.top || a.top>b.bottom);
}

const PALETTE = {
  grass: 0x647c48, dirt: 0xa27d54, cobblestone: 0x686e69,
  plaza: 0x7d847d, water: 0x326b78, wall_base: 0x79776b,
  gate_floor: 0x767a71, building_floor: 0xb3a184,
} satisfies Record<SurfaceType,number>;

function hash(x:number,y:number,s=0):number {
  let h=Math.imul(x+173,374761393)^Math.imul(y+539,668265263)^Math.imul(s+19,1446643);
  h=Math.imul(h^(h>>>13),1274126177);return ((h^(h>>>16))>>>0)/4294967296;
}
function css(c:number, d=0):string {
  const v=(x:number)=>Math.max(0,Math.min(255,Math.round(x+d)));
  return `rgb(${v((c>>>16)&255)},${v((c>>>8)&255)},${v(c&255)})`;
}
function poly(ctx:CanvasRenderingContext2D,points:Pt[],fill:string,stroke?:string,width=1) {
  if(!points.length)return;
  ctx.beginPath();ctx.moveTo(points[0].x,points[0].y);
  for(const p of points.slice(1))ctx.lineTo(p.x,p.y);
  ctx.closePath();ctx.fillStyle=fill;ctx.fill();
  if(stroke){ctx.strokeStyle=stroke;ctx.lineWidth=width;ctx.stroke();}
}
function line(ctx:CanvasRenderingContext2D,a:Pt,b:Pt,color:string,width=.75) {
  ctx.beginPath();ctx.moveTo(a.x,a.y);ctx.lineTo(b.x,b.y);ctx.strokeStyle=color;ctx.lineWidth=width;ctx.stroke();
}

/**
 * Hand-crafted isometric ground atlas. Painterly shapes are deterministic in
 * world coordinates, so terrain never re-randomizes when the camera moves.
 * Cost is bounded by tiles and brush marks, not millions of per-pixel FBM
 * evaluations. Chunked Canvas2D textures preserve Pixi batching.
 */
type ChunkPlan={tiles:Tile[];bounds:ViewBounds};
type ChunkVisual={sprite:Sprite;texture:Texture;bounds:ViewBounds;used:number};

export class PaintedTerrain {
  private chunks=new Map<string,ChunkVisual>();
  private plans=new Map<string,ChunkPlan>();
  private surfaces=new Map<string,SurfaceType>();
  private ground:Container|null=null;
  private lazy=false;
  private tick=0;
  private artTextures=new Map<string,HTMLImageElement>();
  async preloadAnimeTextures():Promise<void>{
    await Promise.all(["grass","cobble","dirt","water"].map(name=>new Promise<void>(resolve=>{
      const img=new Image();img.onload=()=>{this.artTextures.set(name,img);resolve()};img.onerror=()=>resolve();
      img.src=assetUrl("assets/anime/terrain-"+name+".jpg");
    })));
  }
  constructor(private readonly grid:IsometricGrid) {}
  destroy(){
    for(const chunk of this.chunks.values())chunk.texture.destroy(true);
    this.chunks.clear();this.plans.clear();this.surfaces.clear();this.ground=null;
  }
  /** Large worlds allocate only visible atlas chunks; deterministic LRU restores
   * any evicted terrain from its real tiles as the player explores. */
  cullViewport(view:ViewBounds){
    this.tick++;
    for(const [key,plan] of this.plans){
      const visible=intersectsView(plan.bounds,view);
      let chunk=this.chunks.get(key);
      if(visible&&!chunk){this.renderChunk(key,plan);chunk=this.chunks.get(key);}
      if(chunk){chunk.sprite.visible=visible;if(visible)chunk.used=this.tick;}
    }
    if(this.lazy&&this.chunks.size>30){
      const evict=[...this.chunks.entries()].filter(([,v])=>!v.sprite.visible).sort((a,b)=>a[1].used-b[1].used);
      for(const [key,chunk] of evict){
        if(this.chunks.size<=30)break;
        this.ground?.removeChild(chunk.sprite);chunk.sprite.destroy();chunk.texture.destroy(true);this.chunks.delete(key);
      }
    }
  }

  build(map:WorldMap, ground:Container) {
    this.destroy();
    const probe=document.createElement("canvas");
    if(!probe.getContext("2d"))return;
    const mapTiles=new Map(map.tiles.map(t=>[`${t.x},${t.y}`,t.surface] as const));
    this.surfaces=mapTiles;this.ground=ground;this.lazy=map.width>64||map.height>64;this.tick=0;
    const tiles:Tile[]=[];
    const pad=6;
    for(let y=-pad;y<map.height+pad;y++)for(let x=-pad;x<map.width+pad;x++){
      tiles.push({x,y,surface:mapTiles.get(`${x},${y}`)??"grass"});
    }
    const halfW=this.grid.tileWidth/2, halfH=this.grid.tileHeight/2;
    const chunkSize=512;
    const corners=[this.grid.tileToScreen(-pad,-pad),this.grid.tileToScreen(map.width+pad-1,-pad),this.grid.tileToScreen(-pad,map.height+pad-1),this.grid.tileToScreen(map.width+pad-1,map.height+pad-1)];
    const minX=Math.floor(Math.min(...corners.map(p=>p.x))-halfW-2);
    const minY=Math.floor(Math.min(...corners.map(p=>p.y))-halfH-2);
    const maxX=Math.ceil(Math.max(...corners.map(p=>p.x))+halfW+2);
    const maxY=Math.ceil(Math.max(...corners.map(p=>p.y))+halfH+2);
    const buckets=new Map<string,Tile[]>();
    for(const t of tiles){
      const p=this.grid.tileToScreen(t.x,t.y);
      const ix0=Math.max(0,Math.floor((p.x-halfW-2-minX)/chunkSize));
      const ix1=Math.floor((p.x+halfW+2-minX)/chunkSize);
      const iy0=Math.max(0,Math.floor((p.y-halfH-2-minY)/chunkSize));
      const iy1=Math.floor((p.y+halfH+2-minY)/chunkSize);
      for(let iy=iy0;iy<=iy1;iy++)for(let ix=ix0;ix<=ix1;ix++){
        const key=`${ix},${iy}`;const bucket=buckets.get(key);
        if(bucket)bucket.push(t);else buckets.set(key,[t]);
      }
    }
    for(const [key,bucket] of buckets){
      const [ix,iy]=key.split(",").map(Number);
      const x=minX+ix*chunkSize,y=minY+iy*chunkSize;
      const w=Math.min(chunkSize,maxX-x),h=Math.min(chunkSize,maxY-y);
      if(w<=0||h<=0)continue;
      const plan:ChunkPlan={tiles:bucket,bounds:{left:x,top:y,right:x+w,bottom:y+h}};
      this.plans.set(key,plan);
      if(!this.lazy)this.renderChunk(key,plan);
    }
  }

  private renderChunk(key:string,plan:ChunkPlan){
    if(!this.ground||this.chunks.has(key))return;
    const {left,top,right,bottom}=plan.bounds;
    const canvas=document.createElement("canvas");canvas.width=right-left;canvas.height=bottom-top;
    const ctx=canvas.getContext("2d");if(!ctx)return;
    ctx.translate(-left,-top);
    for(const tile of plan.tiles)this.drawTile(ctx,tile,this.surfaces);
    const texture=Texture.from(canvas);
    const sprite=new Sprite(texture);sprite.position.set(left,top);this.ground.addChild(sprite);
    this.chunks.set(key,{sprite,texture,bounds:plan.bounds,used:this.tick});
  }

  private drawTile(ctx:CanvasRenderingContext2D,t:Tile,surfaces:Map<string,SurfaceType>){
    const {x,y,surface}=t;const p=(u:number,v:number)=>this.grid.tileToScreen(x+u,y+v);
    const border=[p(-.505,-.505),p(.505,-.505),p(.505,.505),p(-.505,.505)];
    const rough=hash(x,y,1);
    const tone=(rough-.5)*(surface==="grass"?18:12);
    poly(ctx,border,css(PALETTE[surface],tone));
    ctx.save();
    ctx.beginPath();ctx.moveTo(border[0].x,border[0].y);for(const v of border.slice(1))ctx.lineTo(v.x,v.y);ctx.closePath();ctx.clip();

    const key=surface==="grass"?"grass":surface==="water"?"water":surface==="dirt"?"dirt":"cobble";
    const art=this.artTextures.get(key);
    if(art){
      // Continuous mirrored source-space art, projected onto actual 2:1 tile
      // triangles. Source coordinates are deterministic across chunk boundaries.
      const period=4,mod=(n:number)=>((n%(period*2))+(period*2))%(period*2);
      const mx=mod(x),my=mod(y),fx=mx>=period,fy=my>=period;
      const sx=(fx?period*2-1-mx:mx)*art.width/period;
      const sy=(fy?period*2-1-my:my)*art.height/period;
      ctx.save();
      const a=p(-.5,-.5),b=p(.5,-.5),d=p(-.5,.5);
      ctx.transform(b.x-a.x,b.y-a.y,d.x-a.x,d.y-a.y,a.x,a.y);
      ctx.translate(fx?1:0,fy?1:0);ctx.scale(fx?-1:1,fy?-1:1);
      ctx.drawImage(art,sx,sy,art.width/period,art.height/period,0,0,1,1);
      ctx.restore();
      if(surface==="water")this.edgeTrim(ctx,t,surfaces,"rgba(183,173,129,.6)",true);
      else if(surface==="dirt"||surface==="cobblestone"||surface==="plaza")this.edgeTrim(ctx,t,surfaces,"rgba(103,129,69,.35)",false);
      ctx.restore();
      return;
    }

    if(surface==="grass"){
      // Leafy watercolor-like patches, warm tips and cool undergrowth;
      // brush dabs extend organically across the diamond without a tile outline.
      for(let i=0;i<6;i++){
        const u=hash(x,y,10+i*4)-.5,v=hash(x,y,11+i*4)-.5;
        const at=p(u,v);const rw=3+hash(x,y,12+i*4)*9;
        ctx.beginPath();ctx.ellipse(at.x,at.y,rw,rw*.43,0,0,Math.PI*2);
        ctx.fillStyle=i<2?"rgba(41,73,43,.19)":i<4?"rgba(154,169,96,.18)":"rgba(197,181,105,.14)";ctx.fill();
      }
      for(let i=0;i<4;i++)this.tuft(ctx,p(hash(x,y,31+i*3)-.5,hash(x,y,32+i*3)-.5),hash(x,y,33+i*3),i===0&&rough>.83);
    } else if(surface==="water"){
      const a=p(-.5,-.45),b=p(.5,.38);
      poly(ctx,[a,p(.5,-.4),b,p(-.5,.5)],"rgba(41,89,107,.22)");
      for(let j=0;j<5;j++){
        const at=p(hash(x,y,60+j)*.8-.4,hash(x,y,70+j)*.8-.4);
        const len=5+hash(x,y,80+j)*12;
        ctx.beginPath();ctx.moveTo(at.x-len/2,at.y);
        ctx.quadraticCurveTo(at.x,at.y-1.4,at.x+len/2,at.y);
        ctx.strokeStyle=j%2?"rgba(146,209,203,.55)":"rgba(29,64,83,.5)";ctx.lineWidth=j%2?.9:1.4;ctx.stroke();
      }
      this.edgeTrim(ctx,t,surfaces,"rgba(183,173,129,.72)",true);
    } else if(surface==="dirt"){
      for(let i=0;i<9;i++){
        const at=p(hash(x,y,90+i)-.5,hash(x,y,110+i)-.5);
        ctx.beginPath();ctx.ellipse(at.x,at.y,1+hash(x,y,130+i)*3,.6+hash(x,y,150+i),0,0,Math.PI*2);
        ctx.fillStyle=i%2?"rgba(101,75,48,.27)":"rgba(223,185,122,.28)";ctx.fill();
      }
      for(const offset of [-.17,.17]){
        line(ctx,p(-.5,offset),p(.5,offset),"rgba(91,65,45,.28)",1.4);
        line(ctx,p(-.5,offset+.045),p(.5,offset+.045),"rgba(218,169,111,.25)",.9);
      }
      this.edgeTrim(ctx,t,surfaces,"rgba(103,129,69,.64)",false);
    } else {
      // Distinct aged slate setts vs irregular large limestone plaza slabs.
      const plaza=surface==="plaza"||surface==="building_floor";
      const rows=plaza?3:4, cols=plaza?2:4;
      const stones=plaza?[0xaeb0a2,0x9da49c,0xb6b0a0,0x8f9993,0xa3a69c,0xb1b7ab]:
        [0x949c96,0x7e8984,0xa7a796,0x87918b,0x9a9689,0x89928d];
      for(let row=0;row<rows;row++){
        const v0=-.5+row/rows,v1=-.5+(row+1)/rows;
        const shift=((y*rows+row)%2+2)%2*.5/cols;
        for(let col=-1;col<=cols;col++){
          const u0=-.5+col/cols+shift,u1=u0+1/cols;
          if(u1<=-.5||u0>=.5)continue;
          const r=hash(x*31+col,y*17+row,201);
          const j=(hash(x*31+col,y*17+row,211)-.5)*.026;
          const inset=plaza?.014:.013;
          const a=p(u0+inset,v0+inset+j),b=p(u1-inset,v0+inset),
                c=p(u1-inset-j,v1-inset),d=p(u0+inset,v1-inset-j);
          const stone=stones[Math.floor(r*stones.length)]??stones[0];
          poly(ctx,[a,b,c,d],css(stone,(hash(x,y,row*11+col+241)-.5)*11));
          line(ctx,a,b,"rgba(233,224,196,.34)",.75);
          line(ctx,a,d,"rgba(227,222,208,.22)",.65);
          line(ctx,d,c,"rgba(57,67,66,.38)",.85);
          if(plaza&&r>.68){const m=p((u0+u1)/2,(v0+v1)/2);line(ctx,m,p(u1-.07,v0+.08),"rgba(80,86,77,.45)",.55);}
        }
      }
      if(surface==="cobblestone"||surface==="plaza")this.edgeTrim(ctx,t,surfaces,"rgba(97,121,73,.62)",false);
      if(rough>.82){
        const at=p(.18,-.14);ctx.beginPath();ctx.ellipse(at.x,at.y,5+rough*5,2.2,0,0,Math.PI*2);
        ctx.fillStyle="rgba(40,70,76,.26)";ctx.fill();line(ctx,{x:at.x-3,y:at.y-1},{x:at.x+1,y:at.y-1.5},"rgba(213,229,207,.34)",.6);
      }
    }
    ctx.restore();
  }

  private edgeTrim(ctx:CanvasRenderingContext2D,t:Tile, surfaces:Map<string,SurfaceType>,color:string,water:boolean){
    const neighbors=[[-1,0],[0,-1],[1,0],[0,1]] as const;
    const edgeUV=[[-.5,-.5,-.5,.5],[-.5,-.5,.5,-.5],[.5,-.5,.5,.5],[-.5,.5,.5,.5]];
    for(let i=0;i<4;i++){
      const [dx,dy]=neighbors[i];const neighbor=surfaces.get(`${t.x+dx},${t.y+dy}`);
      if(water?neighbor==="water":neighbor!=="grass")continue;
      const [u0,v0,u1,v1]=edgeUV[i];
      for(let j=0;j<7;j++){
        const q=j/7,r=(j+1)/7,thick=.04+hash(t.x,t.y,320+i*7+j)*.075;
        const pp=(u:number,v:number)=>this.grid.tileToScreen(t.x+u,t.y+v);
        const a=pp(u0+(u1-u0)*q,v0+(v1-v0)*q),
          b=pp(u0+(u1-u0)*r,v0+(v1-v0)*r),
          c=pp((u0+(u1-u0)*r)-dx*thick,(v0+(v1-v0)*r)-dy*thick),
          d=pp((u0+(u1-u0)*q)-dx*thick,(v0+(v1-v0)*q)-dy*thick);
        poly(ctx,[a,b,c,d],color);
      }
    }
  }

  private tuft(ctx:CanvasRenderingContext2D,p:Pt,r:number,flower:boolean){
    const h=2+r*3.4;
    ctx.beginPath();ctx.moveTo(p.x,p.y);ctx.lineTo(p.x-2-r,p.y-h*.8);ctx.moveTo(p.x,p.y);ctx.lineTo(p.x+.3,p.y-h);ctx.moveTo(p.x,p.y);ctx.lineTo(p.x+2+r,p.y-h*.65);
    ctx.strokeStyle=r>.55?"rgba(190,190,110,.68)":"rgba(44,77,45,.65)";ctx.lineWidth=.75;ctx.stroke();
    if(flower){ctx.beginPath();ctx.arc(p.x+.5,p.y-h,1.15,0,Math.PI*2);ctx.fillStyle="#e5bd74";ctx.fill();}
  }
}
