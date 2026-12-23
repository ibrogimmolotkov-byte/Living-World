use axum::extract::{Extension, Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::auth::AuthenticatedSession;
use crate::api::ApiError;
use crate::domain::player::{GridCoord, PlayerState};
use crate::simulation::engine::SimulationEngine;

#[derive(Debug, Deserialize)]
pub struct MovePlayerPayload {
    pub target: GridCoord,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovePlayerResponse {
    pub accepted: bool,
    pub player: PlayerState,
    pub path: Vec<GridCoord>,
    pub revision: i64,
}

pub async fn move_player_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
    Json(payload): Json<MovePlayerPayload>,
) -> Result<Json<MovePlayerResponse>, ApiError> {
    let (player, path, revision) = engine
        .move_player(world_id, &session.session_id, payload.target)
        .await?;
    Ok(Json(MovePlayerResponse {
        accepted: true,
        player,
        path,
        revision,
    }))
}
