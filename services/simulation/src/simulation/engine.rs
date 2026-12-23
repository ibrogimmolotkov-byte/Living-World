use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::{Mutex, RwLock};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::api::auth::LoginRateLimiter;
use crate::config::AppConfig;
use crate::domain::clock::{ClockError, SimulationClock, WorldClock};
use crate::domain::events::WorldStreamEvent;
use crate::domain::map::WorldMap;
use crate::domain::npc::{NpcAgent, NpcState};
use crate::domain::personality::mark_personality_history_persisted;
use crate::domain::player::{GridCoord, MovementState, PlayerState};
use crate::domain::social::WorldSocialState;
use crate::domain::world::{SaveResult, WorldMetadata, WorldStateView};
use crate::persistence::database::PersistenceError;
use crate::persistence::memory_wal::{MemoryRetrySpool, WalError, WalWriteReport};
use crate::persistence::save_repository::SaveRepository;
use crate::persistence::world_repository::WorldRepository;
use crate::realtime::broadcaster::WorldBroadcaster;
use crate::simulation::decision_engine::WorldEventKind;
use crate::simulation::movement::find_path;
use crate::simulation::npc_scheduler::{
    create_initial_npcs, hydrate_npcs_from_states_with_daily_life,
};
use crate::simulation::tick::execute_tick_full;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("World not found: {0}")]
    WorldNotFound(Uuid),
    #[error("Access denied to world {0}")]
    Forbidden(Uuid),
    #[error("Clock error: {0}")]
    Clock(#[from] ClockError),
    #[error("Invalid target ({x}, {y}): {reason}")]
    InvalidTarget { x: u32, y: u32, reason: String },
    #[error("Revision conflict: expected {expected}, actual {actual}")]
    RevisionConflict { expected: i64, actual: i64 },
    #[error("Database unavailable or error: {0}")]
    Persistence(String),
}

impl From<PersistenceError> for EngineError {
    fn from(err: PersistenceError) -> Self {
        match err {
            PersistenceError::NotFound(id) => EngineError::WorldNotFound(id),
            PersistenceError::RevisionConflict { expected, actual } => {
                EngineError::RevisionConflict { expected, actual }
            }
            other => EngineError::Persistence(other.to_string()),
        }
    }
}

pub struct WorldRuntime {
    pub metadata: WorldMetadata,
    pub owner_session_id: Option<String>,
    pub map: WorldMap,
    pub clock: SimulationClock,
    pub player: PlayerState,
    pub npcs: Vec<NpcAgent>,
    pub social_state: WorldSocialState,
    pub active_event: WorldEventKind,
    pub active_event_remaining_secs: f64,
    pub revision: i64,
    pub last_saved_at: Option<DateTime<Utc>>,
    pub dirty: bool,
    /// Monotonic counter incremented on every in-memory simulation/player/clock mutation.
    /// Prevents a finishing save from clearing `dirty` when newer mutations happened mid-write.
    pub mutation_generation: u64,
    /// Serializes snapshot writes per world so an older snapshot cannot overwrite a newer one.
    save_lock: Arc<Mutex<()>>,
    pub tick_counter: u64,
}

impl WorldRuntime {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.mutation_generation = self.mutation_generation.wrapping_add(1);
    }

    pub fn to_state_view(&self) -> WorldStateView {
        WorldStateView {
            world_id: self.metadata.id,
            clock: self.clock.to_view(),
            player: self.player.clone(),
            npcs: self.npcs.iter().map(|n| n.state.clone()).collect(),
            revision: self.revision,
            last_saved_at: self.last_saved_at,
        }
    }

    pub fn build_snapshot_json(&self) -> serde_json::Value {
        json!({
            "mapWidth": self.map.width,
            "mapHeight": self.map.height,
            "clock": self.clock.to_view(),
            "player": self.player,
            "npcs": self.npcs.iter().map(|n| &n.state).collect::<Vec<_>>(),
            "socialGroups": &self.social_state.groups,
            "rumors": &self.social_state.rumors,
            "socialEvents": &self.social_state.social_events,
        })
    }

    pub fn ensure_owner(&self, session_id: &str) -> Result<(), EngineError> {
        if self.owner_session_id.as_deref() == Some(session_id) {
            Ok(())
        } else {
            Err(EngineError::Forbidden(self.metadata.id))
        }
    }
}

#[derive(Clone)]
pub struct SimulationEngine {
    pub pool: PgPool,
    pub config: AppConfig,
    pub broadcaster: WorldBroadcaster,
    pub login_limiter: LoginRateLimiter,
    pub memory_wal: MemoryRetrySpool,
    worlds: Arc<RwLock<HashMap<Uuid, Arc<RwLock<WorldRuntime>>>>>,
}

impl SimulationEngine {
    /// Fallible production-safe constructor: resolves `MEMORY_WAL_PATH` from `config` (or env in
    /// development) and NEVER silently falls back to `std::env::temp_dir()` on error or in production.
    pub fn try_new(pool: PgPool, config: AppConfig) -> Result<Self, String> {
        Self::try_with_login_limiter(pool, config, LoginRateLimiter::default())
    }

