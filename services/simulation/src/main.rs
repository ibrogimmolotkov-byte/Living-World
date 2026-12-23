use living_world_simulation::api::routes::build_router;
use living_world_simulation::config::AppConfig;
use living_world_simulation::persistence::database::{connect_pool, run_migrations};
use living_world_simulation::simulation::engine::SimulationEngine;
use std::net::SocketAddr;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,living_world_simulation=debug")),
        )
        .init();

    let config = AppConfig::from_env().map_err(|err| {
        error!(error = %err, "Invalid security configuration; refusing to start");
        err
    })?;
    info!(
        host = %config.host,
        port = config.port,
        env = ?config.app_env,
        cookie_secure = config.cookie_secure,
        "Starting LIVING WORLD simulation server"
    );

    let pool = connect_pool(&config.database_url).await.map_err(|err| {
        error!(error = %err, "Failed to connect to PostgreSQL");
        err
    })?;

    run_migrations(&pool).await.map_err(|err| {
        error!(error = %err, "Failed to apply PostgreSQL migrations");
        err
    })?;
    info!("PostgreSQL connected and migrations applied");

    let engine = SimulationEngine::try_new(pool, config.clone()).map_err(|err| {
        error!(error = %err, "Failed to initialize persistent memory WAL; refusing to start");
        err
    })?;
    let _sim_handle = engine.spawn_background_tasks();

    let app = build_router(engine);
    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!(%addr, "LIVING WORLD API listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
