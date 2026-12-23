use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::time::Duration;
use thiserror::Error;

const MIGRATION_001_SQL: &str = include_str!("../../../../migrations/001_initial_world.sql");
const MIGRATION_002_SQL: &str = include_str!("../../../../migrations/002_session_isolation.sql");
const MIGRATION_003_SQL: &str = include_str!("../../../../migrations/003_stage2_living_world.sql");
const MIGRATION_004_SQL: &str = include_str!("../../../../migrations/004_stage2_integrity.sql");
const MIGRATION_005_SQL: &str = include_str!("../../../../migrations/005_stage2_1_deep_npc.sql");
const MIGRATION_006_SQL: &str =
    include_str!("../../../../migrations/006_stage2_2_social_system.sql");
const MIGRATION_007_SQL: &str =
    include_str!("../../../../migrations/007_stage2_3_autonomous_daily_life.sql");
const MIGRATION_008_SQL: &str =
    include_str!("../../../../migrations/008_stage2_3_2_daily_plans.sql");
const MIGRATION_009_SQL: &str =
    include_str!("../../../../migrations/009_stage2_3_3_plan_adaptations.sql");
const MIGRATION_010_SQL: &str =
    include_str!("../../../../migrations/010_stage2_3_4_leisure_style.sql");
const MIGRATION_ADVISORY_LOCK_KEY: i64 = 7_421_901_337;

const MIGRATIONS: &[(i32, &str)] = &[
    (1, MIGRATION_001_SQL),
    (2, MIGRATION_002_SQL),
    (3, MIGRATION_003_SQL),
    (4, MIGRATION_004_SQL),
    (5, MIGRATION_005_SQL),
    (6, MIGRATION_006_SQL),
    (7, MIGRATION_007_SQL),
    (8, MIGRATION_008_SQL),
    (9, MIGRATION_009_SQL),
    (10, MIGRATION_010_SQL),
];

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("Database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("World not found: {0}")]
    NotFound(uuid::Uuid),
    #[error(
        "Revision conflict: expected revision {expected}, but database is at revision {actual}"
    )]
    RevisionConflict { expected: i64, actual: i64 },
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

pub async fn connect_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
}

pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(MIGRATION_ADVISORY_LOCK_KEY)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(&mut *tx)
    .await?;

    for &(version, sql) in MIGRATIONS {
        let already_applied: Option<i32> =
            sqlx::query_scalar("SELECT version FROM schema_migrations WHERE version = $1")
                .bind(version)
                .fetch_optional(&mut *tx)
                .await?;

        if already_applied.is_none() {
            sqlx::raw_sql(sql).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO schema_migrations (version) VALUES ($1)")
                .bind(version)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

pub async fn check_health(pool: &PgPool) -> bool {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .is_ok()
}
