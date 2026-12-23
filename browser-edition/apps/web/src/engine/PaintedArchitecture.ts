import { Container, Graphics } from "pixi.js";
import type { MapObject } from "@living-world/shared-types";
import type { IsometricGrid } from "./IsometricGrid";
import type { BuiltObjectResult } from "./BuildingBuilder";

type Pt={x:number;y:number};
type Footprint={anchor:Pt;top:Pt;right:Pt;bottom:Pt;left:Pt};
const INK=0x343b37;
const WOOD=0x654a3a;
const STONE=0x999d90;
const mix=(a:Pt,b:Pt,t:number):Pt=>({x:a.x+(b.x-a.x)*t,y:a.y+(b.y-a.y)*t});
const up=(p:Pt,h:number):Pt=>({x:p.x,y:p.y-h});
const move=(p:Pt,x:number,y:number):Pt=>({x:p.x+x,y:p.y+y});
const shade=(c:number,d:number):number=>{const v=(n:number)=>Math.max(0,Math.min(255,Math.round(n+d)));return (v(c>>>16&255)<<16)|(v(c>>>8&255)<<8)|v(c&255);};
function hash(seed:number,i:number):number{let x=Math.imul(seed+73,0x45d9f3b)^Math.imul(i+17,0x27d4eb2d);x=Math.imul(x^(x>>>16),0x45d9f3b);return ((x^(x>>>16))>>>0)/4294967296;}
function polygon(g:Graphics,pts:Pt[],color:number,outline?:number,width=.8,alpha=1){g.poly(pts.flatMap(p=>[p.x,p.y])).fill({color,alpha});if(outline!==undefined)g.stroke({color:outline,width,alpha:.82});}
function line(g:Graphics,a:Pt,b:Pt,color:number,width=1,alpha=1){g.moveTo(a.x,a.y).lineTo(b.x,b.y).stroke({color,width,alpha});}
function ellipse(g:Graphics,p:Pt,rx:number,ry:number,color:number,alpha=1,stroke?:number){g.ellipse(p.x,p.y,rx,ry).fill({color,alpha});if(stroke!==undefined)g.stroke({color:stroke,width:.8,alpha:.85});}
function facePt(a:Pt,b:Pt,t:number,h:number){return up(mix(a,b,t),h);}
function faceQuad(g:Graphics,a:Pt,b:Pt,t0:number,t1:number,h0:number,h1:number,color:number,stroke?:number,width=.7){polygon(g,[facePt(a,b,t0,h0),facePt(a,b,t1,h0),facePt(a,b,t1,h1),facePt(a,b,t0,h1)],color,stroke,width);}
function faceArch(a:Pt,b:Pt,t0:number,t1:number,h0:number,h1:number):Pt[]{
  const span=t1-t0,mid=(t0+t1)/2,arch=Math.min(6,(h1-h0)*.28);
  return [facePt(a,b,t0,h0),facePt(a,b,t1,h0),facePt(a,b,t1,h1-arch),
    facePt(a,b,mid+span*.36,h1-arch*.33),facePt(a,b,mid,h1),
    facePt(a,b,mid-span*.36,h1-arch*.33),facePt(a,b,t0,h1-arch)];
}

/** Original storybook-style isometric city art, using real MapObject footprints. */
export class PaintedArchitecture {
  constructor(private readonly grid:IsometricGrid){}
  build(obj:MapObject):BuiltObjectResult {
    switch(obj.kind){
      case "house":case "shop":case "civic":return this.residential(obj);
      case "market_stall":return this.market(obj);
      case "fountain":return this.fountain(obj);
      case "tree":return this.tree(obj);
      case "lamp":return this.lamp(obj);
      case "wall_maria":case "wall_tower":case "outer_gate":case "inner_gate":return this.fortification(obj);
      case "bridge":return this.bridge(obj);
      case "crate":return this.crate(obj);
      default:return this.crate(obj);
    }
  }

  private footprint(obj:MapObject):Footprint {
    const anchor=this.grid.tileToScreen(obj.x+(obj.width-1)/2,obj.y+(obj.height-1)/2);
    const rel=(x:number,y:number):Pt=>{const p=this.grid.tileToScreen(x,y);return{x:(p.x-anchor.x)*.956,y:(p.y-anchor.y)*.956};};
    return {anchor,top:rel(obj.x-.5,obj.y-.5),right:rel(obj.x+obj.width-.5,obj.y-.5),bottom:rel(obj.x+obj.width-.5,obj.y+obj.height-.5),left:rel(obj.x-.5,obj.y+obj.height-.5)};
  }

