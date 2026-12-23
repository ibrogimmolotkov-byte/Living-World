import type { WorldMetadata, WorldState, WorldStreamEvent, SaveWorldResponse } from "@living-world/shared-types";

interface Sim {
  metadata():string; map():string; state():string; snapshot():string; move_player(x:number,y:number):string;
  set_clock(speed:number):string; step(delta:number):string; save(now:string):string; mark_persisted():void;
}
interface WasmModule { default():Promise<unknown>; LocalWorld:{create(body:string,now:string):Sim; restore(snapshot:string):Sim}; }
interface SaveRecord {id:string;metadata:WorldMetadata;snapshot:string}
type Listener=(event:WorldStreamEvent)=>void;
const DB="living-world-local-v1";
const STORE="worlds";
const worlds=new Map<string,Sim>();
const listeners=new Map<string,Set<Listener>>();
let wasmPromise:Promise<WasmModule>|undefined;
let dbPromise:Promise<IDBDatabase>|undefined;
let timer:ReturnType<typeof setInterval>|undefined;
let lastTick=0;
let lastAutoSave=0;
const saves=new Map<string,Promise<SaveWorldResponse>>();
function failure(status:number,code:string,message:string){return Object.assign(new Error(message),{status,code});}
function decode<T>(json:string):T{return JSON.parse(json) as T;}
function wasm(){
  if(!wasmPromise) wasmPromise=(async()=>{
    const url=new URL("assets/local-world.js",new URL(import.meta.env.BASE_URL,document.baseURI)).href;
    const m=await import(/* @vite-ignore */url) as WasmModule;
    await m.default();return m;
  })().catch(e=>{wasmPromise=undefined;throw failure(503,"ENGINE_LOAD",`Не удалось загрузить игровой движок: ${String(e)}`);});
  return wasmPromise;
}
function db(){
  if(!dbPromise) dbPromise=new Promise<IDBDatabase>((resolve,reject)=>{
    const req=indexedDB.open(DB,1);
    req.onupgradeneeded=()=>{req.result.createObjectStore(STORE,{keyPath:"id"});};
    req.onsuccess=()=>resolve(req.result);
    req.onerror=()=>reject(failure(503,"LOCAL_SAVE_UNAVAILABLE","Хранилище браузера недоступно"));
    req.onblocked=()=>reject(failure(503,"LOCAL_SAVE_UNAVAILABLE","Закройте другую вкладку игры"));
  }).catch(e=>{dbPromise=undefined;throw e;});
  return dbPromise;
}
async function readAll():Promise<SaveRecord[]>{
  const d=await db();
  return new Promise((resolve,reject)=>{const r=d.transaction(STORE).objectStore(STORE).getAll();r.onsuccess=()=>resolve(r.result as SaveRecord[]);r.onerror=()=>reject(r.error);});
}
async function persist(sim:Sim):Promise<void>{
  const metadata=decode<WorldMetadata>(sim.metadata());
  const snapshot=sim.snapshot();
  const d=await db();
  return new Promise((resolve,reject)=>{const t=d.transaction(STORE,"readwrite");t.objectStore(STORE).put({id:metadata.id,metadata,snapshot} satisfies SaveRecord);
    t.oncomplete=()=>{sim.mark_persisted();resolve();};t.onerror=()=>reject(failure(507,"LOCAL_SAVE_ERROR","Не удалось сохранить игру в браузере"));t.onabort=()=>reject(failure(507,"LOCAL_SAVE_ERROR","Сохранение в браузере прервано"));
  });
}
async function load(id:string):Promise<Sim>{
  const existing=worlds.get(id);if(existing)return existing;
  const records=await readAll(),record=records.find(r=>r.id===id);
  if(!record)throw failure(404,"WORLD_NOT_FOUND","Мир не найден");
  const m=await wasm();
  const cached=worlds.get(id);if(cached)return cached;
  const sim=m.LocalWorld.restore(record.snapshot);worlds.set(id,sim);return sim;
}
function emit(id:string,event:WorldStreamEvent){for(const listener of listeners.get(id)??[])listener(event);}
async function save(id:string,expected?:number):Promise<SaveWorldResponse>{
  const previous=saves.get(id);if(previous)await previous;
  const operation=(async()=>{
    const sim=await load(id),state=decode<WorldState>(sim.state());
    if(expected!==undefined && expected!==state.revision)throw failure(409,"REVISION_CONFLICT","Версия сохранения изменилась");
    const payload=decode<SaveWorldResponse>(sim.save(new Date().toISOString()));
    await persist(sim);
    emit(id,{type:"save.completed",payload});
    return payload;
  })();
  saves.set(id,operation);
  try{return await operation;}finally{if(saves.get(id)===operation)saves.delete(id);}
}
function startTimer(){
  if(timer)return;
  lastTick=performance.now();lastAutoSave=lastTick;
  timer=setInterval(()=>{
    const now=performance.now(),dt=Math.min(.25,(now-lastTick)/1000);lastTick=now;
    if(document.visibilityState==="hidden")return;
    for(const [id] of listeners){
      const sim=worlds.get(id);if(!sim)continue;
      const event=decode<WorldStreamEvent|null>(sim.step(dt));if(event)emit(id,event);
    }
    if(now-lastAutoSave>=30000){lastAutoSave=now;for(const id of listeners.keys())void save(id).catch(console.error);}
  },100);
}
function stopTimer(){if(timer&&listeners.size===0){clearInterval(timer);timer=undefined;}}
export function localSubscribe(worldId:string,onEvent:Listener):()=>void{
  let set=listeners.get(worldId);if(!set){set=new Set();listeners.set(worldId,set);}set.add(onEvent);
  void load(worldId).then(sim=>{if(set?.has(onEvent))onEvent({type:"world.snapshot",payload:decode<WorldState>(sim.state())});}).catch(e=>onEvent({type:"error",payload:{code:"LOCAL_LOAD",message:String(e)}}));
  startTimer();
  return ()=>{set?.delete(onEvent);if(!set?.size){listeners.delete(worldId);void save(worldId).catch(console.error);}stopTimer();};
}
if(typeof window!=="undefined"){
  document.addEventListener("visibilitychange",()=>{if(document.visibilityState==="hidden")for(const id of listeners.keys())void save(id).catch(console.error);else lastTick=performance.now();});
  window.addEventListener("pagehide",()=>{for(const id of listeners.keys())void save(id).catch(console.error);});
}
export async function localRequest(path:string,init?:RequestInit):Promise<unknown>{
  const method=init?.method??"GET";
  const body=typeof init?.body==="string"?JSON.parse(init.body):{};
  if(path==="/health")return {status:"ok",database:"local IndexedDB",version:"browser-wasm"};
  if(path==="/api/v1/auth/me"||path==="/api/v1/auth/login")return {authenticated:true,sessionId:"local-browser"};
  if(path==="/api/v1/auth/logout")return {authenticated:false};
  if(path==="/api/v1/worlds"){
    if(method==="GET")return (await readAll()).map(x=>x.metadata);
    if(method==="POST"){
      const m=await wasm();const sim=m.LocalWorld.create(JSON.stringify(body),new Date().toISOString());
      const metadata=decode<WorldMetadata>(sim.metadata());await persist(sim);worlds.set(metadata.id,sim);return metadata;
    }
  }
  const match=/^\/api\/v1\/worlds\/([^/]+)(?:\/(.+))?$/.exec(path);
  if(!match)throw failure(404,"NOT_FOUND","Локальная команда не найдена");
  const [,id,action]=match;
  const world=await load(id);
  if(method==="GET"){
    if(!action)return decode(world.metadata());
    if(action==="state")return decode(world.state());
    if(action==="map")return decode(world.map());
  }
  if(action==="player/move"){
    try{const payload=decode<Extract<WorldStreamEvent,{type:"player.moved"}>["payload"]>(world.move_player(body.target.x,body.target.y));emit(id,{type:"player.moved",payload});return payload;}
    catch(e){throw failure(400,"INVALID_TARGET",String(e));}
  }
  if(action==="clock"){
    try{const payload=decode<Extract<WorldStreamEvent,{type:"clock.updated"}>["payload"]>(world.set_clock(body.speed));emit(id,{type:"clock.updated",payload});return payload;}
    catch(e){throw failure(400,"INVALID_SPEED",String(e));}
  }
  if(action==="save")return save(id,body.expectedRevision);
  throw failure(404,"NOT_FOUND","Локальная команда не найдена");
}
