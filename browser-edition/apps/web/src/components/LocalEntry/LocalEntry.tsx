import { useCallback,useEffect,useState } from "react";
import type { WorldMetadata } from "@living-world/shared-types";
import { api } from "../../services/api";
import { assetUrl } from "../../services/browserEdition";
import { saveService } from "../../services/saveService";

export function LocalEntry({onResume,onNew}:{onResume:(id:string)=>Promise<void>;onNew:()=>Promise<void>}){
 const [worlds,setWorlds]=useState<WorldMetadata[]>([]);
 const [loading,setLoading]=useState(true);
 const [busy,setBusy]=useState(false);
 const [error,setError]=useState<string|null>(null);
 const refresh=useCallback(async()=>{
  setLoading(true);setError(null);
  try{
   const list=await api.listWorlds();
   setWorlds([...list].sort((a,b)=>Date.parse(b.updatedAt)-Date.parse(a.updatedAt)));
  }catch(e){setError(e instanceof Error?e.message:"Не удалось прочитать сохранения");}
  finally{setLoading(false)}
 },[]);
 useEffect(()=>{void refresh()},[refresh]);
 const active=worlds.find(w=>w.id===saveService.getSavedWorldId())??worlds[0];
 async function run(action:()=>Promise<void>){
  if(busy)return;setBusy(true);setError(null);
  try{await action()}catch(e){setError(e instanceof Error?e.message:"Не удалось запустить мир");}
  finally{setBusy(false)}
 }
 return <section className="local-entry" data-testid="local-entry" aria-label="Главное меню">
  <div className="local-entry-art" aria-hidden="true"><img src={assetUrl("assets/anime/stone-red.png")} alt=""/></div>
  <div className="local-entry-panel">
   <span className="local-entry-kicker"><i/> ОДИНОЧНАЯ ИГРА</span>
   <h1>LIVING<br/><em>WORLD</em></h1>
   <p className="local-entry-subtitle">Шиганшина · 844 год</p>
   <p className="local-entry-description">Город за стенами. Жители со своими делами, течением времени и собственной жизнью.</p>
   <div className="local-entry-actions">
    {active&&<button className="menu-btn local-entry-primary" disabled={busy||loading} onClick={()=>void run(()=>onResume(active.id))}>
     Продолжить игру <span>→</span>
    </button>}
    <button className="menu-btn local-entry-primary" disabled={busy||loading} onClick={()=>void run(onNew)}>
     {busy?"Запуск мира…":active?"Новая игра":"Начать игру"} <span>→</span>
    </button>
   </div>
   {loading&&<p className="local-entry-note">Проверка локальных сохранений…</p>}
   {error&&<div className="local-entry-error" role="alert">{error}<button className="menu-btn secondary" onClick={()=>void refresh()}>Повторить</button></div>}
   {worlds.length>1&&<details className="local-entry-saves"><summary>Другие сохранения ({worlds.length-1})</summary>
    {worlds.filter(w=>w.id!==active?.id).map(w=><button key={w.id} className="menu-btn secondary" disabled={busy} onClick={()=>void run(()=>onResume(w.id))}>
      <span>{w.mapWidth}×{w.mapHeight} · {new Date(w.updatedAt).toLocaleString("ru-RU")}</span><span>→</span>
    </button>)}
   </details>}
   <p className="local-entry-note">Сохранения хранятся в этом браузере. Для игры не нужен отдельный сервер.</p>
  </div>
 </section>
}
