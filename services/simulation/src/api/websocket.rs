use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Extension, Path, State};
use axum::http::header::ORIGIN;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures::{SinkExt, StreamExt};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::api::auth::{is_origin_allowed, AuthenticatedSession};
use crate::api::ApiError;
use crate::domain::events::WorldStreamEvent;
use crate::simulation::engine::SimulationEngine;

pub async fn ws_stream_handler(
    ws: WebSocketUpgrade,
    State(engine): State<SimulationEngine>,
    Extension(session): Extension<AuthenticatedSession>,
    headers: HeaderMap,
    Path(world_id): Path<Uuid>,
) -> Response {
    // Enforce explicit Origin validation on WebSocket upgrades (prevents CSWSH)
    let origin_ok = headers
        .get(ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(|origin| is_origin_allowed(origin, &headers, &engine.config))
        .unwrap_or(false);

    if !origin_ok {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": {
                    "code": "WS_ORIGIN_DENIED",
                    "message": "WebSocket Origin header missing or not allowed"
                }
            })),
        )
            .into_response();
    }

    // Verify session owns this world before upgrading socket
    if let Err(err) = engine
        .verify_world_owner(world_id, &session.session_id)
        .await
    {
        return ApiError(err).into_response();
    }

    let session_id = session.session_id;
    ws.on_upgrade(move |socket| handle_socket(socket, engine, world_id, session_id))
}

async fn handle_socket(
    socket: WebSocket,
    engine: SimulationEngine,
    world_id: Uuid,
    session_id: String,
) {
    let (mut sender, mut receiver) = socket.split();

    // 1. Subscribe BEFORE reading snapshot so zero delta events are lost between snapshot & stream
    let mut rx = engine.broadcaster.subscribe(world_id).await;

    // 2. Send initial authoritative world snapshot on connection / reconnect
    let (mut min_revision, mut min_iso) = match engine.get_world_state(world_id, &session_id).await
    {
        Ok(state) => {
            let rev = state.revision;
            let iso = state.clock.iso_timestamp.clone();
            let snapshot = WorldStreamEvent::WorldSnapshot(state);
            if let Ok(text) = serde_json::to_string(&snapshot) {
                if sender.send(Message::Text(text)).await.is_err() {
                    return;
                }
            }
            (rev, iso)
        }
        Err(err) => {
            let error_event = WorldStreamEvent::Error {
                code: "WORLD_NOT_FOUND".to_string(),
                message: err.to_string(),
            };
            if let Ok(text) = serde_json::to_string(&error_event) {
                let _ = sender.send(Message::Text(text)).await;
            }
            let _ = sender.close().await;
            return;
        }
    };

    let mut send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let is_stale = match &event {
                        WorldStreamEvent::WorldDelta {
                            revision, clock, ..
                        }
                        | WorldStreamEvent::ClockUpdated {
                            revision, clock, ..
                        } => {
                            *revision < min_revision
                                || (*revision == min_revision && clock.iso_timestamp < min_iso)
                        }
                        _ => false,
                    };
                    if is_stale {
                        continue;
                    }
                    if let Ok(text) = serde_json::to_string(&event) {
                        if sender.send(Message::Text(text)).await.is_err() {
                            break;
                        }
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    warn!(%world_id, skipped, "WebSocket subscriber lagged; resyncing snapshot");
                    if let Ok(state) = engine.get_world_state(world_id, &session_id).await {
                        min_revision = state.revision;
                        min_iso = state.clock.iso_timestamp.clone();
                        let snap = WorldStreamEvent::WorldSnapshot(state);
                        if let Ok(text) = serde_json::to_string(&snap) {
                            if sender.send(Message::Text(text)).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    });

    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Close(_) => break,
                Message::Ping(_) | Message::Pong(_) | Message::Text(_) | Message::Binary(_) => {}
            }
        }
    });

    tokio::select! {
        _ = (&mut send_task) => recv_task.abort(),
        _ = (&mut recv_task) => send_task.abort(),
    }

    debug!(%world_id, "WebSocket client disconnected");
}
