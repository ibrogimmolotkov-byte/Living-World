use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::api::auth::AuthenticatedSession;
use crate::api::ApiError;
use crate::domain::map::WorldMap;
use crate::domain::npc::NpcState;
use crate::domain::world::{SaveResult, WorldMetadata, WorldStateView};
use crate::persistence::database::check_health;
use crate::simulation::decision_engine::WorldEventKind;
use crate::simulation::engine::SimulationEngine;

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorldPayload {
    pub name: Option<String>,
    pub player_name: Option<String>,
    pub start_date: Option<String>,
    pub map_width: Option<u32>,
    pub map_height: Option<u32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SaveWorldPayload {
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerWorldEventPayload {
    pub event: WorldEventKind,
    pub duration_seconds: Option<f64>,
}

pub async fn health_handler(
    State(engine): State<SimulationEngine>,
) -> (StatusCode, Json<serde_json::Value>) {
    let db_ok = check_health(&engine.pool).await;
    if db_ok {
        (
            StatusCode::OK,
            Json(json!({
                "status": "ok",
                "database": "connected",
                "version": env!("CARGO_PKG_VERSION"),
            })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "degraded",
                "database": "disconnected",
                "version": env!("CARGO_PKG_VERSION"),
            })),
        )
    }
}

pub async fn list_worlds_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
) -> Result<Json<Vec<WorldMetadata>>, ApiError> {
    let worlds = engine.list_worlds(&session.session_id).await?;
    Ok(Json(worlds))
}

pub async fn create_world_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    payload: Option<Json<CreateWorldPayload>>,
) -> Result<(StatusCode, Json<WorldMetadata>), ApiError> {
    let body = payload.map(|Json(p)| p).unwrap_or_default();
    let metadata = engine
        .create_world(
            &session.session_id,
            body.name,
            body.player_name,
            body.start_date,
            body.map_width,
            body.map_height,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(metadata)))
}

pub async fn get_world_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<WorldMetadata>, ApiError> {
    let metadata = engine
        .get_world_metadata(world_id, &session.session_id)
        .await?;
    Ok(Json(metadata))
}

pub async fn get_world_state_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<WorldStateView>, ApiError> {
    let state = engine
        .get_world_state(world_id, &session.session_id)
        .await?;
    Ok(Json(state))
}

pub async fn get_world_npcs_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<Vec<NpcState>>, ApiError> {
    let npcs = engine.get_world_npcs(world_id, &session.session_id).await?;
    Ok(Json(npcs))
}

pub async fn trigger_world_event_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
    Json(payload): Json<TriggerWorldEventPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let active = engine
        .trigger_world_event(
            world_id,
            &session.session_id,
            payload.event,
            payload.duration_seconds.unwrap_or(30.0),
        )
        .await?;
    Ok(Json(json!({ "worldId": world_id, "activeEvent": active })))
}

pub async fn get_world_map_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<WorldMap>, ApiError> {
    let map = engine.get_world_map(world_id, &session.session_id).await?;
    Ok(Json(map))
}

pub async fn save_world_handler(
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    Path(world_id): Path<Uuid>,
    payload: Option<Json<SaveWorldPayload>>,
) -> Result<Json<SaveResult>, ApiError> {
    let expected = payload.and_then(|Json(p)| p.expected_revision);
    let result = engine
        .save_world(world_id, &session.session_id, expected)
        .await?;
    Ok(Json(result))
}
