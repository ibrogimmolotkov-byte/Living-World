pub mod auth;
pub mod clock;
pub mod player;
pub mod routes;
pub mod websocket;
pub mod world;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

use crate::simulation::engine::EngineError;

pub struct ApiError(pub EngineError);

impl From<EngineError> for ApiError {
    fn from(err: EngineError) -> Self {
        Self(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            EngineError::WorldNotFound(_) => (StatusCode::NOT_FOUND, "WORLD_NOT_FOUND"),
            EngineError::Forbidden(_) => (StatusCode::FORBIDDEN, "WORLD_ACCESS_DENIED"),
            EngineError::Clock(_) => (StatusCode::BAD_REQUEST, "INVALID_CLOCK"),
            EngineError::InvalidTarget { .. } => (StatusCode::BAD_REQUEST, "INVALID_TARGET"),
            EngineError::RevisionConflict { .. } => (StatusCode::CONFLICT, "REVISION_CONFLICT"),
            EngineError::Persistence(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, "DATABASE_UNAVAILABLE")
            }
        };

        let body = Json(json!({
            "error": {
                "code": code,
                "message": self.0.to_string(),
            }
        }));

        (status, body).into_response()
    }
}