    pub fn try_with_login_limiter(
        pool: PgPool,
        config: AppConfig,
        login_limiter: LoginRateLimiter,
    ) -> Result<Self, String> {
        let configured_path = config.memory_wal_path.clone().or_else(|| {
            std::env::var("MEMORY_WAL_PATH")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        });

        let wal_path = match configured_path {
            Some(path) => {
                if config.app_env.is_production() && crate::config::is_temporary_wal_path(&path) {
                    return Err(format!(
                        "Refusing to start in production with temporary MEMORY_WAL_PATH: {}",
                        path.display()
                    ));
                }
                path
            }
            None if config.app_env.is_production() => {
                return Err(
                    "MEMORY_WAL_PATH must be configured to a persistent path in production"
                        .to_string(),
                );
            }
            None => std::env::temp_dir().join(format!(
                "living_world_dev_wal_{}.jsonl",
                Uuid::new_v4().simple()
            )),
        };

        Self::try_with_login_limiter_and_wal(pool, config, login_limiter, wal_path)
    }

    pub fn try_with_memory_wal_path(
        pool: PgPool,
        config: AppConfig,
        wal_path: impl Into<PathBuf>,
    ) -> Result<Self, String> {
        Self::try_with_login_limiter_and_wal(pool, config, LoginRateLimiter::default(), wal_path)
    }