  private shadow(g:Graphics,f:Footprint,h=25){
    const x=h*.48,y=h*.23;
    polygon(g,[f.left,f.bottom,move(f.bottom,x+6,y+3),move(f.right,x+6,y+3),f.right,f.top],0x344d4a,undefined,1,.23);
    polygon(g,[f.left,move(f.bottom,x*.65,y*.7),move(f.right,x*.65,y*.7),f.right,f.top],0x242e32,undefined,1,.23);
    polygon(g,[f.top,f.right,move(f.bottom,0,3),f.left],0x2c2f2b,undefined,1,.34);
  }

  private masonry(g:Graphics,a:Pt,b:Pt,h0:number,h1:number,color:number,seed:number){
    faceQuad(g,a,b,0,1,h0,h1,color,INK,1);
    const len=Math.hypot(b.x-a.x,b.y-a.y), cols=Math.max(2,Math.round(len/13));
    const rows=Math.max(1,Math.round((h1-h0)/7));
    for(let row=0;row<rows;row++){
      const bottom=h0+(h1-h0)*row/rows,top=h0+(h1-h0)*(row+1)/rows;
      const offset=(row%2)*.5/cols;
      for(let col=-1;col<cols;col++){
        const t0=Math.max(0,col/cols+offset+.005),t1=Math.min(1,(col+1)/cols+offset-.005);
        if(t1<=t0)continue;
        faceQuad(g,a,b,t0,t1,bottom+.4,top-.4,shade(color,(hash(seed,row*cols+col)-.5)*25));
        line(g,facePt(a,b,t0,top-.4),facePt(a,b,t1,top-.4),shade(color,30),.65,.55);
      }
      line(g,facePt(a,b,0,top),facePt(a,b,1,top),shade(color,-26),.65,.75);
    }
  }

  private window(g:Graphics,glow:Graphics,a:Pt,b:Pt,t:number,width:number,h:number,high:number,arched:boolean,shutter:number){
    const w=width/2;
    const shape=arched?faceArch(a,b,t-w,t+w,h,high):[facePt(a,b,t-w,h),facePt(a,b,t+w,h),facePt(a,b,t+w,high),facePt(a,b,t-w,high)];
    polygon(g,shape,0xd4c9a7,0x594a3c,1.25);
    const inset=w*.8;const inside=arched?faceArch(a,b,t-inset,t+inset,h+1.7,high-1.7):[facePt(a,b,t-inset,h+1.7),facePt(a,b,t+inset,h+1.7),facePt(a,b,t+inset,high-1.6),facePt(a,b,t-inset,high-1.6)];
    polygon(g,inside,0x304d57,0x37443f,.65);
    if(!arched){
      // Painted wooden shutters and iron hinges.
      faceQuad(g,a,b,t-w*1.62,t-w*1.08,h+.1,high,shutter,WOOD,.7);
      faceQuad(g,a,b,t+w*1.08,t+w*1.62,h+.1,high,shade(shutter,-12),WOOD,.7);
    }
    polygon(glow,inside,0xffcd77,undefined,1,.9);
    line(g,facePt(a,b,t,h+2),facePt(a,b,t,high-2),0xbaa884,.9);
    line(g,facePt(a,b,t-inset,h+(high-h)*.47),facePt(a,b,t+inset,h+(high-h)*.47),0xbaa884,.9);
    line(g,facePt(a,b,t-w*1.12,h-.2),facePt(a,b,t+w*1.12,h-.2),0x6f5743,2);
    line(glow,facePt(a,b,t-w,h),facePt(a,b,t+w,h),0xffd17d,3,.28);
  }

  private door(g:Graphics,a:Pt,b:Pt,t:number,w:number,h:number,color=0x6a4b35) {
    polygon(g,faceArch(a,b,t-w/2,t+w/2,0,h),0xc9b897,INK,1.25);
    polygon(g,faceArch(a,b,t-w*.39,t+w*.39,0,h-2.5),color,0x422f29,.9);
    for(let j=1;j<4;j++){const t0=t-w*.39+j*w*.78/4;line(g,facePt(a,b,t0,1),facePt(a,b,t0,h-5),shade(color,-22),.75);}
    const knob=facePt(a,b,t+w*.19,h*.38);ellipse(g,knob,1.2,1.2,0xd7b36c,1,INK);
  }

