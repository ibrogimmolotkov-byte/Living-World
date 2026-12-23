#![allow(dead_code)]
mod domain;
mod simulation;
use chrono::{DateTime,Utc};
use serde::{Deserialize,Serialize};
use serde_json::json;
use uuid::Uuid;
use wasm_bindgen::prelude::*;
use domain::{clock::{SimulationClock,WorldClock}, map::WorldMap, npc::NpcAgent, player::{GridCoord,MovementState,PlayerState}, social::WorldSocialState, world::{WorldMetadata,WorldStateView}};
use simulation::{movement::find_path,npc_scheduler::create_initial_npcs,decision_engine::WorldEventKind,tick::execute_tick_full};

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
struct Create { name:Option<String>, player_name:Option<String>,start_date:Option<String>,map_width:Option<u32>,map_height:Option<u32> }
#[derive(Serialize,Deserialize)]
struct Snapshot { metadata:WorldMetadata, clock:WorldClock, player:PlayerState, npcs:Vec<NpcAgent>, social:WorldSocialState, revision:i64,last_saved_at:Option<DateTime<Utc>>,tick:u64, #[serde(default)] overflow:Vec<(Uuid,domain::memory::MemoryEntry)> }
fn err(e:impl std::fmt::Display)->JsValue {JsValue::from_str(&e.to_string())}
fn encode<T:Serialize>(x:&T)->Result<String,JsValue>{serde_json::to_string(x).map_err(err)}

#[wasm_bindgen]
pub struct LocalWorld {metadata:WorldMetadata,map:WorldMap,clock:SimulationClock,player:PlayerState,npcs:Vec<NpcAgent>,social:WorldSocialState,revision:i64,last_saved_at:Option<DateTime<Utc>>,tick:u64,overflow:Vec<(Uuid,domain::memory::MemoryEntry)>}
#[wasm_bindgen]
impl LocalWorld {
  pub fn create(body:&str,now:&str)->Result<LocalWorld,JsValue>{
    let c:Create=serde_json::from_str(body).map_err(err)?;
    let now:DateTime<Utc>=now.parse().map_err(err)?;
    let id=Uuid::new_v4();
    let start=c.start_date.unwrap_or_else(||"0844-04-01T08:00:00".to_string());
    let clock=SimulationClock::from_iso(&start,1,false,1.0).map_err(err)?;
    let map=WorldMap::generate_shiganshina(id,c.map_width.unwrap_or(160).clamp(24,160),c.map_height.unwrap_or(160).clamp(24,160));
    let spawn=map.nearest_walkable(GridCoord{x:map.width/2,y:map.height/2+3});
    let player=PlayerState::new(id,c.player_name.unwrap_or_else(||"Traveler".into()),spawn.x as f32,spawn.y as f32);
    let npcs=create_initial_npcs(&map);
    let metadata=WorldMetadata{id,name:c.name.unwrap_or_else(||"Shiganshina District — Pre-Fall".into()),universe:"Attack on Titan".into(),location:"Shiganshina District".into(),start_date:start,map_width:map.width,map_height:map.height,created_at:now,updated_at:now};
    Ok(Self{metadata,map,clock,player,npcs,social:WorldSocialState::default(),revision:1,last_saved_at:Some(now),tick:0,overflow:Vec::new()})
  }
  pub fn restore(snapshot:&str)->Result<LocalWorld,JsValue>{
     let mut s:Snapshot=serde_json::from_str(snapshot).map_err(err)?;
     let map=WorldMap::generate_shiganshina(s.metadata.id,s.metadata.map_width,s.metadata.map_height);
     let clock=SimulationClock::from_iso(&s.clock.iso_timestamp,s.clock.speed,s.clock.paused,1.0).map_err(err)?;
     for agent in &mut s.npcs { agent.memory.mark_all_persisted(); }
     Ok(Self{metadata:s.metadata,map,clock,player:s.player,npcs:s.npcs,social:s.social,revision:s.revision,last_saved_at:s.last_saved_at,tick:s.tick,overflow:s.overflow})
  }
  pub fn metadata(&self)->Result<String,JsValue>{encode(&self.metadata)}
  pub fn map(&self)->Result<String,JsValue>{encode(&self.map)}
  pub fn state(&self)->Result<String,JsValue>{encode(&WorldStateView{world_id:self.metadata.id,clock:self.clock.to_view(),player:self.player.clone(),npcs:self.npcs.iter().map(|n|n.state.clone()).collect(),revision:self.revision,last_saved_at:self.last_saved_at})}
  pub fn snapshot(&self)->Result<String,JsValue>{encode(&Snapshot{metadata:self.metadata.clone(),clock:self.clock.to_view(),player:self.player.clone(),npcs:self.npcs.clone(),social:self.social.clone(),revision:self.revision,last_saved_at:self.last_saved_at,tick:self.tick,overflow:self.overflow.clone()})}
  pub fn move_player(&mut self,x:u32,y:u32)->Result<String,JsValue>{
    if !self.map.is_walkable(x,y){return Err(err("Target is outside map or blocked by obstacle"));}
    let start=self.player.current_tile();
    let path=find_path(&self.map,start,GridCoord{x,y}).ok_or_else(||err("No walkable route to destination"))?;
    self.player.path=path.clone();
    self.player.movement_state=if path.is_empty()||(path.len()==1&&path[0]==start){MovementState::Idle}else{MovementState::Walking};
    encode(&json!({"accepted":true,"worldId":self.metadata.id,"player":self.player,"path":path,"revision":self.revision}))
  }
  pub fn set_clock(&mut self,speed:u8)->Result<String,JsValue>{
    self.clock.set_speed(speed).map_err(err)?;
    encode(&json!({"worldId":self.metadata.id,"clock":self.clock.to_view(),"revision":self.revision}))
  }
  pub fn step(&mut self,delta:f64)->Result<String,JsValue>{
    self.tick+=1;
    for (npc,entry) in self.overflow.iter().take(4) { let _=self.social.enqueue_memory_retry(*npc,entry.clone()); }
    let outcome=execute_tick_full(&mut self.clock,&self.map,&mut self.player,&mut self.npcs,&mut self.social,delta.clamp(0.,0.25),self.tick,WorldEventKind::Calm);
    // Keep overflow in local snapshots until the authoritative agent memory holds it.
    for (npc,entry) in outcome.overflow_memories { if !self.overflow.iter().any(|(_,m)|m.id==entry.id) { self.overflow.push((npc,entry)); } }
    self.overflow.retain(|(id,entry)| !self.npcs.iter().any(|n|n.state.id==*id && n.memory.contains_id(entry.id)));
    if !outcome.clock_changed&&!outcome.player_changed&&outcome.changed_npcs.is_empty(){return Ok("null".into());}
    encode(&domain::events::WorldStreamEvent::WorldDelta{world_id:self.metadata.id,clock:self.clock.to_view(),player:outcome.player_changed.then(||self.player.clone()),npcs:outcome.changed_npcs,revision:self.revision})
  }
  pub fn mark_persisted(&mut self){for n in &mut self.npcs {n.memory.mark_all_persisted();}}
  pub fn save(&mut self,now:&str)->Result<String,JsValue>{
    let now:DateTime<Utc>=now.parse().map_err(err)?;
    self.revision+=1; self.last_saved_at=Some(now);self.metadata.updated_at=now;
    encode(&json!({"worldId":self.metadata.id,"snapshotId":Uuid::new_v4(),"revision":self.revision,"savedAt":now}))
  }
}