    /// Opens the configured WAL path strictly without any silent fallback to a temporary file.
    pub fn try_with_login_limiter_and_wal(
        pool: PgPool,
        config: AppConfig,
        login_limiter: LoginRateLimiter,
        wal_path: impl Into<PathBuf>,
    ) -> Result<Self, String> {
        let path = wal_path.into();
        if config.app_env.is_production() && crate::config::is_temporary_wal_path(&path) {
            return Err(format!(
                "Refusing to open temporary memory WAL path in production: {}",
                path.display()
            ));
        }
        let memory_wal = MemoryRetrySpool::open(&path).map_err(|err| {
            format!(
                "Failed to open configured memory WAL at {} (silent fallback to temp storage is prohibited): {err}",
                path.display()
            )
        })?;
        Ok(Self {
            pool,
            config,
            broadcaster: WorldBroadcaster::new(),
            login_limiter,
            memory_wal,
            worlds: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn new(pool: PgPool, config: AppConfig) -> Self {
        Self::try_new(pool, config).expect("SimulationEngine initialization failed")
    }

    pub fn with_login_limiter(
        pool: PgPool,
        config: AppConfig,
        login_limiter: LoginRateLimiter,
    ) -> Self {
        Self::try_with_login_limiter(pool, config, login_limiter)
            .expect("SimulationEngine initialization failed")
    }

    pub fn with_memory_wal_path(
        pool: PgPool,
        config: AppConfig,
        wal_path: impl Into<PathBuf>,
    ) -> Self {
        Self::try_with_memory_wal_path(pool, config, wal_path)
            .expect("SimulationEngine WAL initialization failed")
    }

    pub fn with_memory_wal(pool: PgPool, config: AppConfig, memory_wal: MemoryRetrySpool) -> Self {
        Self {
            pool,
            config,
            broadcaster: WorldBroadcaster::new(),
            login_limiter: LoginRateLimiter::default(),
            memory_wal,
            worlds: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Explicitly spools overflow entries to durable WAL, surfacing `Err(WalError)` on I/O or capacity
    /// failure, preserving all uncommitted entries in `wal_retry_outbox`, marking the world dirty,
    /// and incrementing `wal_write_failures` so entries are never silently lost.
    pub async fn spool_overflow_to_wal(
        &self,
        world_id: Uuid,
        entries: &[(Uuid, crate::domain::memory::MemoryEntry)],
    ) -> Result<WalWriteReport, WalError> {
        let records: Vec<(Uuid, Uuid, crate::domain::memory::MemoryEntry)> = entries
            .iter()
            .map(|(nid, e)| (world_id, *nid, e.clone()))
            .collect();
        match self.memory_wal.record_entries(&records) {
            Ok(report) => Ok(report),
            Err(err) => {
                let to_preserve: Vec<(Uuid, crate::domain::memory::MemoryEntry)> = match &err {
                    WalError::Io { failed_entries, .. } => failed_entries
                        .iter()
                        .map(|(_, nid, e)| (*nid, e.clone()))
                        .collect(),
                    WalError::CapacityFull { rejected, .. } => rejected
                        .iter()
                        .map(|(_, nid, e)| (*nid, e.clone()))
                        .collect(),
                };
                if let Ok(arc) = self.get_or_load_world(world_id).await {
                    let mut rt = arc.write().await;
                    rt.social_state.buffer_wal_retry_entries(to_preserve);
                    rt.social_state.wal_write_failures =
                        rt.social_state.wal_write_failures.saturating_add(1);
                    rt.mark_dirty();
                }
                Err(err)
            }
        }
    }

    /// Background WAL spool helper executed off the tick thread. Preserves all entries in
    /// `rt.social_state.wal_retry_outbox` on BOTH `WalError` (I/O or capacity) AND `JoinError`
    /// (task panic or cancellation) so zero overflow memories can be lost.
    pub async fn flush_overflow_to_wal_background(
        &self,
        world_id: Uuid,
        world_arc: Arc<RwLock<WorldRuntime>>,
        entries: Vec<(Uuid, crate::domain::memory::MemoryEntry)>,
    ) {
        if entries.is_empty() {
            return;
        }
        let wal = self.memory_wal.clone();
        let backup_entries = entries.clone();
        let records: Vec<(Uuid, Uuid, crate::domain::memory::MemoryEntry)> = entries
            .into_iter()
            .map(|(npc_id, entry)| (world_id, npc_id, entry))
            .collect();
        let res = tokio::task::spawn_blocking(move || wal.record_entries(&records)).await;
        match res {
            Ok(Ok(_)) => {}
            Ok(Err(err)) => {
                let to_preserve: Vec<(Uuid, crate::domain::memory::MemoryEntry)> = match err {
                    WalError::Io {
                        stage,
                        message,
                        failed_entries,
                    } => {
                        error!(%world_id, ?stage, error = %message, count = failed_entries.len(), "Background WAL write failed; re-buffering entries in wal_retry_outbox");
                        failed_entries
                            .into_iter()
                            .map(|(_, nid, e)| (nid, e))
                            .collect()
                    }
                    WalError::CapacityFull {
                        limit, rejected, ..
                    } => {
                        error!(%world_id, limit, count = rejected.len(), "Background WAL capacity full; re-buffering entries in wal_retry_outbox");
                        rejected.into_iter().map(|(_, nid, e)| (nid, e)).collect()
                    }
                };
                let mut rt = world_arc.write().await;
                rt.social_state.buffer_wal_retry_entries(to_preserve);
                rt.social_state.wal_write_failures =
                    rt.social_state.wal_write_failures.saturating_add(1);
                rt.mark_dirty();
            }
            Err(join_err) => {
                error!(%world_id, error = %join_err, count = backup_entries.len(), "Background WAL task returned JoinError; re-buffering all entries in wal_retry_outbox");
                let mut rt = world_arc.write().await;
                rt.social_state.buffer_wal_retry_entries(backup_entries);
                rt.social_state.wal_write_failures =
                    rt.social_state.wal_write_failures.saturating_add(1);
                rt.social_state.wal_join_errors = rt.social_state.wal_join_errors.saturating_add(1);
                rt.mark_dirty();
            }
        }
    }

    pub fn with_login_limiter_and_wal(
        pool: PgPool,
        config: AppConfig,
        login_limiter: LoginRateLimiter,
        wal_path: impl Into<PathBuf>,
    ) -> Self {
        Self::try_with_login_limiter_and_wal(pool, config, login_limiter, wal_path)
            .expect("SimulationEngine WAL initialization failed")
    }

    /// Spawns background simulation tick loop (10Hz) and periodic auto-save task.
    pub fn spawn_background_tasks(&self) -> tokio::task::JoinHandle<()> {
        let engine = self.clone();
        tokio::spawn(async move {
            let mut tick_interval = tokio::time::interval(Duration::from_millis(100));
            tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            let autosave_secs = engine.config.autosave_interval_seconds;
            let autosave_in_flight = Arc::new(AtomicBool::new(false));
            let mut last_tick = Instant::now();
            let mut last_autosave = Instant::now();

            loop {
                tick_interval.tick().await;
                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f64().min(0.5);
                last_tick = now;

                engine.step_all_worlds(dt).await;

                // Run autosave asynchronously off the 10Hz tick loop so DB latency never stalls simulation.
                if now.duration_since(last_autosave) >= Duration::from_secs(autosave_secs)
                    && autosave_in_flight
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    last_autosave = now;
                    let save_engine = engine.clone();
                    let flag = autosave_in_flight.clone();
                    tokio::spawn(async move {
                        save_engine.autosave_dirty_worlds().await;
                        flag.store(false, Ordering::Release);
                    });
                }
            }
        })
    }

    pub async fn step_all_worlds(&self, real_delta_seconds: f64) {
        let world_arcs: Vec<(Uuid, Arc<RwLock<WorldRuntime>>)> = {
            let guard = self.worlds.read().await;
            guard.iter().map(|(id, w)| (*id, w.clone())).collect()
        };

        for (world_id, world_arc) in world_arcs {
            let event_opt = {
                let mut rt_guard = world_arc.write().await;
                let rt = &mut *rt_guard;
                rt.tick_counter += 1;
                if rt.active_event != WorldEventKind::Calm && !rt.clock.is_paused() {
                    rt.active_event_remaining_secs =
                        (rt.active_event_remaining_secs - real_delta_seconds).max(0.0);
                    if rt.active_event_remaining_secs <= 0.0 {
                        rt.active_event = WorldEventKind::Calm;
                    }
                }
                let tick_counter = rt.tick_counter;
                let active_event = rt.active_event;
                let outcome = execute_tick_full(
                    &mut rt.clock,
                    &rt.map,
                    &mut rt.player,
                    &mut rt.npcs,
                    &mut rt.social_state,
                    real_delta_seconds,
                    tick_counter,
                    active_event,
                );

                let mut overflow_to_spool = outcome.overflow_memories;
                while let Some(requeued) = rt.social_state.wal_retry_outbox.pop_front() {
                    if !overflow_to_spool.iter().any(|(_, e)| e.id == requeued.1.id) {
                        overflow_to_spool.push(requeued);
                    }
                }
                if outcome.retried_memory_count > 0 || !overflow_to_spool.is_empty() {
                    rt.mark_dirty();
                }

                let ev_opt = if outcome.clock_changed
                    || outcome.player_changed
                    || !outcome.changed_npcs.is_empty()
                {
                    rt.mark_dirty();
                    Some(WorldStreamEvent::WorldDelta {
                        world_id,
                        clock: rt.clock.to_view(),
                        player: if outcome.player_changed {
                            Some(rt.player.clone())
                        } else {
                            None
                        },
                        npcs: outcome.changed_npcs,
                        revision: rt.revision,
                    })
                } else {
                    None
                };
                (ev_opt, overflow_to_spool)
            };

            let (ev_opt, overflow_to_spool) = event_opt;
            if !overflow_to_spool.is_empty() {
                let engine_for_wal = self.clone();
                let world_arc_for_wal = world_arc.clone();
                tokio::spawn(async move {
                    engine_for_wal
                        .flush_overflow_to_wal_background(
                            world_id,
                            world_arc_for_wal,
                            overflow_to_spool,
                        )
                        .await;
                });
            }

            if let Some(ev) = ev_opt {
                self.broadcaster.publish(world_id, ev).await;
            }
        }
    }

    pub async fn autosave_dirty_worlds(&self) {
        let world_ids: Vec<Uuid> = {
            let guard = self.worlds.read().await;
            guard.keys().copied().collect()
        };

        for world_id in world_ids {
            let dirty_rev = {
                let guard = self.worlds.read().await;
                if let Some(w) = guard.get(&world_id) {
                    let rt = w.read().await;
                    if rt.dirty {
                        Some(rt.revision)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(expected_rev) = dirty_rev {
                match self.save_world_internal(world_id, Some(expected_rev)).await {
                    Ok(res) => {
                        info!(%world_id, revision = res.revision, "Auto-saved world snapshot");
                    }
                    Err(err) => {
                        warn!(%world_id, error = %err, "Auto-save failed (will retry next cycle)");
                    }
                }
            }
        }
    }

    pub async fn create_world(
        &self,
        owner_session_id: &str,
        name: Option<String>,
        player_name: Option<String>,
        start_date: Option<String>,
        map_width: Option<u32>,
        map_height: Option<u32>,
    ) -> Result<WorldMetadata, EngineError> {
        let world_id = Uuid::new_v4();
        let now = Utc::now();
        let width = map_width
            .unwrap_or(self.config.default_map_width)
            .clamp(24, crate::domain::expanded_map::DEFAULT_SIZE);
        let height = map_height
            .unwrap_or(self.config.default_map_height)
            .clamp(24, crate::domain::expanded_map::DEFAULT_SIZE);
        let start_iso = start_date.unwrap_or_else(|| self.config.default_start_date.clone());

        let clock = SimulationClock::from_iso(
            &start_iso,
            1,
            false,
            self.config.base_game_minutes_per_real_second,
        )?;

        let map = WorldMap::generate_shiganshina(world_id, width, height);
        let spawn = map.nearest_walkable(GridCoord {
            x: map.width / 2,
            y: map.height / 2 + 3,
        });
        let player = PlayerState::new(
            world_id,
            player_name.unwrap_or_else(|| "Traveler".to_string()),
            spawn.x as f32,
            spawn.y as f32,
        );
        let npcs = create_initial_npcs(&map);

        let metadata = WorldMetadata {
            id: world_id,
            name: name.unwrap_or_else(|| "Shiganshina District — Pre-Fall".to_string()),
            universe: "Attack on Titan".to_string(),
            location: "Shiganshina District".to_string(),
            start_date: start_iso.clone(),
            map_width: map.width,
            map_height: map.height,
            created_at: now,
            updated_at: now,
        };

        let mut runtime = WorldRuntime {
            metadata: metadata.clone(),
            owner_session_id: Some(owner_session_id.to_string()),
            map,
            clock,
            player: player.clone(),
            npcs,
            social_state: WorldSocialState::default(),
            active_event: WorldEventKind::Calm,
            active_event_remaining_secs: 0.0,
            revision: 1,
            last_saved_at: Some(now),
            dirty: false,
            mutation_generation: 0,
            save_lock: Arc::new(Mutex::new(())),
            tick_counter: 0,
        };
        let snapshot_json = runtime.build_snapshot_json();

        let (_snap_id, rev, saved_at) = WorldRepository::create_world_transactional(
            &self.pool,
            &metadata,
            owner_session_id,
            &runtime.clock.iso_string(),
            runtime.clock.speed(),
            runtime.clock.is_paused(),
            &player,
            &runtime.npcs,
            &snapshot_json,
        )
        .await?;

        runtime.revision = rev;
        runtime.last_saved_at = Some(saved_at);
        for agent in &mut runtime.npcs {
            agent.memory.mark_all_persisted();
            agent.autobiography.mark_all_persisted();
            for rec in &mut agent.personality_history {
                rec.persisted = true;
            }
            agent.dirty.clear();
        }

        let mut guard = self.worlds.write().await;
        guard.insert(world_id, Arc::new(RwLock::new(runtime)));

        Ok(metadata)
    }

    pub async fn list_worlds(
        &self,
        owner_session_id: &str,
    ) -> Result<Vec<WorldMetadata>, EngineError> {
        let list = WorldRepository::list_recent_worlds_for_owner(
            &self.pool,
            owner_session_id,
            if self.config.default_map_width > 128 {
                crate::domain::expanded_map::LEGACY_SIZE
            } else {
                self.config.default_map_width
            },
            if self.config.default_map_height > 128 {
                crate::domain::expanded_map::LEGACY_SIZE
            } else {
                self.config.default_map_height
            },
        )
        .await?;
        Ok(list)
    }

    /// Gets a world runtime from memory, or restores it transparently from PostgreSQL.
    pub async fn get_or_load_world(
        &self,
        world_id: Uuid,
    ) -> Result<Arc<RwLock<WorldRuntime>>, EngineError> {
        {
            let guard = self.worlds.read().await;
            if let Some(arc) = guard.get(&world_id) {
                return Ok(arc.clone());
            }
        }

        let loaded = WorldRepository::load_world_full(
            &self.pool,
            world_id,
            if self.config.default_map_width > 128 {
                crate::domain::expanded_map::LEGACY_SIZE
            } else {
                self.config.default_map_width
            },
            if self.config.default_map_height > 128 {
                crate::domain::expanded_map::LEGACY_SIZE
            } else {
                self.config.default_map_height
            },
        )
        .await?;

        let clock = SimulationClock::from_iso(
            &loaded.world_time,
            loaded.clock_speed,
            loaded.paused,
            self.config.base_game_minutes_per_real_second,
        )?;
        let map = WorldMap::generate_shiganshina(
            world_id,
            loaded.metadata.map_width,
            loaded.metadata.map_height,
        );
        let mut npcs = hydrate_npcs_from_states_with_daily_life(
            &map,
            loaded.npcs,
            loaded.npc_schedules,
            loaded.npc_work_profiles,
            loaded.npc_daily_plans,
        );
        let mut social_state = loaded.social_state;
        let mut opinions_map = loaded.npc_personal_opinions;

        // Replay durable local memory WAL entries for this world (crash/restart recovery)
        let wal_entries = self.memory_wal.entries_for_world(world_id);
        let mut already_committed_wal_ids = Vec::new();
        let mut restored_uncommitted = false;

        for (npc_id, entry) in wal_entries {
            if let Some(agent) = npcs.iter_mut().find(|n| n.state.id == npc_id) {
                if agent.memory.contains_id(entry.id) {
                    already_committed_wal_ids.push(entry.id);
                } else {
                    match agent.memory.retry_push_long_term(entry) {
                        Ok(_) => {
                            agent.mark_memories_dirty();
                            restored_uncommitted = true;
                        }
                        Err(err) => {
                            if let Err(full_err) =
                                social_state.enqueue_memory_retry(npc_id, *err.entry)
                            {
                                warn!(
                                    %world_id,
                                    npc_id = %full_err.npc_id,
                                    entry_id = %full_err.entry.id,
                                    "Local retry queue full on restart replay; record remains safely in durable WAL"
                                );
                            }
                            agent.mark_memories_dirty();
                            restored_uncommitted = true;
                        }
                    }
                }
            }
        }
        if !already_committed_wal_ids.is_empty() {
            if let Err(err) = self
                .memory_wal
                .mark_committed_ids(world_id, &already_committed_wal_ids)
            {
                warn!(%world_id, error = %err, "Failed to prune already-committed WAL IDs on load");
            }
        }

        for agent in &mut npcs {
            if let Some(ops) = opinions_map.remove(&agent.state.id) {
                agent.personal_opinions = ops;
            }
            let groups = social_state.memberships_for_npc(agent.state.id);
            agent.sync_public_views_with_groups(groups);
        }

        let runtime = WorldRuntime {
            metadata: loaded.metadata,
            owner_session_id: loaded.owner_session_id,
            map,
            clock,
            player: loaded.player,
            npcs,
            social_state,
            active_event: WorldEventKind::Calm,
            active_event_remaining_secs: 0.0,
            revision: loaded.revision,
            last_saved_at: Some(loaded.last_saved_at),
            dirty: restored_uncommitted,
            mutation_generation: 0,
            save_lock: Arc::new(Mutex::new(())),
            tick_counter: 0,
        };

        let arc = Arc::new(RwLock::new(runtime));
        let mut guard = self.worlds.write().await;
        Ok(guard.entry(world_id).or_insert_with(|| arc.clone()).clone())
    }

    pub async fn verify_world_owner(
        &self,
        world_id: Uuid,
        session_id: &str,
    ) -> Result<Arc<RwLock<WorldRuntime>>, EngineError> {
        let arc = self.get_or_load_world(world_id).await?;
        {
            let rt = arc.read().await;
            rt.ensure_owner(session_id)?;
        }
        Ok(arc)
    }

    /// Evicts a world from in-memory cache (used by tests to verify full DB reload).
    pub async fn evict_from_cache(&self, world_id: Uuid) {
        let mut guard = self.worlds.write().await;
        guard.remove(&world_id);
    }

    pub async fn get_world_metadata(
        &self,
        world_id: Uuid,
        session_id: &str,
    ) -> Result<WorldMetadata, EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let rt = arc.read().await;
        Ok(rt.metadata.clone())
    }

    pub async fn get_world_state(
        &self,
        world_id: Uuid,
        session_id: &str,
    ) -> Result<WorldStateView, EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let rt = arc.read().await;
        Ok(rt.to_state_view())
    }

    pub async fn get_world_npcs(
        &self,
        world_id: Uuid,
        session_id: &str,
    ) -> Result<Vec<NpcState>, EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let rt = arc.read().await;
        Ok(rt.npcs.iter().map(|n| n.state.clone()).collect())
    }

    pub async fn trigger_world_event(
        &self,
        world_id: Uuid,
        session_id: &str,
        event: WorldEventKind,
        duration_seconds: f64,
    ) -> Result<WorldEventKind, EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let mut rt = arc.write().await;
        rt.active_event = event;
        rt.active_event_remaining_secs = duration_seconds.clamp(5.0, 300.0);
        rt.mark_dirty();
        Ok(rt.active_event)
    }

    pub async fn get_world_map(
        &self,
        world_id: Uuid,
        session_id: &str,
    ) -> Result<WorldMap, EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let rt = arc.read().await;
        Ok(rt.map.clone())
    }

    pub async fn update_clock(
        &self,
        world_id: Uuid,
        session_id: &str,
        speed: u8,
    ) -> Result<(WorldClock, i64), EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let (clock_view, rev, should_save) = {
            let mut rt = arc.write().await;
            rt.clock.set_speed(speed)?;
            rt.mark_dirty();
            (rt.clock.to_view(), rt.revision, speed == 0)
        };

        self.broadcaster
            .publish(
                world_id,
                WorldStreamEvent::ClockUpdated {
                    world_id,
                    clock: clock_view.clone(),
                    revision: rev,
                },
            )
            .await;

        let final_rev = if should_save {
            match self.save_world_internal(world_id, Some(rev)).await {
                Ok(saved) => saved.revision,
                Err(err) => {
                    error!(%world_id, error = %err, "Failed to auto-save on pause");
                    rev
                }
            }
        } else {
            rev
        };

        Ok((clock_view, final_rev))
    }

    pub async fn move_player(
        &self,
        world_id: Uuid,
        session_id: &str,
        target: GridCoord,
    ) -> Result<(PlayerState, Vec<GridCoord>, i64), EngineError> {
        let arc = self.verify_world_owner(world_id, session_id).await?;
        let (player_state, path, rev) = {
            let mut rt = arc.write().await;

            if !rt.map.in_bounds(target.x, target.y) {
                return Err(EngineError::InvalidTarget {
                    x: target.x,
                    y: target.y,
                    reason: "Target is outside map bounds".to_string(),
                });
            }
            if !rt.map.is_walkable(target.x, target.y) {
                return Err(EngineError::InvalidTarget {
                    x: target.x,
                    y: target.y,
                    reason: "Target tile is blocked by an obstacle or wall".to_string(),
                });
            }

            let start = rt.player.current_tile();
            let path =
                find_path(&rt.map, start, target).ok_or_else(|| EngineError::InvalidTarget {
                    x: target.x,
                    y: target.y,
                    reason: "No walkable route to destination".to_string(),
                })?;

            rt.player.path = path.clone();
            rt.player.movement_state = if path.is_empty() || (path.len() == 1 && path[0] == start) {
                MovementState::Idle
            } else {
                MovementState::Walking
            };
            rt.mark_dirty();

            (rt.player.clone(), path, rt.revision)
        };

        self.broadcaster
            .publish(
                world_id,
                WorldStreamEvent::PlayerMoved {
                    world_id,
                    player: player_state.clone(),
                    revision: rev,
                },
            )
            .await;

        Ok((player_state, path, rev))
    }

    pub async fn save_world(
        &self,
        world_id: Uuid,
        session_id: &str,
        expected_revision: Option<i64>,
    ) -> Result<SaveResult, EngineError> {
        self.verify_world_owner(world_id, session_id).await?;
        self.save_world_internal(world_id, expected_revision).await
    }

    async fn save_world_internal(
        &self,
        world_id: Uuid,
        expected_revision: Option<i64>,
    ) -> Result<SaveResult, EngineError> {
        let arc = self.get_or_load_world(world_id).await?;
        // Serialize concurrent saves for the same world so older snapshots never overwrite newer ones.
        let save_lock = {
            let rt = arc.read().await;
            rt.save_lock.clone()
        };
        let _save_guard = save_lock.lock().await;

        // Capture exact snapshot + per-NPC mutation_generation and exact pending IDs
        // so concurrent mutations during the PostgreSQL transaction are NEVER lost.
        let (
            captured_gen,
            world_time,
            clock_speed,
            paused,
            player,
            npcs,
            social_state_snapshot,
            snapshot_json,
            captured_npc_meta,
            captured_social_ids,
        ) = {
            let rt = arc.read().await;
            type CapturedNpcSaveMeta = (Uuid, u64, Vec<Uuid>, Vec<Uuid>, Vec<Uuid>, Vec<Uuid>);
            let npc_meta: Vec<CapturedNpcSaveMeta> = rt
                .npcs
                .iter()
                .map(|n| {
                    let pending_mem_ids = n
                        .memory
                        .pending_long_term()
                        .into_iter()
                        .map(|m| m.id)
                        .collect();
                    let pending_hist_ids = n
                        .personality_history
                        .iter()
                        .filter(|r| !r.persisted)
                        .map(|r| r.id)
                        .collect();
                    let pending_autobio_ids = n
                        .autobiography
                        .pending()
                        .into_iter()
                        .map(|e| e.id)
                        .collect();
                    let pending_info_ids = n
                        .knowledge
                        .pending_unpersisted()
                        .into_iter()
                        .map(|i| i.id)
                        .collect();
                    (
                        n.state.id,
                        n.mutation_generation,
                        pending_mem_ids,
                        pending_hist_ids,
                        pending_autobio_ids,
                        pending_info_ids,
                    )
                })
                .collect();

            let interaction_ids: Vec<Uuid> = rt
                .social_state
                .recent_interactions
                .iter()
                .filter(|r| !r.persisted)
                .map(|r| r.id)
                .collect();
            let social_event_ids: Vec<Uuid> = rt
                .social_state
                .social_events
                .iter()
                .filter(|e| !e.persisted)
                .map(|e| e.id)
                .collect();
            let rumor_ids: Vec<Uuid> = rt
                .social_state
                .rumors
                .iter()
                .filter(|r| !r.persisted)
                .map(|r| r.id)
                .collect();
            let tx_ids: Vec<Uuid> = rt
                .social_state
                .rumors
                .iter()
                .flat_map(|r| {
                    r.transmissions
                        .iter()
                        .filter(|t| !t.persisted)
                        .map(|t| t.id)
                })
                .collect();
            let group_ids: Vec<Uuid> = rt
                .social_state
                .groups
                .iter()
                .filter(|g| g.dirty)
                .map(|g| g.id)
                .collect();
            let group_event_ids: Vec<Uuid> = rt
                .social_state
                .groups
                .iter()
                .flat_map(|g| g.history.iter().filter(|h| !h.persisted).map(|h| h.id))
                .collect();

            (
                rt.mutation_generation,
                rt.clock.iso_string(),
                rt.clock.speed(),
                rt.clock.is_paused(),
                rt.player.clone(),
                rt.npcs.clone(),
                rt.social_state.clone(),
                rt.build_snapshot_json(),
                npc_meta,
                (
                    interaction_ids,
                    social_event_ids,
                    rumor_ids,
                    tx_ids,
                    group_ids,
                    group_event_ids,
                ),
            )
        };

        let result = match SaveRepository::save_snapshot_transactional(
            &self.pool,
            world_id,
            &world_time,
            clock_speed,
            paused,
            expected_revision,
            &player,
            &npcs,
            &social_state_snapshot,
            &snapshot_json,
        )
        .await
        {
            Ok(res) => res,
            Err(err) => {
                // PostgreSQL unavailable or transaction rolled back: durably checkpoint all
                // unpersisted memories + retry queue entries to local WAL so they survive crash/restart.
                let wal_records: Vec<(Uuid, Uuid, crate::domain::memory::MemoryEntry)> = {
                    let rt = arc.read().await;
                    let mut recs = Vec::new();
                    for agent in &rt.npcs {
                        for mem in agent.memory.pending_long_term() {
                            recs.push((world_id, agent.state.id, mem.clone()));
                        }
                    }
                    for (npc_id, entry) in &rt.social_state.pending_memory_retries {
                        recs.push((world_id, *npc_id, entry.clone()));
                    }
                    for (npc_id, entry) in &rt.social_state.wal_retry_outbox {
                        recs.push((world_id, *npc_id, entry.clone()));
                    }
                    recs
                };
                if !wal_records.is_empty() {
                    if let Err(wal_err) = self.memory_wal.record_entries(&wal_records) {
                        error!(
                            %world_id,
                            error = %wal_err,
                            "Failed to checkpoint unpersisted memories to durable WAL after DB error"
                        );
                        let mut rt = arc.write().await;
                        rt.social_state.wal_write_failures =
                            rt.social_state.wal_write_failures.saturating_add(1);
                        rt.mark_dirty();
                        return Err(EngineError::Persistence(format!(
                            "PostgreSQL error ({err}); durable WAL checkpoint also failed ({wal_err})"
                        )));
                    }
                }
                return Err(err.into());
            }
        };

        let mut all_committed_mem_ids: Vec<Uuid> = Vec::new();
        {
            let mut rt = arc.write().await;
            if result.revision >= rt.revision {
                rt.revision = result.revision;
                rt.last_saved_at = Some(result.saved_at);
            }

            // Reconcile each NPC independently:
            // 1. Mark ONLY the exact IDs committed in this transaction.
            // 2. Clear an NPC's dirty flags ONLY if that NPC did not mutate while DB was writing.
            for (
                npc_id,
                cap_gen,
                saved_mem_ids,
                saved_hist_ids,
                saved_autobio_ids,
                saved_info_ids,
            ) in captured_npc_meta
            {
                all_committed_mem_ids.extend_from_slice(&saved_mem_ids);
                if let Some(agent) = rt.npcs.iter_mut().find(|n| n.state.id == npc_id) {
                    agent.memory.mark_persisted_ids(&saved_mem_ids);
                    mark_personality_history_persisted(
                        &mut agent.personality_history,
                        &saved_hist_ids,
                    );
                    agent.autobiography.mark_persisted_ids(&saved_autobio_ids);
                    agent.knowledge.mark_persisted_ids(&saved_info_ids);
                    if agent.mutation_generation == cap_gen {
                        agent.dirty.clear();
                    }
                    if agent.memory.has_pending_long_term() {
                        agent.dirty.memories = true;
                    }
                    if agent.personality_history.iter().any(|r| !r.persisted) {
                        agent.dirty.personality_history = true;
                    }
                    if !agent.autobiography.pending().is_empty() {
                        agent.dirty.autobiography = true;
                    }
                    if !agent.knowledge.pending_unpersisted().is_empty() {
                        agent.dirty.social_info = true;
                    }
                }
            }

            if !all_committed_mem_ids.is_empty() {
                if let Err(wal_err) = self
                    .memory_wal
                    .mark_committed_ids(world_id, &all_committed_mem_ids)
                {
                    warn!(%world_id, error = %wal_err, "Failed to prune committed IDs from memory WAL");
                }
            }

            // Immediately retry queued overflow & durable WAL entries now that DB COMMIT freed space.
            let committed_set: HashSet<Uuid> = all_committed_mem_ids.iter().copied().collect();
            let mut candidates: Vec<(Uuid, crate::domain::memory::MemoryEntry)> = Vec::new();
            let mut seen_candidate_ids: HashSet<Uuid> = HashSet::new();

            while let Some((npc_id, entry)) = rt.social_state.pending_memory_retries.pop_front() {
                if !committed_set.contains(&entry.id) && seen_candidate_ids.insert(entry.id) {
                    candidates.push((npc_id, entry));
                }
            }
            while let Some((npc_id, entry)) = rt.social_state.wal_retry_outbox.pop_front() {
                if !committed_set.contains(&entry.id) && seen_candidate_ids.insert(entry.id) {
                    candidates.push((npc_id, entry));
                }
            }
            for (npc_id, entry) in self.memory_wal.entries_for_world(world_id) {
                if !committed_set.contains(&entry.id) && seen_candidate_ids.insert(entry.id) {
                    candidates.push((npc_id, entry));
                }
            }

            let rt_ref = &mut *rt;
            for (npc_id, entry) in candidates {
                if let Some(agent) = rt_ref.npcs.iter_mut().find(|n| n.state.id == npc_id) {
                    if agent.memory.contains_id(entry.id) {
                        continue;
                    }
                    match agent.memory.retry_push_long_term(entry) {
                        Ok(_) => {
                            self.memory_wal.record_retry_attempt(1);
                            agent.dirty.memories = true;
                            agent.bump_generation();
                        }
                        Err(err) => {
                            agent.dirty.memories = true;
                            if let Err(full_err) =
                                rt_ref.social_state.enqueue_memory_retry(npc_id, *err.entry)
                            {
                                // Ensure entry is durably retained in WAL if local retry queue is full;
                                // if WAL also fails, preserve it in wal_retry_outbox with zero loss.
                                let spilled_npc = full_err.npc_id;
                                let spilled_entry = *full_err.entry;
                                if let Err(wal_err) = self.memory_wal.record_entries(&[(
                                    world_id,
                                    spilled_npc,
                                    spilled_entry.clone(),
                                )]) {
                                    error!(
                                        %world_id,
                                        error = %wal_err,
                                        "Failed to persist spilled retry entry to WAL after COMMIT drain; preserving in wal_retry_outbox"
                                    );
                                    rt_ref.social_state.buffer_wal_retry_entries(vec![(
                                        spilled_npc,
                                        spilled_entry,
                                    )]);
                                    rt_ref.social_state.wal_write_failures =
                                        rt_ref.social_state.wal_write_failures.saturating_add(1);
                                }
                            }
                        }
                    }
                }
            }

            let (interaction_ids, social_event_ids, rumor_ids, tx_ids, group_ids, group_event_ids) =
                captured_social_ids;
            rt.social_state.mark_persisted_ids(
                &interaction_ids,
                &social_event_ids,
                &rumor_ids,
                &tx_ids,
                &group_ids,
                &group_event_ids,
            );

            // Clear world-level dirty ONLY if no concurrent mutation happened AND nothing remains dirty.
            let any_npc_dirty = rt.npcs.iter().any(|n| n.dirty.any());
            let social_dirty = rt.social_state.has_pending_persistence();
            let wal_has_pending = self.memory_wal.count_for_world(world_id) > 0;
            rt.dirty = !(rt.mutation_generation == captured_gen
                && !any_npc_dirty
                && !social_dirty
                && !wal_has_pending);
        }

        self.broadcaster
            .publish(
                world_id,
                WorldStreamEvent::SaveCompleted {
                    world_id,
                    snapshot_id: result.snapshot_id,
                    revision: result.revision,
                    saved_at: result.saved_at,
                },
            )
            .await;

        Ok(result)
    }
}
