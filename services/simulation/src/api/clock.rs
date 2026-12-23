use axum::extract::{Extension, Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::auth::AuthenticatedSession;
use crate::api::ApiError;
use crate::domain::clock::WorldClock;
use crate::simulation::engine::SimulationEngine;

#[derive(Debug, Deserialize)]
pub struct UpdateClockPayload {
    pub speed: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateClockResponse {
    pub world_id: Uuid,
    pub clock: WorldClock,
    pub revision: i64,
}

pub async fn update_clock_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
    Json(payload): Json<UpdateClockPayload>,
) -> Result<Json<UpdateClockResponse>, ApiError> {
    let (clock, revision) = engine
        .update_clock(world_id, &session.session_id, payload.speed)
        .await?;
    Ok(Json(UpdateClockResponse {
        world_id,
        clock,
        revision,
    }))
}
