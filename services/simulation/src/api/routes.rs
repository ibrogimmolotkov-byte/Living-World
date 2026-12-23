use axum::http::header::{ACCEPT, CONTENT_TYPE};
use axum::http::{HeaderValue, Method};
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::api::{auth, clock, player, websocket, world};
use crate::simulation::engine::SimulationEngine;

pub fn build_router(engine: SimulationEngine) -> Router {
    let auth_routes = Router::new()
        .route("/auth/login", post(auth::login_handler))
        .route("/auth/me", get(auth::me_handler))
        .route("/auth/logout", post(auth::logout_handler));

    let protected_routes = Router::new()
        .route(
            "/worlds",
            get(world::list_worlds_handler).post(world::create_world_handler),
        )
        .route("/worlds/:worldId", get(world::get_world_handler))
        .route(
            "/worlds/:worldId/state",
            get(world::get_world_state_handler),
        )
        .route("/worlds/:worldId/npcs", get(world::get_world_npcs_handler))
        .route(
            "/worlds/:worldId/events",
            post(world::trigger_world_event_handler),
        )
        .route("/worlds/:worldId/map", get(world::get_world_map_handler))
        .route("/worlds/:worldId/clock", post(clock::update_clock_handler))
        .route(
            "/worlds/:worldId/player/move",
            post(player::move_player_handler),
        )
        .route("/worlds/:worldId/save", post(world::save_world_handler))
        .route("/worlds/:worldId/stream", get(websocket::ws_stream_handler))
        .layer(middleware::from_fn_with_state(
            engine.clone(),
            auth::session_and_csrf_guard,
        ));

    let api_routes = auth_routes.merge(protected_routes);

    // Explicit allowlisted origins only (no wildcard "*" when cookies/credentials are enabled)
    let origins: Vec<HeaderValue> = engine
        .config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_credentials(true)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([CONTENT_TYPE, ACCEPT]);

    let mut router = Router::new()
        .route("/health", get(world::health_handler))
        .nest("/api/v1", api_routes)
        .with_state(engine.clone())
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    if let Some(static_dir) = &engine.config.static_dir {
        let index_path = format!("{}/index.html", static_dir.trim_end_matches('/'));
        let serve = ServeDir::new(static_dir).fallback(ServeFile::new(index_path));
        router = router.fallback_service(serve);
    }

    router
}
