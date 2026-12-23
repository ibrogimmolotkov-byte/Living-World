use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::clock::WorldClock;
use crate::domain::npc::NpcState;
use crate::domain::player::PlayerState;
use crate::domain::world::WorldStateView;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum WorldStreamEvent {
    #[serde(rename = "world.snapshot")]
    WorldSnapshot(WorldStateView),

    #[serde(rename = "world.delta")]
    WorldDelta {
        #[serde(rename = "worldId")]
        world_id: Uuid,
        clock: WorldClock,
        #[serde(skip_serializing_if = "Option::is_none")]
        player: Option<PlayerState>,
        npcs: Vec<NpcState>,
        revision: i64,
    },

    #[serde(rename = "clock.updated")]
    ClockUpdated {
        #[serde(rename = "worldId")]
        world_id: Uuid,
        clock: WorldClock,
        revision: i64,
    },

    #[serde(rename = "player.moved")]
    PlayerMoved {
        #[serde(rename = "worldId")]
        world_id: Uuid,
        player: PlayerState,
        revision: i64,
    },

    #[serde(rename = "npc.updated")]
    NpcUpdated {
        #[serde(rename = "worldId")]
        world_id: Uuid,
        npcs: Vec<NpcState>,
        revision: i64,
    },

    #[serde(rename = "save.completed")]
    SaveCompleted {
        #[serde(rename = "worldId")]
        world_id: Uuid,
        #[serde(rename = "snapshotId")]
        snapshot_id: Uuid,
        revision: i64,
        #[serde(rename = "savedAt")]
        saved_at: DateTime<Utc>,
    },

    #[serde(rename = "error")]
    Error { code: String, message: String },
}
