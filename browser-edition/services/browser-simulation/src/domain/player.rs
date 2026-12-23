use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct GridCoord {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MovementState {
    Idle,
    Walking,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub id: Uuid,
    pub world_id: Uuid,
    pub name: String,
    pub position: Position,
    pub direction: f32,
    pub movement_state: MovementState,
    #[serde(default)]
    pub path: Vec<GridCoord>,
}

impl PlayerState {
    pub fn new(world_id: Uuid, name: String, start_x: f32, start_y: f32) -> Self {
        Self {
            id: Uuid::new_v4(),
            world_id,
            name,
            position: Position {
                x: start_x,
                y: start_y,
            },
            direction: 0.0,
            movement_state: MovementState::Idle,
            path: Vec::new(),
        }
    }

    pub fn current_tile(&self) -> GridCoord {
        GridCoord {
            x: self.position.x.round().max(0.0) as u32,
            y: self.position.y.round().max(0.0) as u32,
        }
    }
}
