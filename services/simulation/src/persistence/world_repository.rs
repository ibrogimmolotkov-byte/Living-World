use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::daily_life::{
    DailyPlan, DailyWorkProfile, LeisureStyle, PlanAdaptationRecord, PlanAdaptationTrigger,
    PlanBlockKind, PlanBlockStatus, PlannedBlock, ProfessionKind, ShiftCadence, SkillMasteryTier,
    SkillProgress, WorkDuty, WorkShift, WorkplaceProfile,
};
use crate::domain::identity::{AutobiographyCategory, AutobiographyEntry, NpcIdentity};
use crate::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};
use crate::domain::needs::NpcNeeds;
use crate::domain::npc::{NpcActivity, NpcAgent, NpcGender, NpcState};
use crate::domain::personality::{
    EmotionalState, Personality, PersonalityChangeRecord, PsychologicalProfile,
};
use crate::domain::player::{GridCoord, MovementState, PlayerState, Position};
use crate::domain::relationships::{
    Relationship, RelationshipHistoryEntry, RelationshipKind, RelationshipMetrics,
};
use crate::domain::schedule::ScheduleSlot;
use crate::domain::social::{
    InformationSourceKind, InteractionOutcome, NpcInformationItem, NpcReputationProfile,
    ReputationOpinion, RumorRecord, RumorTransmission, SocialEventKind, SocialEventRecord,
    SocialGroup, SocialGroupEvent, SocialGroupKind, SocialInteractionKind, SocialInteractionRecord,
    VerificationStatus, WorldSocialState,
};
use crate::domain::world::WorldMetadata;
use crate::persistence::database::PersistenceError;

/// Returns true ONLY when PostgreSQL reports SQLSTATE `42P01` (`undefined_table`)
/// or `42703` (`undefined_column`), allowing graceful compatibility with legacy
/// pre-Stage-2.0 / pre-Stage-2.1 databases without swallowing genuine DB errors.
fn is_legacy_schema_error(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err)
            if matches!(db_err.code().as_deref(), Some("42P01") | Some("42703"))
    )
}

#[derive(Debug, Clone)]
pub struct LoadedWorldRecord {
    pub metadata: WorldMetadata,
    pub owner_session_id: Option<String>,
    pub world_time: String,
    pub clock_speed: u8,
    pub paused: bool,
    pub revision: i64,
    pub last_saved_at: DateTime<Utc>,
    pub player: PlayerState,
    pub npcs: Vec<NpcState>,
    pub npc_schedules: HashMap<Uuid, Vec<ScheduleSlot>>,
    pub social_state: WorldSocialState,
    pub npc_personal_opinions: HashMap<Uuid, Vec<ReputationOpinion>>,
    pub npc_work_profiles: HashMap<Uuid, DailyWorkProfile>,
    pub npc_daily_plans: HashMap<Uuid, DailyPlan>,
}

pub struct WorldRepository;

