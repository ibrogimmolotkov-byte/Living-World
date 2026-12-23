import { useEffect, useRef } from "react";
import type { WorldMap, MapObject } from "@living-world/shared-types";
import { usePlayerStore } from "../../stores/playerStore";
import { useWorldStore } from "../../stores/worldStore";

const terrainColors:Record<string,string>={
  grass:"#526e46",dirt:"#a3915e",cobblestone:"#858d80",plaza:"#a6a99b",
  water:"#43808a",wall_base:"#aab1a2",gate_floor:"#b7b3a1",building_floor:"#9d9076",
};
const roofs=["#b8654d","#a85242","#b27951","#536b78","#b75e48","#887a63"];

function paintObject(ctx:CanvasRenderingContext2D,o:MapObject){
  const {x,y,width:w,height:h,kind}=o;
  const stone=kind==="wall_maria"||kind==="wall_tower";
  const gate=kind==="inner_gate"||kind==="outer_gate";
  if(stone||gate){
    ctx.fillStyle=gate?"#d5ac62":"#d2d4ba";ctx.fillRect(x,y,w,h);
    ctx.strokeStyle="#55615a";ctx.lineWidth=.22;ctx.strokeRect(x+.08,y+.08,Math.max(.1,w-.16),Math.max(.1,h-.16));
    if(kind==="wall_tower"){ctx.fillStyle="#75847a";ctx.fillRect(x+w*.29,y+h*.29,w*.42,h*.42);}
    if(gate){ctx.fillStyle="#6d4e36";ctx.fillRect(x+w*.28,y+h*.28,w*.44,h*.44);}
    return;
  }
  if(kind==="house"||kind==="shop"||kind==="civic"){
    ctx.fillStyle="rgba(27,43,37,.35)";ctx.fillRect(x+.23,y+.28,w,h);
    const roof=roofs[(o.variant+(kind==="shop"?2:0))%roofs.length]??roofs[0];
    ctx.fillStyle=kind==="civic"?"#c59165":roof;ctx.fillRect(x+.10,y+.10,Math.max(.2,w-.2),Math.max(.2,h-.2));
    ctx.strokeStyle="#594c40";ctx.lineWidth=.14;ctx.strokeRect(x+.10,y+.10,Math.max(.2,w-.2),Math.max(.2,h-.2));
    ctx.strokeStyle="rgba(245,221,170,.65)";ctx.lineWidth=.14;
    ctx.beginPath();
    if(w>=h){ctx.moveTo(x+.22,y+h/2);ctx.lineTo(x+w-.22,y+h/2);}
    else{ctx.moveTo(x+w/2,y+.22);ctx.lineTo(x+w/2,y+h-.22);}
    ctx.stroke();return;
  }
  if(kind==="bridge"){ctx.fillStyle="#d1c7ad";ctx.fillRect(x,y,w,h);ctx.strokeStyle="#687c72";ctx.lineWidth=.18;ctx.strokeRect(x,y,w,h);return;}
  if(kind==="tree"){
    ctx.beginPath();ctx.arc(x+.5,y+.5,.48,0,Math.PI*2);ctx.fillStyle="#2e523e";ctx.fill();
    ctx.beginPath();ctx.arc(x+.35,y+.32,.28,0,Math.PI*2);ctx.fillStyle="#87a765";ctx.fill();return;
  }
  if(kind==="fountain"){
    ctx.beginPath();ctx.arc(x+w/2,y+h/2,Math.min(w,h)*.42,0,Math.PI*2);ctx.fillStyle="#69b5b6";ctx.fill();
    ctx.strokeStyle="#e2dcc0";ctx.lineWidth=.26;ctx.stroke();return;
  }
  ctx.fillStyle=kind==="market_stall"?"#bd9a5c":kind==="lamp"?"#d9cb96":"#9e8151";
  ctx.fillRect(x+.18,y+.18,Math.max(.2,w-.36),Math.max(.2,h-.36));
}