  private plasterFace(g:Graphics,glow:Graphics,a:Pt,b:Pt,h:number,body:number,seed:number,front:boolean,stone:boolean,shutter:number){
    faceQuad(g,a,b,0,1,0,h,body,INK,1.1);
    const floor=stone?14:10;
    this.masonry(g,a,b,0,floor,shade(body,-34),seed);
    const stories=Math.max(2,Math.round(h/25));
    const storyHeight=(h-floor)/stories;
    const len=Math.hypot(b.x-a.x,b.y-a.y);
    const bays=Math.max(1,Math.round(len/27));
    for(let story=0;story<stories;story++){
      const lo=floor+story*storyHeight,hi=lo+storyHeight;
      // Story bands, dark structural beams and diagonal braces.
      line(g,facePt(a,b,0,lo),facePt(a,b,1,lo),WOOD,2.5);
      for(let bay=0;bay<=bays;bay++){
        const t=bay/bays;line(g,facePt(a,b,t,lo),facePt(a,b,t,hi),WOOD,2.2);
      }
      for(let bay=0;bay<bays;bay++){
        const t0=bay/bays,t1=(bay+1)/bays,t=(t0+t1)/2;
        if(stone&&story===0&&front&&bay===Math.floor(bays/2))continue;
        if(front&&story===0&&bay===Math.floor(bays/2)){
          this.door(g,a,b,t,Math.min(.75/bays,.16),lo+storyHeight*.7);
        }else{
          this.window(g,glow,a,b,t,Math.min(.38/bays,.16),lo+storyHeight*.16,hi-storyHeight*.12,stone,shutter);
        }
        if(!stone&&story>0){
          line(g,facePt(a,b,t0,lo),facePt(a,b,t0+(t1-t0)*.23,hi),WOOD,1.5,.75);
          line(g,facePt(a,b,t1,lo),facePt(a,b,t1-(t1-t0)*.23,hi),WOOD,1.5,.75);
        }
      }
    }
    if(stone&&front)this.door(g,a,b,.5,Math.min(.24,.9/bays),floor+storyHeight*.9);
    line(g,facePt(a,b,0,h),facePt(a,b,1,h),0x4b3a31,3.4);
    // Uneven weather marks painted into plaster, sparingly.
    for(let i=0;i<Math.min(12,bays*4);i++){
      const t=hash(seed+11,i),y=floor+hash(seed+23,i)*(h-floor);
      line(g,facePt(a,b,t,y),facePt(a,b,t+.012,y-2-hash(seed,i)*4),shade(body,-27),.7,.45);
    }
  }

  private roofSlope(g:Graphics,e0:Pt,e1:Pt,r0:Pt,r1:Pt,color:number,seed:number){
    polygon(g,[e0,e1,r1,r0],color,0x423b35,1.2);
    const len=Math.hypot(e1.x-e0.x,e1.y-e0.y);
    const depth=Math.hypot(r0.x-e0.x,r0.y-e0.y);
    const rows=Math.max(4,Math.min(15,Math.round(depth/7)));
    const cols=Math.max(3,Math.min(22,Math.round(len/9)));
    const point=(u:number,v:number)=>mix(mix(e0,e1,u),mix(r0,r1,u),v);
    for(let row=0;row<rows;row++){
      const v0=row/rows,v1=(row+1)/rows,offset=row%2*.5/cols;
      for(let col=-1;col<cols;col++){
        const u0=Math.max(0,col/cols+offset+.002),u1=Math.min(1,(col+1)/cols+offset-.002);
        if(u1<=u0)continue;
        const cv=shade(color,(hash(seed,row*31+col)-.5)*30+(1-v0)*-7);
        polygon(g,[point(u0,v0),point(u1,v0),point(u1,v1-.008),point(u0,v1-.008)],cv);
        line(g,point(u0,v0),point(u1,v0),shade(color,-34),.9,.8);
        line(g,point(u0+.006,v1-.018),point(u1-.006,v1-.018),shade(color,36),.6,.58);
      }
    }
    line(g,e0,e1,shade(color,-40),3.1);
    line(g,r0,r1,shade(color,30),2.3);
  }