impl WorldRepository {
    #[allow(clippy::too_many_arguments)]
    pub async fn create_world_transactional(
        pool: &PgPool,
        metadata: &WorldMetadata,
        owner_session_id: &str,
        world_time: &str,
        clock_speed: u8,
        paused: bool,
        player: &PlayerState,
        npcs: &[NpcAgent],
        snapshot_json: &serde_json::Value,
    ) -> Result<(Uuid, i64, DateTime<Utc>), PersistenceError> {
        let mut tx = pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO worlds
                (id, name, universe, location, start_date, owner_session_id, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(metadata.id)
        .bind(&metadata.name)
        .bind(&metadata.universe)
        .bind(&metadata.location)
        .bind(&metadata.start_date)
        .bind(owner_session_id)
        .bind(metadata.created_at)
        .bind(metadata.updated_at)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO player_states (id, world_id, name, position_x, position_y, direction, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, NOW())
            "#,
        )
        .bind(player.id)
        .bind(metadata.id)
        .bind(&player.name)
        .bind(player.position.x)
        .bind(player.position.y)
        .bind(player.direction)
        .execute(&mut *tx)
        .await?;

        // Pass 1: insert all npc_states and npc_profiles first so foreign keys exist
        for agent in npcs {
            let npc = &agent.state;
            sqlx::query(
                r#"
                INSERT INTO npc_states
                    (id, world_id, name, position_x, position_y, activity, destination_x, destination_y, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
                "#,
            )
            .bind(npc.id)
            .bind(metadata.id)
            .bind(&npc.name)
            .bind(npc.position_x)
            .bind(npc.position_y)
            .bind(npc.current_activity.as_db_str())
            .bind(npc.destination_x)
            .bind(npc.destination_y)
            .execute(&mut *tx)
            .await?;

            let gender_str = match npc.gender {
                NpcGender::Male => "Male",
                NpcGender::Female => "Female",
            };
            let personality_json = serde_json::to_value(&npc.personality)?;
            let needs_json = serde_json::to_value(&npc.needs)?;
            let schedule_json = serde_json::to_value(&agent.schedule)?;
            let identity_json = serde_json::to_value(&npc.identity)?;
            let psych_json = serde_json::to_value(&npc.psychological_profile)?;
            let emotional_json = serde_json::to_value(&npc.emotional_state)?;

            sqlx::query(
                r#"
                INSERT INTO npc_profiles (
                    npc_id, world_id, first_name, last_name, age, gender,
                    biography, appearance_summary, profession, home_name, workplace_name,
                    personality_json, needs_json, current_goal, mood, schedule_json,
                    identity_json, psychological_profile_json, emotional_state_json, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, NOW())
                "#,
            )
            .bind(npc.id)
            .bind(metadata.id)
            .bind(&npc.first_name)
            .bind(&npc.last_name)
            .bind(npc.age as i16)
            .bind(gender_str)
            .bind(&npc.biography)
            .bind(&npc.appearance_summary)
            .bind(&npc.role)
            .bind(&npc.home_name)
            .bind(&npc.workplace_name)
            .bind(personality_json)
            .bind(needs_json)
            .bind(&npc.current_goal)
            .bind(npc.mood)
            .bind(schedule_json)
            .bind(identity_json)
            .bind(psych_json)
            .bind(emotional_json)
            .execute(&mut *tx)
            .await?;
        }

        // Pass 2: persist initial long-term memories, personality history, autobiography & directed relationships
        for agent in npcs {
            let npc_id = agent.state.id;
            for mem in agent.memory.pending_long_term() {
                let tags_json = serde_json::to_value(&mem.tags)?;
                sqlx::query(
                    r#"
                    INSERT INTO npc_memories (
                        id, world_id, npc_id, world_time, category, summary,
                        other_npc_id, importance, emotional_impact,
                        layer, tags_json, location, strength, reinforcement_count, last_recalled_time,
                        created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, NOW())
                    ON CONFLICT (id) DO UPDATE SET
                        importance = EXCLUDED.importance,
                        emotional_impact = EXCLUDED.emotional_impact,
                        strength = EXCLUDED.strength,
                        reinforcement_count = EXCLUDED.reinforcement_count,
                        last_recalled_time = EXCLUDED.last_recalled_time
                    "#,
                )
                .bind(mem.id)
                .bind(metadata.id)
                .bind(npc_id)
                .bind(&mem.world_time)
                .bind(mem.category.as_db_str())
                .bind(&mem.summary)
                .bind(mem.other_npc_id)
                .bind(mem.importance)
                .bind(mem.emotional_impact)
                .bind(mem.layer.as_db_str())
                .bind(tags_json)
                .bind(&mem.location)
                .bind(mem.strength)
                .bind(mem.reinforcement_count.max(1) as i32)
                .bind(&mem.last_recalled_time)
                .execute(&mut *tx)
                .await?;
            }

            for rec in agent.personality_history.iter().filter(|r| !r.persisted) {
                sqlx::query(
                    r#"
                    INSERT INTO npc_personality_history (
                        id, world_id, npc_id, world_time, trait_name,
                        old_value, new_value, delta, reason, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(rec.id)
                .bind(metadata.id)
                .bind(npc_id)
                .bind(&rec.world_time)
                .bind(&rec.trait_name)
                .bind(rec.old_value)
                .bind(rec.new_value)
                .bind(rec.delta)
                .bind(&rec.reason)
                .execute(&mut *tx)
                .await?;
            }

            for entry in agent.autobiography.pending() {
                sqlx::query(
                    r#"
                    INSERT INTO npc_autobiography (
                        id, world_id, npc_id, world_time, category,
                        title, description, related_npc_id, significance, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(entry.id)
                .bind(metadata.id)
                .bind(npc_id)
                .bind(&entry.world_time)
                .bind(entry.category.as_db_str())
                .bind(&entry.title)
                .bind(&entry.description)
                .bind(entry.related_npc_id)
                .bind(entry.significance)
                .execute(&mut *tx)
                .await?;
            }

            for rel in &agent.relationship_book.entries {
                if rel.target_npc_id == npc_id {
                    continue;
                }
                let metrics_json = serde_json::to_value(&rel.metrics)?;
                let history_json = serde_json::to_value(&rel.history)?;
                sqlx::query(
                    r#"
                    INSERT INTO npc_relationships (
                        world_id, npc_id, target_npc_id, target_name,
                        affinity, trust, familiarity, kind, last_interaction_time,
                        metrics_json, interaction_count, history_json, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW())
                    ON CONFLICT (npc_id, target_npc_id) DO UPDATE SET
                        target_name = EXCLUDED.target_name,
                        affinity = EXCLUDED.affinity,
                        trust = EXCLUDED.trust,
                        familiarity = EXCLUDED.familiarity,
                        kind = EXCLUDED.kind,
                        last_interaction_time = EXCLUDED.last_interaction_time,
                        metrics_json = EXCLUDED.metrics_json,
                        interaction_count = EXCLUDED.interaction_count,
                        history_json = EXCLUDED.history_json,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(metadata.id)
                .bind(npc_id)
                .bind(rel.target_npc_id)
                .bind(&rel.target_name)
                .bind(rel.affinity)
                .bind(rel.trust)
                .bind(rel.familiarity as i16)
                .bind(rel.kind.as_db_str())
                .bind(&rel.last_interaction_time)
                .bind(metrics_json)
                .bind(rel.interaction_count as i32)
                .bind(history_json)
                .execute(&mut *tx)
                .await?;
            }

            let deeds_json = serde_json::to_value(&agent.reputation.known_deeds)?;
            let opinions_json = serde_json::to_value(&agent.personal_opinions)?;
            sqlx::query(
                r#"
                INSERT INTO npc_reputation (
                    npc_id, world_id, personal_reputation, acquaintance_reputation,
                    professional_reputation, public_reputation, known_deeds_json,
                    personal_opinions_json, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
                ON CONFLICT (npc_id) DO NOTHING
                "#,
            )
            .bind(npc_id)
            .bind(metadata.id)
            .bind(agent.reputation.personal_reputation)
            .bind(agent.reputation.acquaintance_reputation)
            .bind(agent.reputation.professional_reputation)
            .bind(agent.reputation.public_reputation)
            .bind(deeds_json)
            .bind(opinions_json)
            .execute(&mut *tx)
            .await?;

            if !agent.work_profile.is_uninitialized() {
                let wp = &agent.work_profile;
                sqlx::query(
                    r#"
                    INSERT INTO npc_work_profiles (
                        npc_id, world_id, profession, role_title, workplace_name,
                        workplace_district, workplace_x, workplace_y, station_role,
                        workplace_capacity, shift_start_hour, shift_end_hour,
                        break_start_hour, break_duration_minutes, shift_cadence, shift_label,
                        work_fatigue, shifts_completed_total, duties_completed_today,
                        last_work_date, active_duty_title, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, NOW())
                    ON CONFLICT (npc_id) DO NOTHING
                    "#,
                )
                .bind(npc_id)
                .bind(metadata.id)
                .bind(wp.profession.as_db_str())
                .bind(&wp.role_title)
                .bind(&wp.workplace.name)
                .bind(&wp.workplace.district)
                .bind(wp.workplace.location.x as i32)
                .bind(wp.workplace.location.y as i32)
                .bind(&wp.workplace.station_role)
                .bind(wp.workplace.capacity as i16)
                .bind(wp.shift.start_hour as i16)
                .bind(wp.shift.end_hour as i16)
                .bind(wp.shift.break_start_hour as i16)
                .bind(wp.shift.break_duration_minutes as i16)
                .bind(wp.shift.cadence.as_db_str())
                .bind(&wp.shift.label)
                .bind(wp.work_fatigue)
                .bind(wp.shifts_completed_total as i32)
                .bind(wp.duties_completed_today as i16)
                .bind(&wp.last_work_date)
                .bind(&wp.active_duty_title)
                .execute(&mut *tx)
                .await?;

                for skill in &wp.skills {
                    sqlx::query(
                        r#"
                        INSERT INTO npc_work_skills (
                            npc_id, world_id, skill_key, display_name, level, xp, mastery_tier, updated_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
                        ON CONFLICT (npc_id, skill_key) DO NOTHING
                        "#,
                    )
                    .bind(npc_id)
                    .bind(metadata.id)
                    .bind(&skill.skill_key)
                    .bind(&skill.display_name)
                    .bind(skill.level)
                    .bind(skill.xp)
                    .bind(skill.mastery_tier.as_db_str())
                    .execute(&mut *tx)
                    .await?;
                }

                for duty in &wp.duties {
                    sqlx::query(
                        r#"
                        INSERT INTO npc_work_duties (
                            id, npc_id, world_id, duty_key, title, target_hour,
                            duration_minutes, progress_minutes, completed_today,
                            energy_cost, skill_key, skill_xp_reward, updated_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW())
                        ON CONFLICT (npc_id, duty_key) DO NOTHING
                        "#,
                    )
                    .bind(duty.id)
                    .bind(npc_id)
                    .bind(metadata.id)
                    .bind(&duty.duty_key)
                    .bind(&duty.title)
                    .bind(duty.target_hour as i16)
                    .bind(duty.duration_minutes as i16)
                    .bind(duty.progress_minutes)
                    .bind(duty.completed_today)
                    .bind(duty.energy_cost)
                    .bind(&duty.skill_key)
                    .bind(duty.skill_xp_reward)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            if !agent.daily_plan.is_uninitialized() {
                let dp = &agent.daily_plan;
                sqlx::query(
                    r#"
                    INSERT INTO npc_daily_plans (
                        npc_id, world_id, plan_date, generation_seed, focus_theme,
                        completed_blocks, rebuilt_count, adaptation_count,
                        last_adapted_hour, last_adaptation_reason, preferred_leisure_style, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
                    ON CONFLICT (npc_id) DO NOTHING
                    "#,
                )
                .bind(npc_id)
                .bind(metadata.id)
                .bind(&dp.plan_date)
                .bind(dp.generation_seed as i64)
                .bind(&dp.focus_theme)
                .bind(dp.completed_blocks as i16)
                .bind(dp.rebuilt_count as i32)
                .bind(dp.adaptation_count as i16)
                .bind(dp.last_adapted_hour.map(|h| h as i16))
                .bind(&dp.last_adaptation_reason)
                .bind(dp.preferred_leisure_style.as_db_str())
                .execute(&mut *tx)
                .await?;

                for block in &dp.blocks {
                    sqlx::query(
                        r#"
                        INSERT INTO npc_daily_plan_blocks (
                            id, npc_id, world_id, block_order, kind, title,
                            start_hour, end_hour, target_x, target_y, activity,
                            priority, related_npc_id, related_npc_name, reason,
                            status, updated_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, NOW())
                        ON CONFLICT (npc_id, block_order) DO NOTHING
                        "#,
                    )
                    .bind(block.id)
                    .bind(npc_id)
                    .bind(metadata.id)
                    .bind(block.block_order as i16)
                    .bind(block.kind.as_db_str())
                    .bind(&block.title)
                    .bind(block.start_hour as i16)
                    .bind(block.end_hour as i16)
                    .bind(block.target_tile.x as i32)
                    .bind(block.target_tile.y as i32)
                    .bind(block.activity.as_db_str())
                    .bind(block.priority)
                    .bind(block.related_npc_id)
                    .bind(&block.related_npc_name)
                    .bind(&block.reason)
                    .bind(block.status.as_db_str())
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        let snapshot_id = Uuid::new_v4();
        let saved_at = Utc::now();
        let revision = 1i64;

        sqlx::query(
            r#"
            INSERT INTO world_snapshots
                (id, world_id, world_time, clock_speed, paused, world_revision, snapshot_json, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(snapshot_id)
        .bind(metadata.id)
        .bind(world_time)
        .bind(clock_speed as i16)
        .bind(paused)
        .bind(revision)
        .bind(snapshot_json)
        .bind(saved_at)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok((snapshot_id, revision, saved_at))
    }

    pub async fn get_world_metadata_with_owner(
        pool: &PgPool,
        world_id: Uuid,
        default_width: u32,
        default_height: u32,
    ) -> Result<(WorldMetadata, Option<String>), PersistenceError> {
        let row = sqlx::query(
            r#"
            SELECT w.id, w.name, w.universe, w.location, w.start_date,
                   w.owner_session_id, w.created_at, w.updated_at,
                   s.snapshot_json
            FROM worlds w
            LEFT JOIN LATERAL (
                SELECT snapshot_json
                FROM world_snapshots
                WHERE world_id = w.id
                ORDER BY world_revision DESC
                LIMIT 1
            ) s ON TRUE
            WHERE w.id = $1
            "#,
        )
        .bind(world_id)
        .fetch_optional(pool)
        .await?
        .ok_or(PersistenceError::NotFound(world_id))?;

        let snap: Option<serde_json::Value> = row.try_get("snapshot_json")?;
        let map_width = snap
            .as_ref()
            .and_then(|v| v.get("mapWidth").and_then(|n| n.as_u64()))
            .map(|n| n as u32)
            .unwrap_or(default_width);
        let map_height = snap
            .as_ref()
            .and_then(|v| v.get("mapHeight").and_then(|n| n.as_u64()))
            .map(|n| n as u32)
            .unwrap_or(default_height);
        let owner_session_id: Option<String> = row.try_get("owner_session_id")?;

        let metadata = WorldMetadata {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            universe: row.try_get("universe")?,
            location: row.try_get("location")?,
            start_date: row.try_get("start_date")?,
            map_width,
            map_height,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        };
        Ok((metadata, owner_session_id))
    }

    /// Lists worlds owned by the given session, returning actual map dimensions from latest snapshot.
    pub async fn list_recent_worlds_for_owner(
        pool: &PgPool,
        owner_session_id: &str,
        default_width: u32,
        default_height: u32,
    ) -> Result<Vec<WorldMetadata>, PersistenceError> {
        let rows = sqlx::query(
            r#"
            SELECT w.id, w.name, w.universe, w.location, w.start_date,
                   w.created_at, w.updated_at, s.snapshot_json
            FROM worlds w
            LEFT JOIN LATERAL (
                SELECT snapshot_json
                FROM world_snapshots
                WHERE world_id = w.id
                ORDER BY world_revision DESC
                LIMIT 1
            ) s ON TRUE
            WHERE w.owner_session_id = $1
            ORDER BY w.updated_at DESC
            LIMIT 20
            "#,
        )
        .bind(owner_session_id)
        .fetch_all(pool)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            let snap: Option<serde_json::Value> = row.try_get("snapshot_json")?;
            let map_width = snap
                .as_ref()
                .and_then(|v| v.get("mapWidth").and_then(|n| n.as_u64()))
                .map(|n| n as u32)
                .unwrap_or(default_width);
            let map_height = snap
                .as_ref()
                .and_then(|v| v.get("mapHeight").and_then(|n| n.as_u64()))
                .map(|n| n as u32)
                .unwrap_or(default_height);

            list.push(WorldMetadata {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                universe: row.try_get("universe")?,
                location: row.try_get("location")?,
                start_date: row.try_get("start_date")?,
                map_width,
                map_height,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(list)
    }

    pub async fn load_world_full(
        pool: &PgPool,
        world_id: Uuid,
        default_width: u32,
        default_height: u32,
    ) -> Result<LoadedWorldRecord, PersistenceError> {
        let (metadata, owner_session_id) =
            Self::get_world_metadata_with_owner(pool, world_id, default_width, default_height)
                .await?;

        let snap_row = sqlx::query(
            r#"
            SELECT world_time, clock_speed, paused, world_revision, snapshot_json, created_at
            FROM world_snapshots
            WHERE world_id = $1
            ORDER BY world_revision DESC
            LIMIT 1
            "#,
        )
        .bind(world_id)
        .fetch_optional(pool)
        .await?
        .ok_or(PersistenceError::NotFound(world_id))?;

        let world_time: String = snap_row.try_get("world_time")?;
        let clock_speed: i16 = snap_row.try_get("clock_speed")?;
        let paused: bool = snap_row.try_get("paused")?;
        let revision: i64 = snap_row.try_get("world_revision")?;
        let snapshot_json: serde_json::Value = snap_row.try_get("snapshot_json")?;
        let last_saved_at: DateTime<Utc> = snap_row.try_get("created_at")?;

        let player_row = sqlx::query(
            r#"
            SELECT id, world_id, name, position_x, position_y, direction
            FROM player_states
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_optional(pool)
        .await?
        .ok_or(PersistenceError::NotFound(world_id))?;

        let player = PlayerState {
            id: player_row.try_get("id")?,
            world_id: player_row.try_get("world_id")?,
            name: player_row.try_get("name")?,
            position: Position {
                x: player_row.try_get("position_x")?,
                y: player_row.try_get("position_y")?,
            },
            direction: player_row.try_get("direction")?,
            movement_state: MovementState::Idle,
            path: Vec::new(),
        };

        let npc_rows = sqlx::query(
            r#"
            SELECT id, name, position_x, position_y, activity, destination_x, destination_y
            FROM npc_states
            WHERE world_id = $1
            ORDER BY name ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await?;

        // Load Stage 2.0 / 2.1 profiles & schedules (graceful fallback on legacy schema).
        let profile_rows = match sqlx::query(
            r#"
            SELECT npc_id, first_name, last_name, age, gender, biography,
                   appearance_summary, profession, home_name, workplace_name,
                   personality_json, needs_json, current_goal, mood, schedule_json,
                   identity_json, psychological_profile_json, emotional_state_json
            FROM npc_profiles
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => {
                // Fallback to Stage 2.0 column set if migration 005 has not run yet
                match sqlx::query(
                    r#"
                    SELECT npc_id, first_name, last_name, age, gender, biography,
                           appearance_summary, profession, home_name, workplace_name,
                           personality_json, needs_json, current_goal, mood, schedule_json
                    FROM npc_profiles
                    WHERE world_id = $1
                    "#,
                )
                .bind(world_id)
                .fetch_all(pool)
                .await
                {
                    Ok(rows) => rows,
                    Err(e2) if is_legacy_schema_error(&e2) => Vec::new(),
                    Err(e2) => return Err(e2.into()),
                }
            }
            Err(err) => return Err(err.into()),
        };

        let mut profiles_by_id: HashMap<Uuid, sqlx::postgres::PgRow> =
            HashMap::with_capacity(profile_rows.len());
        let mut npc_schedules: HashMap<Uuid, Vec<ScheduleSlot>> = HashMap::new();
        for prow in profile_rows {
            let nid: Uuid = prow.try_get("npc_id")?;
            let sched_val: serde_json::Value = prow.try_get("schedule_json")?;
            if !sched_val.is_null() {
                let slots: Vec<ScheduleSlot> = serde_json::from_value(sched_val)?;
                if !slots.is_empty() {
                    npc_schedules.insert(nid, slots);
                }
            }
            profiles_by_id.insert(nid, prow);
        }

        // Load persisted long-term memories (Stage 2.1 enriched columns with Stage 2.0 fallback)
        let memory_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, world_time, category, summary, other_npc_id,
                   importance, emotional_impact,
                   layer, tags_json, location, strength, reinforcement_count, last_recalled_time
            FROM npc_memories
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => {
                match sqlx::query(
                    r#"
                    SELECT id, npc_id, world_time, category, summary, other_npc_id,
                           importance, emotional_impact
                    FROM npc_memories
                    WHERE world_id = $1
                    ORDER BY created_at ASC
                    "#,
                )
                .bind(world_id)
                .fetch_all(pool)
                .await
                {
                    Ok(rows) => rows,
                    Err(e2) if is_legacy_schema_error(&e2) => Vec::new(),
                    Err(e2) => return Err(e2.into()),
                }
            }
            Err(err) => return Err(err.into()),
        };

        let mut memories_by_npc: HashMap<Uuid, Vec<MemoryEntry>> = HashMap::new();
        for mrow in memory_rows {
            let npc_id: Uuid = mrow.try_get("npc_id")?;
            let cat_str: String = mrow.try_get("category")?;
            let category = MemoryCategory::from_db_str(&cat_str);
            let layer = mrow
                .try_get::<String, _>("layer")
                .map(|s| MemoryLayer::from_db_str(&s))
                .unwrap_or_else(|_| category.default_layer());
            let tags: Vec<String> = mrow
                .try_get::<serde_json::Value, _>("tags_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let location: Option<String> = mrow.try_get("location").ok().flatten();
            let strength: f32 = mrow.try_get("strength").unwrap_or(1.0);
            let reinforcement_count: u32 = mrow
                .try_get::<i32, _>("reinforcement_count")
                .map(|c| c.max(1) as u32)
                .unwrap_or(1);
            let last_recalled_time: Option<String> =
                mrow.try_get("last_recalled_time").ok().flatten();

            memories_by_npc
                .entry(npc_id)
                .or_default()
                .push(MemoryEntry {
                    id: mrow.try_get("id")?,
                    world_time: mrow.try_get("world_time")?,
                    category,
                    summary: mrow.try_get("summary")?,
                    other_npc_id: mrow.try_get("other_npc_id")?,
                    importance: mrow.try_get("importance")?,
                    emotional_impact: mrow.try_get("emotional_impact")?,
                    persisted: true,
                    layer,
                    tags,
                    location,
                    strength,
                    reinforcement_count,
                    last_recalled_time,
                });
        }

        // Load Stage 2.1 personality change history (explicit legacy schema fallback)
        let history_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, world_time, trait_name, old_value, new_value, delta, reason
            FROM npc_personality_history
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut history_by_npc: HashMap<Uuid, Vec<PersonalityChangeRecord>> = HashMap::new();
        for hrow in history_rows {
            let npc_id: Uuid = hrow.try_get("npc_id")?;
            history_by_npc
                .entry(npc_id)
                .or_default()
                .push(PersonalityChangeRecord {
                    id: hrow.try_get("id")?,
                    world_time: hrow.try_get("world_time")?,
                    trait_name: hrow.try_get("trait_name")?,
                    old_value: hrow.try_get("old_value")?,
                    new_value: hrow.try_get("new_value")?,
                    delta: hrow.try_get("delta")?,
                    reason: hrow.try_get("reason")?,
                    persisted: true,
                });
        }

        // Load Stage 2.1 autobiography milestones (explicit legacy schema fallback)
        let autobio_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, world_time, category, title, description, related_npc_id, significance
            FROM npc_autobiography
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut autobio_by_npc: HashMap<Uuid, Vec<AutobiographyEntry>> = HashMap::new();
        for arow in autobio_rows {
            let npc_id: Uuid = arow.try_get("npc_id")?;
            let cat_str: String = arow.try_get("category")?;
            autobio_by_npc
                .entry(npc_id)
                .or_default()
                .push(AutobiographyEntry {
                    id: arow.try_get("id")?,
                    world_time: arow.try_get("world_time")?,
                    category: AutobiographyCategory::from_db_str(&cat_str),
                    title: arow.try_get("title")?,
                    description: arow.try_get("description")?,
                    related_npc_id: arow.try_get("related_npc_id")?,
                    significance: arow.try_get("significance")?,
                    persisted: true,
                });
        }

        // Load persisted social relationships (Stage 2.2 14-dim metrics + legacy fallback)
        let rel_rows = match sqlx::query(
            r#"
            SELECT npc_id, target_npc_id, target_name, affinity, trust, familiarity, kind,
                   last_interaction_time, metrics_json, interaction_count, history_json
            FROM npc_relationships
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => {
                match sqlx::query(
                    r#"
                    SELECT npc_id, target_npc_id, target_name, affinity, trust, familiarity, kind, last_interaction_time
                    FROM npc_relationships
                    WHERE world_id = $1
                    "#,
                )
                .bind(world_id)
                .fetch_all(pool)
                .await
                {
                    Ok(rows) => rows,
                    Err(e2) if is_legacy_schema_error(&e2) => Vec::new(),
                    Err(e2) => return Err(e2.into()),
                }
            }
            Err(err) => return Err(err.into()),
        };

        let mut rels_by_npc: HashMap<Uuid, Vec<Relationship>> = HashMap::new();
        for rrow in rel_rows {
            let npc_id: Uuid = rrow.try_get("npc_id")?;
            let kind_str: String = rrow.try_get("kind")?;
            let familiarity: i16 = rrow.try_get("familiarity")?;
            let metrics: RelationshipMetrics = rrow
                .try_get::<serde_json::Value, _>("metrics_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let interaction_count: u32 = rrow
                .try_get::<i32, _>("interaction_count")
                .unwrap_or(0)
                .max(0) as u32;
            let history: Vec<RelationshipHistoryEntry> = rrow
                .try_get::<serde_json::Value, _>("history_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let mut rel = Relationship {
                target_npc_id: rrow.try_get("target_npc_id")?,
                target_name: rrow.try_get("target_name")?,
                affinity: rrow.try_get("affinity")?,
                trust: rrow.try_get("trust")?,
                familiarity: familiarity.clamp(0, 100) as u8,
                kind: RelationshipKind::from_db_str(&kind_str),
                last_interaction_time: rrow.try_get("last_interaction_time")?,
                metrics,
                interaction_count,
                history,
            };
            rel.ensure_metrics_initialized();
            rels_by_npc.entry(npc_id).or_default().push(rel);
        }

        // Load Stage 2.2 NPC knowledge items (legacy schema safe)
        let info_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, event_id, subject_npc_id, subject_name, topic, content,
                   source_kind, received_from_npc_id, received_from_name, received_at,
                   reliability, transmission_count, distortion_level, emotional_tone,
                   verification_status, is_eyewitness
            FROM npc_information
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut info_by_npc: HashMap<Uuid, Vec<NpcInformationItem>> = HashMap::new();
        for irow in info_rows {
            let npc_id: Uuid = irow.try_get("npc_id")?;
            let source_str: String = irow.try_get("source_kind")?;
            let ver_str: String = irow.try_get("verification_status")?;
            let tx_cnt: i32 = irow.try_get("transmission_count")?;
            info_by_npc
                .entry(npc_id)
                .or_default()
                .push(NpcInformationItem {
                    id: irow.try_get("id")?,
                    npc_id,
                    event_id: irow.try_get("event_id")?,
                    subject_npc_id: irow.try_get("subject_npc_id")?,
                    subject_name: irow.try_get("subject_name")?,
                    topic: irow.try_get("topic")?,
                    content: irow.try_get("content")?,
                    source_kind: InformationSourceKind::from_db_str(&source_str),
                    received_from_npc_id: irow.try_get("received_from_npc_id")?,
                    received_from_name: irow.try_get("received_from_name")?,
                    received_at: irow.try_get("received_at")?,
                    reliability: irow.try_get("reliability")?,
                    transmission_count: tx_cnt.max(0) as u16,
                    distortion_level: irow.try_get("distortion_level")?,
                    emotional_tone: irow.try_get("emotional_tone")?,
                    verification_status: VerificationStatus::from_db_str(&ver_str),
                    is_eyewitness: irow.try_get("is_eyewitness")?,
                    persisted: true,
                });
        }

        // Load Stage 2.2 NPC reputation profiles & observer-specific personal opinions
        let rep_rows = match sqlx::query(
            r#"
            SELECT npc_id, personal_reputation, acquaintance_reputation,
                   professional_reputation, public_reputation,
                   known_deeds_json, personal_opinions_json
            FROM npc_reputation
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut rep_by_npc: HashMap<Uuid, NpcReputationProfile> = HashMap::new();
        let mut opinions_by_npc: HashMap<Uuid, Vec<ReputationOpinion>> = HashMap::new();
        for row in rep_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let deeds: Vec<String> = row
                .try_get::<serde_json::Value, _>("known_deeds_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let opinions: Vec<ReputationOpinion> = row
                .try_get::<serde_json::Value, _>("personal_opinions_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let mut profile = NpcReputationProfile {
                personal_reputation: row.try_get("personal_reputation")?,
                acquaintance_reputation: row.try_get("acquaintance_reputation")?,
                professional_reputation: row.try_get("professional_reputation")?,
                public_reputation: row.try_get("public_reputation")?,
                known_deeds: deeds,
            };
            profile.clamp_all();
            rep_by_npc.insert(npc_id, profile);
            opinions_by_npc.insert(npc_id, opinions);
        }

        // Load Stage 2.2 world-level social interactions
        let inter_rows = match sqlx::query(
            r#"
            SELECT id, initiator_id, recipient_id, initiator_name, recipient_name,
                   kind, reason, context, world_time, location_name, outcome, summary,
                   initiator_trust_delta, recipient_trust_delta,
                   initiator_friendship_delta, recipient_friendship_delta
            FROM social_interactions
            WHERE world_id = $1
            ORDER BY created_at DESC
            LIMIT 60
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut recent_interactions: Vec<SocialInteractionRecord> =
            Vec::with_capacity(inter_rows.len());
        let mut interactions_by_npc: HashMap<Uuid, Vec<SocialInteractionRecord>> = HashMap::new();
        for row in inter_rows.into_iter().rev() {
            let kind_str: String = row.try_get("kind")?;
            let outcome_str: String = row.try_get("outcome")?;
            let rec = SocialInteractionRecord {
                id: row.try_get("id")?,
                initiator_id: row.try_get("initiator_id")?,
                initiator_name: row.try_get("initiator_name")?,
                recipient_id: row.try_get("recipient_id")?,
                recipient_name: row.try_get("recipient_name")?,
                kind: SocialInteractionKind::from_db_str(&kind_str),
                reason: row.try_get("reason")?,
                context: row.try_get("context")?,
                world_time: row.try_get("world_time")?,
                location_name: row.try_get("location_name")?,
                outcome: InteractionOutcome::from_db_str(&outcome_str),
                summary: row.try_get("summary")?,
                initiator_trust_delta: row.try_get("initiator_trust_delta")?,
                recipient_trust_delta: row.try_get("recipient_trust_delta")?,
                initiator_friendship_delta: row.try_get("initiator_friendship_delta")?,
                recipient_friendship_delta: row.try_get("recipient_friendship_delta")?,
                persisted: true,
            };
            interactions_by_npc
                .entry(rec.initiator_id)
                .or_default()
                .push(rec.clone());
            interactions_by_npc
                .entry(rec.recipient_id)
                .or_default()
                .push(rec.clone());
            recent_interactions.push(rec);
        }

        // Load Stage 2.2 social events
        let ev_rows = match sqlx::query(
            r#"
            SELECT id, kind, world_time, location_name, primary_npc_id, primary_npc_name,
                   secondary_npc_id, secondary_npc_name, group_id, summary, emotional_impact
            FROM social_events
            WHERE world_id = $1
            ORDER BY created_at DESC
            LIMIT 60
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut social_events: Vec<SocialEventRecord> = Vec::with_capacity(ev_rows.len());
        for row in ev_rows.into_iter().rev() {
            let kind_str: String = row.try_get("kind")?;
            social_events.push(SocialEventRecord {
                id: row.try_get("id")?,
                kind: SocialEventKind::from_db_str(&kind_str),
                world_time: row.try_get("world_time")?,
                location_name: row.try_get("location_name")?,
                primary_npc_id: row.try_get("primary_npc_id")?,
                primary_npc_name: row.try_get("primary_npc_name")?,
                secondary_npc_id: row.try_get("secondary_npc_id")?,
                secondary_npc_name: row.try_get("secondary_npc_name")?,
                group_id: row.try_get("group_id")?,
                summary: row.try_get("summary")?,
                emotional_impact: row.try_get("emotional_impact")?,
                persisted: true,
            });
        }

        // Load Stage 2.2 rumors & transmissions
        let rumor_rows = match sqlx::query(
            r#"
            SELECT id, source_event_id, origin_npc_id, origin_npc_name, subject_npc_id,
                   subject_name, topic, original_claim, current_claim, reliability,
                   emotional_tone, spread_count, max_spread, verification_status,
                   created_at, last_spread_at
            FROM rumors
            WHERE world_id = $1
            ORDER BY updated_at DESC
            LIMIT 30
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let tx_rows = match sqlx::query(
            r#"
            SELECT id, rumor_id, from_npc_id, from_name, to_npc_id, to_name,
                   world_time, accepted, distorted, reliability_after
            FROM rumor_transmissions
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut tx_by_rumor: HashMap<Uuid, Vec<RumorTransmission>> = HashMap::new();
        for row in tx_rows {
            let rumor_id: Uuid = row.try_get("rumor_id")?;
            tx_by_rumor
                .entry(rumor_id)
                .or_default()
                .push(RumorTransmission {
                    id: row.try_get("id")?,
                    rumor_id,
                    from_npc_id: row.try_get("from_npc_id")?,
                    from_name: row.try_get("from_name")?,
                    to_npc_id: row.try_get("to_npc_id")?,
                    to_name: row.try_get("to_name")?,
                    world_time: row.try_get("world_time")?,
                    accepted: row.try_get("accepted")?,
                    distorted: row.try_get("distorted")?,
                    reliability_after: row.try_get("reliability_after")?,
                    persisted: true,
                });
        }

        let mut rumors: Vec<RumorRecord> = Vec::with_capacity(rumor_rows.len());
        for row in rumor_rows.into_iter().rev() {
            let id: Uuid = row.try_get("id")?;
            let ver_str: String = row.try_get("verification_status")?;
            let spread_count: i32 = row.try_get("spread_count")?;
            let max_spread: i32 = row.try_get("max_spread")?;
            rumors.push(RumorRecord {
                id,
                source_event_id: row.try_get("source_event_id")?,
                origin_npc_id: row.try_get("origin_npc_id")?,
                origin_npc_name: row.try_get("origin_npc_name")?,
                subject_npc_id: row.try_get("subject_npc_id")?,
                subject_name: row.try_get("subject_name")?,
                topic: row.try_get("topic")?,
                original_claim: row.try_get("original_claim")?,
                current_claim: row.try_get("current_claim")?,
                reliability: row.try_get("reliability")?,
                emotional_tone: row.try_get("emotional_tone")?,
                spread_count: spread_count.max(0) as u32,
                max_spread: max_spread.max(1) as u32,
                verification_status: VerificationStatus::from_db_str(&ver_str),
                created_at: row.try_get("created_at")?,
                last_spread_at: row.try_get("last_spread_at")?,
                transmissions: tx_by_rumor.remove(&id).unwrap_or_default(),
                persisted: true,
            });
        }

        // Load Stage 2.2 emergent social groups, members & history
        let group_rows = match sqlx::query(
            r#"
            SELECT id, name, kind, shared_interests_json, leader_npc_id, leader_name,
                   cohesion, internal_tension, created_at
            FROM social_groups
            WHERE world_id = $1
            ORDER BY updated_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let member_rows = match sqlx::query(
            r#"
            SELECT group_id, npc_id, npc_name
            FROM social_group_members
            WHERE world_id = $1
            ORDER BY joined_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut members_by_group: HashMap<Uuid, (Vec<Uuid>, Vec<String>)> = HashMap::new();
        for row in member_rows {
            let group_id: Uuid = row.try_get("group_id")?;
            let entry = members_by_group.entry(group_id).or_default();
            entry.0.push(row.try_get("npc_id")?);
            entry.1.push(row.try_get("npc_name")?);
        }

        let ghist_rows = match sqlx::query(
            r#"
            SELECT id, group_id, world_time, event_type, summary
            FROM social_group_history
            WHERE world_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut ghist_by_group: HashMap<Uuid, Vec<SocialGroupEvent>> = HashMap::new();
        for row in ghist_rows {
            let group_id: Uuid = row.try_get("group_id")?;
            ghist_by_group
                .entry(group_id)
                .or_default()
                .push(SocialGroupEvent {
                    id: row.try_get("id")?,
                    group_id,
                    world_time: row.try_get("world_time")?,
                    event_type: row.try_get("event_type")?,
                    summary: row.try_get("summary")?,
                    persisted: true,
                });
        }

        let mut groups: Vec<SocialGroup> = Vec::with_capacity(group_rows.len());
        for row in group_rows {
            let id: Uuid = row.try_get("id")?;
            let kind_str: String = row.try_get("kind")?;
            let shared_interests: Vec<String> = row
                .try_get::<serde_json::Value, _>("shared_interests_json")
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let (member_ids, member_names) = members_by_group.remove(&id).unwrap_or_default();
            groups.push(SocialGroup {
                id,
                name: row.try_get("name")?,
                kind: SocialGroupKind::from_db_str(&kind_str),
                shared_interests,
                member_ids,
                member_names,
                leader_npc_id: row.try_get("leader_npc_id")?,
                leader_name: row.try_get("leader_name")?,
                cohesion: row.try_get("cohesion")?,
                internal_tension: row.try_get("internal_tension")?,
                created_at: row.try_get("created_at")?,
                history: ghist_by_group.remove(&id).unwrap_or_default(),
                dirty: false,
            });
        }

        let social_state = WorldSocialState {
            recent_interactions,
            social_events,
            rumors,
            groups,
            ..Default::default()
        };

        // Load Stage 2.3.1 per-NPC work profiles, skills, and daily duties (legacy-safe)
        let wp_rows = match sqlx::query(
            r#"
            SELECT npc_id, profession, role_title, workplace_name, workplace_district,
                   workplace_x, workplace_y, station_role, workplace_capacity,
                   shift_start_hour, shift_end_hour, break_start_hour, break_duration_minutes,
                   shift_cadence, shift_label, work_fatigue, shifts_completed_total,
                   duties_completed_today, last_work_date, active_duty_title
            FROM npc_work_profiles
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let skill_rows = match sqlx::query(
            r#"
            SELECT npc_id, skill_key, display_name, level, xp, mastery_tier
            FROM npc_work_skills
            WHERE world_id = $1
            ORDER BY level DESC, skill_key ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut skills_by_npc: HashMap<Uuid, Vec<SkillProgress>> = HashMap::new();
        for row in skill_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let tier_str: String = row.try_get("mastery_tier")?;
            skills_by_npc
                .entry(npc_id)
                .or_default()
                .push(SkillProgress {
                    skill_key: row.try_get("skill_key")?,
                    display_name: row.try_get("display_name")?,
                    level: row.try_get("level")?,
                    xp: row.try_get("xp")?,
                    mastery_tier: SkillMasteryTier::from_db_str(&tier_str),
                });
        }

        let duty_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, duty_key, title, target_hour, duration_minutes,
                   progress_minutes, completed_today, energy_cost, skill_key, skill_xp_reward
            FROM npc_work_duties
            WHERE world_id = $1
            ORDER BY target_hour ASC, duty_key ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut duties_by_npc: HashMap<Uuid, Vec<WorkDuty>> = HashMap::new();
        for row in duty_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let target_h: i16 = row.try_get("target_hour")?;
            let dur_m: i16 = row.try_get("duration_minutes")?;
            duties_by_npc.entry(npc_id).or_default().push(WorkDuty {
                id: row.try_get("id")?,
                duty_key: row.try_get("duty_key")?,
                title: row.try_get("title")?,
                target_hour: target_h.clamp(0, 23) as u8,
                duration_minutes: dur_m.max(1) as u16,
                progress_minutes: row.try_get("progress_minutes")?,
                completed_today: row.try_get("completed_today")?,
                energy_cost: row.try_get("energy_cost")?,
                skill_key: row.try_get("skill_key")?,
                skill_xp_reward: row.try_get("skill_xp_reward")?,
            });
        }

        let mut npc_work_profiles: HashMap<Uuid, DailyWorkProfile> =
            HashMap::with_capacity(wp_rows.len());
        for row in wp_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let prof_str: String = row.try_get("profession")?;
            let cad_str: String = row.try_get("shift_cadence")?;
            let wx: i32 = row.try_get("workplace_x")?;
            let wy: i32 = row.try_get("workplace_y")?;
            let cap: i16 = row.try_get("workplace_capacity")?;
            let s_start: i16 = row.try_get("shift_start_hour")?;
            let s_end: i16 = row.try_get("shift_end_hour")?;
            let b_start: i16 = row.try_get("break_start_hour")?;
            let b_dur: i16 = row.try_get("break_duration_minutes")?;
            let shifts_total: i32 = row.try_get("shifts_completed_total")?;
            let duties_done: i16 = row.try_get("duties_completed_today")?;

            let mut wp = DailyWorkProfile {
                profession: ProfessionKind::from_db_str(&prof_str),
                role_title: row.try_get("role_title")?,
                workplace: WorkplaceProfile {
                    name: row.try_get("workplace_name")?,
                    district: row.try_get("workplace_district")?,
                    location: GridCoord {
                        x: wx.max(0) as u32,
                        y: wy.max(0) as u32,
                    },
                    station_role: row.try_get("station_role")?,
                    capacity: cap.clamp(1, 64) as u8,
                },
                shift: WorkShift {
                    start_hour: s_start.clamp(0, 23) as u8,
                    end_hour: s_end.clamp(0, 23) as u8,
                    break_start_hour: b_start.clamp(0, 23) as u8,
                    break_duration_minutes: b_dur.max(0) as u16,
                    cadence: ShiftCadence::from_db_str(&cad_str),
                    label: row.try_get("shift_label")?,
                },
                skills: skills_by_npc.remove(&npc_id).unwrap_or_default(),
                duties: duties_by_npc.remove(&npc_id).unwrap_or_default(),
                work_fatigue: row.try_get("work_fatigue")?,
                shifts_completed_total: shifts_total.max(0) as u32,
                duties_completed_today: duties_done.max(0) as u16,
                last_work_date: row.try_get("last_work_date")?,
                active_duty_title: row.try_get("active_duty_title")?,
            };
            wp.clamp_all();
            npc_work_profiles.insert(npc_id, wp);
        }

        // Load Stage 2.3.2 & 2.3.3 per-NPC daily plans, ordered blocks & adaptations (legacy-safe)
        let (plan_rows, has_stage233_cols) = match sqlx::query(
            r#"
            SELECT npc_id, plan_date, generation_seed, focus_theme,
                   completed_blocks, rebuilt_count, adaptation_count,
                   last_adapted_hour, last_adaptation_reason,
                   to_jsonb(npc_daily_plans)->>'preferred_leisure_style' AS preferred_leisure_style
            FROM npc_daily_plans
            WHERE world_id = $1
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => (rows, true),
            Err(err) if is_legacy_schema_error(&err) => {
                match sqlx::query(
                    r#"
                    SELECT npc_id, plan_date, generation_seed, focus_theme,
                           completed_blocks, rebuilt_count
                    FROM npc_daily_plans
                    WHERE world_id = $1
                    "#,
                )
                .bind(world_id)
                .fetch_all(pool)
                .await
                {
                    Ok(rows) => (rows, false),
                    Err(e2) if is_legacy_schema_error(&e2) => (Vec::new(), false),
                    Err(e2) => return Err(e2.into()),
                }
            }
            Err(err) => return Err(err.into()),
        };

        let block_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, block_order, kind, title, start_hour, end_hour,
                   target_x, target_y, activity, priority, related_npc_id,
                   related_npc_name, reason, status
            FROM npc_daily_plan_blocks
            WHERE world_id = $1
            ORDER BY block_order ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let adapt_rows = match sqlx::query(
            r#"
            SELECT id, npc_id, trigger_kind, hour, summary, affected_block_order
            FROM npc_daily_plan_adaptations
            WHERE world_id = $1
            ORDER BY adaptation_order ASC
            "#,
        )
        .bind(world_id)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) if is_legacy_schema_error(&err) => Vec::new(),
            Err(err) => return Err(err.into()),
        };

        let mut blocks_by_npc: HashMap<Uuid, Vec<PlannedBlock>> = HashMap::new();
        for row in block_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let order_i16: i16 = row.try_get("block_order")?;
            let kind_str: String = row.try_get("kind")?;
            let start_h: i16 = row.try_get("start_hour")?;
            let end_h: i16 = row.try_get("end_hour")?;
            let tx: i32 = row.try_get("target_x")?;
            let ty: i32 = row.try_get("target_y")?;
            let act_str: String = row.try_get("activity")?;
            let status_str: String = row.try_get("status")?;
            blocks_by_npc.entry(npc_id).or_default().push(PlannedBlock {
                id: row.try_get("id")?,
                block_order: order_i16.clamp(0, 255) as u8,
                kind: PlanBlockKind::from_db_str(&kind_str),
                title: row.try_get("title")?,
                start_hour: start_h.clamp(0, 23) as u8,
                end_hour: end_h.clamp(0, 23) as u8,
                target_tile: GridCoord {
                    x: tx.max(0) as u32,
                    y: ty.max(0) as u32,
                },
                activity: NpcActivity::from_db_str(&act_str),
                priority: row.try_get("priority")?,
                related_npc_id: row.try_get("related_npc_id")?,
                related_npc_name: row.try_get("related_npc_name")?,
                reason: row.try_get("reason")?,
                status: PlanBlockStatus::from_db_str(&status_str),
            });
        }

        let mut adaptations_by_npc: HashMap<Uuid, Vec<PlanAdaptationRecord>> = HashMap::new();
        for row in adapt_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let trigger_str: String = row.try_get("trigger_kind")?;
            let hour_i16: i16 = row.try_get("hour")?;
            let affected_i16: Option<i16> = row.try_get("affected_block_order")?;
            adaptations_by_npc
                .entry(npc_id)
                .or_default()
                .push(PlanAdaptationRecord {
                    id: row.try_get("id")?,
                    trigger: PlanAdaptationTrigger::from_db_str(&trigger_str),
                    hour: hour_i16.clamp(0, 23) as u8,
                    summary: row.try_get("summary")?,
                    affected_block_order: affected_i16.map(|v| v.clamp(0, 255) as u8),
                });
        }

        let mut npc_daily_plans: HashMap<Uuid, DailyPlan> = HashMap::with_capacity(plan_rows.len());
        for row in plan_rows {
            let npc_id: Uuid = row.try_get("npc_id")?;
            let seed_i64: i64 = row.try_get("generation_seed")?;
            let completed_i16: i16 = row.try_get("completed_blocks")?;
            let rebuilt_i32: i32 = row.try_get("rebuilt_count")?;
            let (adaptation_count, last_adapted_hour, last_adaptation_reason) = if has_stage233_cols
            {
                let ac: i16 = row.try_get("adaptation_count")?;
                let lah: Option<i16> = row.try_get("last_adapted_hour")?;
                let lar: Option<String> = row.try_get("last_adaptation_reason")?;
                (ac.max(0) as u16, lah.map(|h| h.clamp(0, 23) as u8), lar)
            } else {
                (0, None, None)
            };
            // Pre-2.3.4 saves had only the public summary in the snapshot.
            // Prefer the normalized authoritative row, then recover a legacy summary.
            let style = if has_stage233_cols {
                row.try_get::<Option<String>, _>("preferred_leisure_style")?
                    .map(|value| LeisureStyle::from_db_str(&value))
            } else {
                None
            };
            let style = style
                .or_else(|| {
                    snapshot_json
                        .get("npcs")?
                        .as_array()?
                        .iter()
                        .find(|npc| {
                            npc.get("id")
                                .and_then(|v| v.as_str())
                                .and_then(|id| Uuid::parse_str(id).ok())
                                == Some(npc_id)
                        })?
                        .get("dailyPlanSummary")?
                        .get("preferredLeisureStyle")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                })
                .unwrap_or_default();
            let mut dp = DailyPlan {
                plan_date: row.try_get("plan_date")?,
                generation_seed: seed_i64 as u64,
                focus_theme: row.try_get("focus_theme")?,
                blocks: blocks_by_npc.remove(&npc_id).unwrap_or_default(),
                completed_blocks: completed_i16.max(0) as u16,
                rebuilt_count: rebuilt_i32.max(0) as u32,
                adaptation_count,
                last_adapted_hour,
                last_adaptation_reason,
                adaptations: adaptations_by_npc.remove(&npc_id).unwrap_or_default(),
                preferred_leisure_style: style,
            };
            dp.clamp_all();
            npc_daily_plans.insert(npc_id, dp);
        }

        let snap_npcs = snapshot_json
            .get("npcs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut npcs = Vec::with_capacity(npc_rows.len());
        for (idx, row) in npc_rows.into_iter().enumerate() {
            let id: Uuid = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let activity_str: String = row.try_get("activity")?;
            let extra = snap_npcs
                .iter()
                .find(|v| v.get("id").and_then(|x| x.as_str()) == Some(&id.to_string()));
            let role_from_snap = extra
                .and_then(|v| v.get("role").and_then(|r| r.as_str()))
                .unwrap_or("Resident")
                .to_string();
            let appearance_seed = extra
                .and_then(|v| v.get("appearanceSeed").and_then(|s| s.as_u64()))
                .map(|s| s as u32)
                .unwrap_or((idx as u32) + 1);

            let (
                first_name,
                last_name,
                age,
                gender,
                biography,
                appearance_summary,
                role,
                home_name,
                workplace_name,
                personality,
                needs,
                current_goal,
                mood,
                identity,
                psychological_profile,
                emotional_state,
            ) = if let Some(prow) = profiles_by_id.get(&id) {
                let g_str: String = prow.try_get("gender")?;
                let gender = if g_str == "Female" {
                    NpcGender::Female
                } else {
                    NpcGender::Male
                };
                let p_val: serde_json::Value = prow.try_get("personality_json")?;
                let n_val: serde_json::Value = prow.try_get("needs_json")?;
                let personality: Personality = serde_json::from_value(p_val)?;
                let needs: NpcNeeds = serde_json::from_value(n_val)?;
                let age_i16: i16 = prow.try_get("age")?;

                // Stage 2.1 optional JSONB columns — default cleanly on legacy Stage 2.0 rows (`{}`)
                let identity: NpcIdentity = prow
                    .try_get::<serde_json::Value, _>("identity_json")
                    .ok()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                let psychological_profile: PsychologicalProfile = prow
                    .try_get::<serde_json::Value, _>("psychological_profile_json")
                    .ok()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                let emotional_state: EmotionalState = prow
                    .try_get::<serde_json::Value, _>("emotional_state_json")
                    .ok()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();

                (
                    prow.try_get::<String, _>("first_name")?,
                    prow.try_get::<String, _>("last_name")?,
                    age_i16.clamp(1, 120) as u8,
                    gender,
                    prow.try_get::<String, _>("biography")?,
                    prow.try_get::<String, _>("appearance_summary")?,
                    prow.try_get::<String, _>("profession")?,
                    prow.try_get::<String, _>("home_name")?,
                    prow.try_get::<String, _>("workplace_name")?,
                    personality,
                    needs,
                    prow.try_get::<String, _>("current_goal")?,
                    prow.try_get::<f32, _>("mood")?,
                    identity,
                    psychological_profile,
                    emotional_state,
                )
            } else {
                // Legacy Stage 1 save: leave Stage 2.0/2.1 profile fields empty so
                // `hydrate_npcs_from_states_with_schedules` backfills canonical archetypes.
                (
                    String::new(),
                    String::new(),
                    28,
                    NpcGender::Male,
                    String::new(),
                    String::new(),
                    role_from_snap,
                    String::new(),
                    String::new(),
                    Personality::default(),
                    NpcNeeds::default(),
                    String::new(),
                    0.0,
                    NpcIdentity::default(),
                    PsychologicalProfile::default(),
                    EmotionalState::default(),
                )
            };

            // Combine persisted long-term memories with any short-term memories captured in snapshot_json
            let mut combined_memories = memories_by_npc.remove(&id).unwrap_or_default();
            if let Some(snap_mems) = extra
                .and_then(|v| v.get("recentMemories"))
                .and_then(|v| serde_json::from_value::<Vec<MemoryEntry>>(v.clone()).ok())
            {
                for mut sm in snap_mems {
                    if sm.importance < crate::domain::memory::LONG_TERM_IMPORTANCE_THRESHOLD
                        && !combined_memories.iter().any(|m| m.id == sm.id)
                    {
                        sm.persisted = false;
                        combined_memories.push(sm);
                    }
                }
            }

            let semantic_memories = combined_memories
                .iter()
                .filter(|m| m.layer == MemoryLayer::Semantic)
                .cloned()
                .collect();
            let procedural_memories = combined_memories
                .iter()
                .filter(|m| m.layer == MemoryLayer::Procedural)
                .cloned()
                .collect();

            npcs.push(NpcState {
                id,
                name,
                role,
                position_x: row.try_get("position_x")?,
                position_y: row.try_get("position_y")?,
                current_activity: NpcActivity::from_db_str(&activity_str),
                destination_x: row.try_get("destination_x")?,
                destination_y: row.try_get("destination_y")?,
                appearance_seed,
                first_name,
                last_name,
                age,
                gender,
                biography,
                appearance_summary,
                home_name,
                workplace_name,
                personality,
                needs,
                current_goal,
                mood,
                recent_memories: combined_memories,
                relationships: rels_by_npc.remove(&id).unwrap_or_default(),
                schedule: npc_schedules.get(&id).cloned().unwrap_or_default(),
                identity,
                psychological_profile,
                emotional_state,
                personality_history: history_by_npc.remove(&id).unwrap_or_default(),
                autobiography: autobio_by_npc.remove(&id).unwrap_or_default(),
                semantic_memories,
                procedural_memories,
                reputation: rep_by_npc.remove(&id).unwrap_or_default(),
                known_information: info_by_npc.remove(&id).unwrap_or_default(),
                recent_interactions: interactions_by_npc.remove(&id).unwrap_or_default(),
                social_groups: social_state.memberships_for_npc(id),
                work_summary: npc_work_profiles.get(&id).map(|wp| wp.to_summary_view()),
                daily_plan_summary: npc_daily_plans.get(&id).map(|dp| dp.to_summary_view(None)),
            });
        }

        Ok(LoadedWorldRecord {
            metadata,
            owner_session_id,
            world_time,
            clock_speed: clock_speed.clamp(0, 10) as u8,
            paused,
            revision,
            last_saved_at,
            player,
            npcs,
            npc_schedules,
            social_state,
            npc_personal_opinions: opinions_by_npc,
            npc_work_profiles,
            npc_daily_plans,
        })
    }
}