/** Top-down, cartographic LOD composed solely from the real server WorldMap. */
export function paintOverview(ctx:CanvasRenderingContext2D,map:WorldMap,w:number,h:number){
  ctx.clearRect(0,0,w,h);ctx.save();ctx.scale(w/map.width,h/map.height);
  ctx.fillStyle=terrainColors.grass;ctx.fillRect(0,0,map.width,map.height);
  for(const tile of map.tiles){
    ctx.fillStyle=terrainColors[tile.surface]??terrainColors.grass;
    ctx.fillRect(tile.x,tile.y,1.015,1.015);
  }
  // Real footprints only. Fortifications/gates are drawn on top as a legible
  // city silhouette, then bridges remain visible over the actual canal.
  const ordering=(o:MapObject)=>o.kind==="wall_maria"?2:o.kind==="wall_tower"?3:o.kind==="outer_gate"||o.kind==="inner_gate"?4:o.kind==="bridge"?5:1;
  const objects=[...map.objects].sort((a,b)=>ordering(a)-ordering(b));
  for(const o of objects)paintObject(ctx,o);
  ctx.restore();
}

export function CityOverview({onClose,onFocus}:{onClose:()=>void;onFocus:(x:number,y:number)=>void}){
  const map=useWorldStore(s=>s.map);
  const player=usePlayerStore(s=>s.player);
  const canvas=useRef<HTMLCanvasElement|null>(null);
  useEffect(()=>{
    if(!map||!canvas.current)return;
    const ctx=canvas.current.getContext("2d");if(!ctx)return;
    paintOverview(ctx,map,canvas.current.width,canvas.current.height);
  },[map]);
  useEffect(()=>{
    const close=(e:KeyboardEvent)=>{if(e.key==="Escape")onClose()};
    window.addEventListener("keydown",close);return()=>window.removeEventListener("keydown",close);
  },[onClose]);
  if(!map)return null;
  const walls=map.objects.filter(o=>o.kind==="wall_maria"||o.kind==="wall_tower").length;
  const buildings=map.objects.filter(o=>o.kind==="house"||o.kind==="shop"||o.kind==="civic").length;
  const scale=Math.min(6,960/Math.max(map.width,map.height));
  return <div className="city-overview-backdrop" role="dialog" aria-modal="true" aria-label="Карта города" onClick={onClose}>
    <section className="city-overview-sheet" onClick={e=>e.stopPropagation()}>
      <header className="city-overview-header">
        <div><span className="hud-overline">АТЛАС ЖИВОГО МИРА</span><h2>Шиганшина</h2><p>{map.width} × {map.height} клеток · {buildings} зданий</p></div>
        <button type="button" className="inspector-close" aria-label="Закрыть карту" onClick={onClose}>×</button>
      </header>
      <div className="city-map-compass"><span>ЗАПАД</span><strong>СЕВЕР ↑</strong><span>ВОСТОК</span></div>
      <button type="button" className="city-overview-map" aria-label="Выбрать район на карте"
        onClick={e=>{
          const rect=e.currentTarget.getBoundingClientRect();
          const x=e.detail===0?map.width/2:(e.clientX-rect.left)/rect.width*map.width;
          const y=e.detail===0?map.height/2:(e.clientY-rect.top)/rect.height*map.height;
          onFocus(Math.max(0,Math.min(map.width-1,Math.floor(x))),Math.max(0,Math.min(map.height-1,Math.floor(y))));
        }}>
        <canvas ref={canvas} width={Math.ceil(map.width*scale)} height={Math.ceil(map.height*scale)} aria-hidden="true"/>
        {player&&<span className="city-map-player" style={{left:`${(player.position.x+.5)/map.width*100}%`,top:`${(player.position.y+.5)/map.height*100}%`}} aria-hidden="true"/>}
      </button>
      <div className="city-map-compass"><span>СТЕНЫ: {walls} СЕКЦИЙ</span><strong>ЮГ ↓</strong><span>{map.tiles.length} КЛЕТОК</span></div>
      <div className="city-legend"><span><i className="legend-roof"/>Здания</span><span><i className="legend-wall"/>Стены</span><span><i className="legend-gate"/>Ворота</span><span><i className="legend-water"/>Вода</span><span><i className="legend-player"/>Вы</span></div>
      <p className="city-overview-hint">Коснитесь любого района, чтобы переместить камеру. Персонаж останется на месте.</p>
      {player&&<button type="button" className="menu-btn" onClick={()=>onFocus(player.position.x,player.position.y)}>К моему персонажу</button>}
    </section>
  </div>;
}