  private chimney(g:Graphics,p:Pt,seed:number){
    const h=18+hash(seed,8)*8;
    const a=move(p,-5,0),b=move(p,2,4),c=move(p,10,0),d=move(p,3,-4);
    polygon(g,[a,b,up(b,h),up(a,h)],0xa18d76,INK,.8);
    polygon(g,[b,c,up(c,h),up(b,h)],0x776d60,INK,.8);
    for(let y=4;y<h;y+=4){line(g,up(a,y),up(b,y),0x6e6157,.6);line(g,up(b,y),up(c,y),0x554e46,.6);}
    polygon(g,[up(move(a,-2,0),h),up(move(b,0,2),h),up(move(c,2,0),h),up(move(d,0,-2),h)],0x594a40,INK,.8);
    ellipse(g,up(p,h+.5),3.0,1.4,0x292c2b,.88);
    return up(p,h+1);
  }

  private residential(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);
    const g=new Graphics(),glow=new Graphics();glow.alpha=0;
    const seed=obj.x*31+obj.y*71+obj.variant*11;
    const variants=[
      {wall:0xd8c9a8,roof:0xa65342,shutter:0x536f66},
      {wall:0xe5d7bc,roof:0x4b6879,shutter:0x74614b},
      {wall:0xd7b99d,roof:0x975248,shutter:0x5a795d},
      {wall:0xc6c5ae,roof:0x3f7776,shutter:0x83664c},
      {wall:0xe0cdad,roof:0xa46d3f,shutter:0x48666b},
      {wall:0xcdbca0,roof:0x766681,shutter:0x514b3f},
    ];
    const theme=variants[(obj.variant+Math.floor(hash(seed,2)*3))%variants.length]??variants[0];
    const civic=obj.kind==="civic",shop=obj.kind==="shop";
    const h=civic?80+hash(seed,1)*12:shop?59+hash(seed,1)*12:48+hash(seed,1)*23;
    const roofH=civic?44:30+hash(seed,3)*16;
    this.shadow(g,f,h);
    this.plasterFace(g,glow,f.left,f.bottom,h,theme.wall,seed,true,civic,theme.shutter);
    this.plasterFace(g,glow,f.bottom,f.right,h,shade(theme.wall,-28),seed+47,false,civic,shade(theme.shutter,-10));
    const lift=(p:Pt)=>up({x:p.x*1.055,y:p.y*1.055},h);
    const l=lift(f.left),b=lift(f.bottom),r=lift(f.right),t=lift(f.top);
    let ridgeF:Pt,ridgeB:Pt;
    if((obj.variant+obj.x)%2===0){
      ridgeF=up(mix(l,b,.5),roofH);ridgeB=up(mix(t,r,.5),roofH);
      polygon(g,[l,b,ridgeF],theme.wall,INK,1);
      line(g,l,ridgeF,WOOD,2);line(g,b,ridgeF,WOOD,2);line(g,mix(l,b,.5),ridgeF,WOOD,2);
      this.roofSlope(g,t,l,ridgeB,ridgeF,shade(theme.roof,12),seed);
      this.roofSlope(g,b,r,ridgeF,ridgeB,shade(theme.roof,-20),seed+19);
    }else{
      ridgeF=up(mix(b,r,.5),roofH);ridgeB=up(mix(l,t,.5),roofH);
      polygon(g,[b,r,ridgeF],shade(theme.wall,-15),INK,1);
      line(g,b,ridgeF,WOOD,2);line(g,r,ridgeF,WOOD,2);line(g,mix(b,r,.5),ridgeF,WOOD,2);
      this.roofSlope(g,l,b,ridgeB,ridgeF,shade(theme.roof,12),seed);
      this.roofSlope(g,r,t,ridgeF,ridgeB,shade(theme.roof,-22),seed+19);
    }
    // Ridge beam, asymmetrical roof dormer and substantial stone chimney.
    line(g,ridgeF,ridgeB,shade(theme.roof,42),3);
    const chim=this.chimney(g,mix(ridgeF,ridgeB,.62),seed);
    const dorm=mix(ridgeF,b,.43);
    polygon(g,[move(dorm,-7,3),move(dorm,7,6),move(dorm,7,-6),move(dorm,-7,-10)],theme.wall,INK,.8);
    polygon(g,[move(dorm,-10,-8),move(dorm,0,-18),move(dorm,10,-5),move(dorm,0,-2)],shade(theme.roof,-12),INK,.8);
    g.roundRect(dorm.x-3,dorm.y-7,6,7,1).fill(0x344e53).stroke({color:0x5e4b3d,width:.8});
    if(shop)this.awning(g,f,theme.roof,seed);
    if(civic){
      const p=facePt(f.left,f.bottom,.5,h*.72);ellipse(g,p,6,7,0xe0d2ab,1,WOOD);line(g,p,move(p,0,-4),INK,1.1);line(g,p,move(p,3,1),INK,1.1);
    }
    // Flower boxes and small planted terracotta pots on facade.
    for(let i=0;i<2;i++){
      const p=facePt(f.left,f.bottom,.24+i*.49,13);
      g.rect(p.x-6,p.y-2,12,3).fill(0x9b644d).stroke({color:WOOD,width:.55});
      for(let j=0;j<5;j++){ellipse(g,move(p,-4+j*2,-4-hash(seed+j,i)*3),1.8,2,0x67874e);if(j%2===0)ellipse(g,move(p,-4+j*2,-6),1.0,1.2,0xe4b46c);}
    }
    container.addChild(g,glow);
    return{container,nightGlow:glow,smokeAnchor:{x:f.anchor.x+chim.x,y:f.anchor.y+chim.y,intensity:shop?1:.62},forgeAnchor:shop&&obj.variant%4===1?{x:f.anchor.x+f.bottom.x+7,y:f.anchor.y+f.bottom.y-8}:undefined};
  }

  private awning(g:Graphics,f:Footprint,color:number,seed:number){
    const a=facePt(f.left,f.bottom,.12,24),b=facePt(f.left,f.bottom,.88,24);
    const c=move(a,-10,8),d=move(b,-10,8);
    for(let i=0;i<7;i++){
      const t0=i/7,t1=(i+1)/7;
      const col=i%2?0xe1d6b8:shade(color,17);
      polygon(g,[mix(a,b,t0),mix(a,b,t1),mix(c,d,t1),mix(c,d,t0)],col,shade(col,-35),.6);
      const p0=mix(c,d,t0),p1=mix(c,d,t1),mid=mix(p0,p1,.5);
      polygon(g,[p0,p1,move(p1,0,3),move(mid,0,5),move(p0,0,3)],shade(col,-16),shade(col,-40),.6);
    }
    const p=facePt(f.bottom,f.right,.2,30);line(g,p,move(p,10,1),WOOD,1.7);
    g.roundRect(p.x+6,p.y+1,13,10,2).fill(0xa17c48).stroke({color:INK,width:1.0});ellipse(g,move(p,12.5,6),2.5,2.5,hash(seed,3)>.5?0x496e60:0xe6c47b);
  }

  private market(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);
    const g=new Graphics();this.shadow(g,f,34);
    const colors=[0xb96053,0x447b85,0x71834e,0xc39a5b,0x8a6780];
    const color=colors[obj.variant%colors.length]??colors[0];
    const baseH=13,postH=39;
    // Open trestle table with planks, legs and bins rather than a sealed box.
    for(const p of [f.left,f.bottom,f.right,f.top]){
      line(g,p,up(p,baseH),0x5d4939,3.2);
      line(g,move(p,-.5,0),up(move(p,-.5,0),baseH),0x9e7956,1.15);
    }
    polygon(g,[up(f.top,baseH),up(f.right,baseH),up(f.bottom,baseH),up(f.left,baseH)],0xb58d5a,WOOD,1.2);
    for(let i=1;i<5;i++)line(g,up(mix(f.top,f.left,i/5),baseH),up(mix(f.right,f.bottom,i/5),baseH),0x826444,.8);
    polygon(g,[up(f.left,baseH),up(f.bottom,baseH),up(f.bottom,baseH-3),up(f.left,baseH-3)],0x805b40,WOOD,.7);
    const goods=[0xd79743,0xb14e43,0x73914f,0xd4c9a0];
    for(let i=0;i<4;i++){
      const at=up(mix(mix(f.left,f.top,.5),mix(f.bottom,f.right,.5),.12+i*.25),baseH+2);
      g.roundRect(at.x-5,at.y-3,10,6,1).fill(0x9d784b).stroke({color:WOOD,width:.6});
      for(let j=0;j<4;j++){
        ellipse(g,move(at,-3+j*2,hash(i+obj.variant,j)*-2),1.7,1.5,goods[(obj.variant+i)%goods.length],1,shade(goods[(obj.variant+i)%goods.length],-25));
      }
    }
    // Draped striped fabric, pitched on two strong timber frames.
    for(const p of [f.left,f.bottom,f.right,f.top]){line(g,p,up(p,postH),WOOD,2.8);line(g,move(p,-.65,0),up(move(p,-.65,0),postH),0xc29c6b,.9);}
    const a=up(f.left,postH),b=up(f.bottom,postH),c=up(f.top,postH),d=up(f.right,postH),ridgeA=up(mix(a,c,.5),10),ridgeB=up(mix(b,d,.5),10);
    for(let i=0;i<7;i++){
      const t0=i/7,t1=(i+1)/7;const col=i%2?0xe4d3aa:color;
      polygon(g,[mix(a,b,t0),mix(a,b,t1),mix(ridgeA,ridgeB,t1),mix(ridgeA,ridgeB,t0)],shade(col,7),shade(col,-30),.7);
      polygon(g,[mix(ridgeA,ridgeB,t0),mix(ridgeA,ridgeB,t1),mix(c,d,t1),mix(c,d,t0)],shade(col,-22),shade(col,-40),.7);
      const a0=mix(a,b,t0),a1=mix(a,b,t1),mid=mix(a0,a1,.5);
      polygon(g,[a0,a1,move(a1,0,3),move(mid,0,6),move(a0,0,3)],shade(col,-9),shade(col,-32),.65);
      line(g,mix(ridgeA,ridgeB,t0),mix(a,b,t0),shade(col,-36),.75,.6);
    }
    line(g,ridgeA,ridgeB,shade(color,25),1.5);
    // Ground storage, sack, small basket.
    const p=move(f.bottom,4,-2);g.roundRect(p.x-4,p.y-9,8,10,2).fill(0xb49b70).stroke({color:WOOD,width:.8});ellipse(g,move(p,-9,-1),4,3,0x927449,1,WOOD);
    container.addChild(g);return{container};
  }

  private fountain(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);
    const g=new Graphics(),water=new Graphics();
    const oct=(rx:number,ry:number,y:number)=>Array.from({length:8},(_,i)=>{const a=Math.PI/8+i*Math.PI/4;return{x:Math.cos(a)*rx,y:y+Math.sin(a)*ry};});
    ellipse(g,{x:5,y:7},39,19,0x30433f,.28);
    polygon(g,oct(38,19,5),0x687875,INK,1);
    polygon(g,oct(38,19,-4),0xc0c5b3,INK,1.1);
    polygon(g,oct(30,14,-4),0x357582,0x677b76,1);
    polygon(g,oct(27,12,-4),0x4c9c9f);
    for(let i=0;i<8;i++){
      const a=Math.PI/8+i*Math.PI/4;const b=Math.PI/8+(i+1)*Math.PI/4;
      line(g,{x:Math.cos(a)*34,y:-4+Math.sin(a)*16},{x:Math.cos(b)*34,y:-4+Math.sin(b)*16},0xe0dabe,1.6);
      if(i<4){line(g,{x:Math.cos(a)*37,y:Math.sin(a)*18-3},{x:Math.cos(a)*37,y:Math.sin(a)*18+4},0x6f817e,.7);}
    }
    ellipse(g,{x:0,y:-4},18,8,0xa3d2c8,.23);
    g.ellipse(0,-4,24,10).stroke({color:0xa7ddd0,width:1,alpha:.65});
    g.roundRect(-6,-28,12,23,2).fill(0x96a79f).stroke({color:INK,width:.85});
    line(g,{x:-2,y:-26},{x:-2,y:-7},0xdbe1c6,2);
    ellipse(g,{x:0,y:-29},16,7,0x81978e,1,INK);
    ellipse(g,{x:0,y:-31},15,6,0xc5c9b3,1,INK);
    ellipse(g,{x:0,y:-31},11,4.4,0x53a6aa,1,0x77c5bf);
    g.roundRect(-2.6,-41,5.2,11,2).fill(0xcfd6bd).stroke({color:INK,width:.7});
    ellipse(g,{x:0,y:-42},4,2,0xb5c4ab,1,INK);
    container.addChild(g,water);
    return{container,fountainCenter:{x:f.anchor.x,y:f.anchor.y-41},fountainWater:water};
  }

  private tree(obj:MapObject):BuiltObjectResult {
    const anchor=this.grid.tileToScreen(obj.x,obj.y),container=new Container();container.position.set(anchor.x,anchor.y);
    const g=new Graphics(),canopy=new Container(),leaves=new Graphics();
    const seed=obj.x*51+obj.y*91+obj.variant*37, tall=obj.variant%3===1;
    const h=tall?41:29,rx=tall?13:24,ry=tall?31:20;
    ellipse(g,{x:10,y:5},rx+8,10,0x30453b,.22);ellipse(g,{x:0,y:2},8,4,0x253e34,.3);
    polygon(g,[{x:-3,y:0},{x:4,y:0},{x:2,y:-h},{x:-1,y:-h}],0x755741,0x493b32,1);
    line(g,{x:-1,y:-1},{x:-.8,y:-h},0xb59a70,1.5);
    line(g,{x:0,y:-h*.7},{x:-11,y:-h-7},0x5d4938,3);line(g,{x:1,y:-h*.6},{x:12,y:-h-6},0x73573c,2.8);
    const palettes=[[0x294f42,0x426d4b,0x699052,0xa6b86b],[0x2e6054,0x487c62,0x6c9d71,0xb0c788],[0x405b3b,0x70874b,0x9ba95c,0xc4c980]];
    const palette=palettes[obj.variant%3];
    for(let layer=0;layer<4;layer++){
      for(let i=0;i<12;i++){
        const a=hash(seed,20+i)*Math.PI*2,r=hash(seed,40+i)*.85;
        const p={x:Math.cos(a)*rx*r-layer*1.8,y:-h-9+Math.sin(a)*ry*r-layer*2.5};
        const w=(tall?6:8)+hash(seed,70+i)*7-layer*.8;
        ellipse(leaves,p,w,w*(tall?1.35:.84),palette[layer],.99);
      }
    }
    for(let i=0;i<19;i++){
      const a=hash(seed,100+i)*Math.PI*2,r=Math.sqrt(hash(seed,130+i))*.8;
      const p={x:Math.cos(a)*rx*r-3,y:-h-13+Math.sin(a)*ry*r};
      ellipse(leaves,p,1.4+hash(seed,170+i)*2.4,1.1+hash(seed,190+i)*1.5,shade(palette[3],8),.85);
    }
    canopy.addChild(leaves);container.addChild(g,canopy);
    return{container,swayNode:canopy,swayPhase:hash(seed,1)*Math.PI*2};
  }

  private lamp(obj:MapObject):BuiltObjectResult {
    const anchor=this.grid.tileToScreen(obj.x,obj.y),container=new Container();container.position.set(anchor.x,anchor.y);
    const g=new Graphics(),halo=new Graphics();
    ellipse(g,{x:3,y:2},7,3.4,0x334d45,.35);
    g.roundRect(-4,-6,8,8,1).fill(0xa0a498).stroke({color:INK,width:.8});
    line(g,{x:0,y:-5},{x:0,y:-33},0x304744,2.4);line(g,{x:-.7,y:-6},{x:-.7,y:-32},0x809084,.7);
    g.moveTo(0,-31).quadraticCurveTo(9,-40,10,-31).stroke({color:0x324b46,width:1.8});
    polygon(g,[{x:5,y:-31},{x:15,y:-31},{x:12,y:-34},{x:8,y:-34}],0x435c4f,INK,.65);
    g.roundRect(6,-31,8,9,1).fill(0xe8c989).stroke({color:0x42534b,width:1});line(g,{x:10,y:-31},{x:10,y:-22},0x5b6653,.8);
    ellipse(halo,{x:10,y:-26},23,17,0xffc56b,.10);ellipse(halo,{x:10,y:-26},12,10,0xffd797,.19);halo.alpha=.15;
    container.addChild(halo,g);return{container,lampHalo:halo};
  }

  private fortification(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);const g=new Graphics(),glow=new Graphics();
    const tower=obj.kind==="wall_tower",gate=obj.kind==="outer_gate"||obj.kind==="inner_gate";
    const h=tower?176:gate?152:142;this.shadow(g,f,h);
    this.masonry(g,f.left,f.bottom,0,h,0xa8aea0,obj.x*31+obj.y);
    this.masonry(g,f.bottom,f.right,0,h,0x879491,obj.x+obj.y*29);
    polygon(g,[up(f.top,h),up(f.right,h),up(f.bottom,h),up(f.left,h)],0xc0c6b3,INK,1.3);
    // Crenellations and raised stone parapets follow the actual tile footprint.
    for(const [a,b] of [[f.left,f.bottom],[f.bottom,f.right],[f.right,f.top],[f.top,f.left]] as const){
      const n=Math.max(2,Math.round(Math.hypot(b.x-a.x,b.y-a.y)/10));
      faceQuad(g,a,b,0,1,h,h+4,STONE,INK,.7);
      for(let i=0;i<n;i+=2)faceQuad(g,a,b,i/n,Math.min(1,(i+.85)/n),h+4,h+13,0xb5bcaa,INK,.75);
      line(g,up(a,h),up(b,h),0xd5d8c1,1.5);
    }
    if(gate){
      const [a,b]=obj.width>=obj.height?[f.left,f.bottom]:[f.bottom,f.right];
      polygon(g,faceArch(a,b,.14,.86,0,Math.min(h-18,82)),0x667b75,0xd5d8c1,4);
      polygon(g,faceArch(a,b,.20,.80,0,Math.min(h-24,74)),obj.blocksMovement?0x594c3b:0x283d3a,INK,1.4);
      if(obj.blocksMovement){
        for(let i=1;i<=6;i++)line(g,facePt(a,b,.20+i*.60/7,1),facePt(a,b,.20+i*.60/7,68),0x342e29,1.2);
        line(g,facePt(a,b,.20,8),facePt(a,b,.80,8),0x54645c,3);
      }else{
        // A real non-blocking gate is shown as an open, grounded arch.
        faceQuad(g,a,b,.21,.29,0,62,0x735643,INK,.9);
        faceQuad(g,a,b,.71,.79,0,62,0x735643,INK,.9);
        polygon(g,[facePt(a,b,.29,0),facePt(a,b,.71,0),facePt(a,b,.66,8),facePt(a,b,.34,8)],0x8b9390,INK,.7);
      }
    }else if(tower){
      for(const t of [.32,.65])this.window(g,glow,f.left,f.bottom,t,.11,h*.62,h*.77,true,0x4d6457);
      const p=up(mix(f.left,f.bottom,.53),h+9);line(g,p,up(p,19),0x3c4d46,2);
      polygon(g,[up(p,19),move(up(p,19),16,3),move(up(p,10),15,2),up(p,10)],0xa35143,INK,.7);
    }
    glow.alpha=0;container.addChild(g,glow);return{container,nightGlow:glow};
  }

  private bridge(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);const g=new Graphics();
    polygon(g,[f.top,f.right,move(f.bottom,2,7),move(f.left,2,7)],0x2f4d57,undefined,1,.54);
    polygon(g,[f.bottom,f.right,move(f.right,0,7),move(f.bottom,0,7)],0x64736f,INK,.9);
    polygon(g,[f.top,f.right,f.bottom,f.left],0xb8bba8,INK,.8);
    for(let i=1;i<7;i++)line(g,mix(f.top,f.left,i/7),mix(f.right,f.bottom,i/7),0x86928b,.9);
    for(const [a,b] of [[f.top,f.left],[f.right,f.bottom]] as const){
      faceQuad(g,a,b,0,1,0,8,0xa9b6a4,INK,.8);
      line(g,up(a,8),up(b,8),0xd5dac0,2);
      for(let i=0;i<5;i++)faceQuad(g,a,b,i/5,i/5+.05,0,10,0xc0c8b1,INK,.7);
    }
    container.addChild(g);return{container};
  }

  private crate(obj:MapObject):BuiltObjectResult {
    const f=this.footprint(obj),container=new Container();container.position.set(f.anchor.x,f.anchor.y);const g=new Graphics();
    const h=12;this.shadow(g,f,h);faceQuad(g,f.left,f.bottom,0,1,0,h,0xaa8254,WOOD,1);
    faceQuad(g,f.bottom,f.right,0,1,0,h,0x785b42,WOOD,1);polygon(g,[up(f.top,h),up(f.right,h),up(f.bottom,h),up(f.left,h)],0xc3a06b,WOOD,1);
    line(g,f.left,up(f.bottom,h),0x724e33,2);line(g,f.bottom,up(f.right,h),0x503e31,2);
    container.addChild(g);return{container};
  }
}
