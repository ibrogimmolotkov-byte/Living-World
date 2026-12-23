use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::clock::WorldClock;
use crate::domain::npc::NpcState;
use crate::domain::player::PlayerState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldMetadata {
    pub id: Uuid,
    pub name: String,
    pub universe: String,
    pub location: String,
    pub start_date: String,
    pub map_width: u32,
    pub map_height: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldStateView {
    pub world_id: Uuid,
    pub clock: WorldClock,
    pub player: PlayerState,
    pub npcs: Vec<NpcState>,
    pub revision: i64,
    pub last_saved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub snapshot_id: Uuid,
    pub world_id: Uuid,
    pub revision: i64,
    pub saved_at: DateTime<Utc>,
}
