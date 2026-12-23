use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::npc::{NpcAgent, NpcGender};
use crate::domain::player::PlayerState;
use crate::domain::social::WorldSocialState;
use crate::domain::world::SaveResult;
use crate::persistence::database::PersistenceError;

pub struct SaveRepository;

impl SaveRepository {
    /// Atomically persists the full world state in a single PostgreSQL transaction.
    /// Uses row-level locking on `worlds` + monotonic `world_revision` to prevent stale overwrites.
    /// Stage 2.1: persists `npc_profiles` (including identity, psychological profile & emotions),
    /// enriched multi-layer `npc_memories` (ON CONFLICT DO UPDATE for reinforced entries),
    /// `npc_personality_history`, `npc_autobiography`, and directed `npc_relationships`.
    #[allow(clippy::too_many_arguments)]
    pub async fn save_snapshot_transactional(
        pool: &PgPool,
        world_id: Uuid,
        world_time: &str,
        clock_speed: u8,
        paused: bool,
        expected_revision: Option<i64>,
        player: &PlayerState,
        npcs: &[NpcAgent],
        social_state: &WorldSocialState,
        snapshot_json: &serde_json::Value,
    ) -> Result<SaveResult, PersistenceError> {
        let mut tx = pool.begin().await?;

        // Lock parent world row to serialize concurrent snapshot writes
        let exists =
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM worlds WHERE id = $1 FOR UPDATE")
                .bind(world_id)
                .fetch_optional(&mut *tx)
                .await?;

        if exists.is_none() {
            tx.rollback().await?;
            return Err(PersistenceError::NotFound(world_id));
        }

        let current_revision: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(world_revision), 0) FROM world_snapshots WHERE world_id = $1",
        )
        .bind(world_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(expected) = expected_revision {
            if expected != current_revision {
                tx.rollback().await?;
                return Err(PersistenceError::RevisionConflict {
                    expected,
                    actual: current_revision,
                });
            }
        }

        let next_revision = current_revision + 1;
        let snapshot_id = Uuid::new_v4();
        let saved_at = Utc::now();

        sqlx::query(
            r#"
            INSERT INTO world_snapshots
                (id, world_id, world_time, clock_speed, paused, world_revision, snapshot_json, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(snapshot_id)
        .bind(world_id)
        .bind(world_time)
        .bind(clock_speed as i16)
        .bind(paused)
        .bind(next_revision)
        .bind(snapshot_json)
        .bind(saved_at)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO player_states (id, world_id, name, position_x, position_y, direction, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (world_id) DO UPDATE SET
                name = EXCLUDED.name,
                position_x = EXCLUDED.position_x,
                position_y = EXCLUDED.position_y,
                direction = EXCLUDED.direction,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(player.id)
        .bind(world_id)
        .bind(&player.name)
        .bind(player.position.x)
        .bind(player.position.y)
        .bind(player.direction)
        .bind(saved_at)
        .execute(&mut *tx)
        .await?;

        // Pass 1: selective upsert of dirty npc_states and npc_profiles (avoids unnecessary DB writes at 100-1000 NPCs)
        for agent in npcs {
            let npc = &agent.state;
            if agent.dirty.position_or_activity || agent.dirty.profile_or_needs {
                sqlx::query(
                    r#"
                    INSERT INTO npc_states
                        (id, world_id, name, position_x, position_y, activity, destination_x, destination_y, updated_at)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                    ON CONFLICT (id) DO UPDATE SET
                        position_x = EXCLUDED.position_x,
                        position_y = EXCLUDED.position_y,
                        activity = EXCLUDED.activity,
                        destination_x = EXCLUDED.destination_x,
                        destination_y = EXCLUDED.destination_y,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(npc.id)
                .bind(world_id)
                .bind(&npc.name)
                .bind(npc.position_x)
                .bind(npc.position_y)
                .bind(npc.current_activity.as_db_str())
                .bind(npc.destination_x)
                .bind(npc.destination_y)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }

            if !agent.dirty.profile_or_needs {
                continue;
            }

            // Persist Stage 2.0 + Stage 2.1 profile, personality, needs, identity, psych profile & emotions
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
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20)
                ON CONFLICT (npc_id) DO UPDATE SET
                    first_name = EXCLUDED.first_name,
                    last_name = EXCLUDED.last_name,
                    age = EXCLUDED.age,
                    gender = EXCLUDED.gender,
                    biography = EXCLUDED.biography,
                    appearance_summary = EXCLUDED.appearance_summary,
                    profession = EXCLUDED.profession,
                    home_name = EXCLUDED.home_name,
                    workplace_name = EXCLUDED.workplace_name,
                    personality_json = EXCLUDED.personality_json,
                    needs_json = EXCLUDED.needs_json,
                    current_goal = EXCLUDED.current_goal,
                    mood = EXCLUDED.mood,
                    schedule_json = EXCLUDED.schedule_json,
                    identity_json = EXCLUDED.identity_json,
                    psychological_profile_json = EXCLUDED.psychological_profile_json,
                    emotional_state_json = EXCLUDED.emotional_state_json,
                    updated_at = EXCLUDED.updated_at
                "#,
            )
            .bind(npc.id)
            .bind(world_id)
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
            .bind(saved_at)
            .execute(&mut *tx)
            .await?;
        }

        // Pass 2: selective long-term memory upserts, personality history, autobiography & directed relationships
        for agent in npcs {
            let npc = &agent.state;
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
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
                    ON CONFLICT (id) DO UPDATE SET
                        world_time = EXCLUDED.world_time,
                        importance = EXCLUDED.importance,
                        emotional_impact = EXCLUDED.emotional_impact,
                        strength = EXCLUDED.strength,
                        reinforcement_count = EXCLUDED.reinforcement_count,
                        last_recalled_time = EXCLUDED.last_recalled_time
                    "#,
                )
                .bind(mem.id)
                .bind(world_id)
                .bind(npc.id)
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
                .bind(saved_at)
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
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(rec.id)
                .bind(world_id)
                .bind(npc.id)
                .bind(&rec.world_time)
                .bind(&rec.trait_name)
                .bind(rec.old_value)
                .bind(rec.new_value)
                .bind(rec.delta)
                .bind(&rec.reason)
                .bind(saved_at)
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
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(entry.id)
                .bind(world_id)
                .bind(npc.id)
                .bind(&entry.world_time)
                .bind(entry.category.as_db_str())
                .bind(&entry.title)
                .bind(&entry.description)
                .bind(entry.related_npc_id)
                .bind(entry.significance)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }

            if agent.dirty.relationships {
                for rel in &agent.relationship_book.entries {
                    if rel.target_npc_id == npc.id {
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
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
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
                    .bind(world_id)
                    .bind(npc.id)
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
                    .bind(saved_at)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            // Stage 2.2: persist pending non-omniscient NPC knowledge items
            for info in agent.knowledge.pending_unpersisted() {
                sqlx::query(
                    r#"
                    INSERT INTO npc_information (
                        id, world_id, npc_id, event_id, subject_npc_id, subject_name,
                        topic, content, source_kind, received_from_npc_id, received_from_name,
                        received_at, reliability, transmission_count, distortion_level,
                        emotional_tone, verification_status, is_eyewitness, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
                    ON CONFLICT (id) DO UPDATE SET
                        reliability = EXCLUDED.reliability,
                        transmission_count = EXCLUDED.transmission_count,
                        distortion_level = EXCLUDED.distortion_level,
                        verification_status = EXCLUDED.verification_status,
                        is_eyewitness = EXCLUDED.is_eyewitness
                    "#,
                )
                .bind(info.id)
                .bind(world_id)
                .bind(npc.id)
                .bind(info.event_id)
                .bind(info.subject_npc_id)
                .bind(&info.subject_name)
                .bind(&info.topic)
                .bind(&info.content)
                .bind(info.source_kind.as_db_str())
                .bind(info.received_from_npc_id)
                .bind(&info.received_from_name)
                .bind(&info.received_at)
                .bind(info.reliability)
                .bind(info.transmission_count as i32)
                .bind(info.distortion_level)
                .bind(info.emotional_tone)
                .bind(info.verification_status.as_db_str())
                .bind(info.is_eyewitness)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }

            // Stage 2.2: persist multi-layer reputation & observer-specific personal opinions
            if agent.dirty.reputation {
                let deeds_json = serde_json::to_value(&agent.reputation.known_deeds)?;
                let opinions_json = serde_json::to_value(&agent.personal_opinions)?;
                sqlx::query(
                    r#"
                    INSERT INTO npc_reputation (
                        npc_id, world_id, personal_reputation, acquaintance_reputation,
                        professional_reputation, public_reputation, known_deeds_json,
                        personal_opinions_json, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                    ON CONFLICT (npc_id) DO UPDATE SET
                        personal_reputation = EXCLUDED.personal_reputation,
                        acquaintance_reputation = EXCLUDED.acquaintance_reputation,
                        professional_reputation = EXCLUDED.professional_reputation,
                        public_reputation = EXCLUDED.public_reputation,
                        known_deeds_json = EXCLUDED.known_deeds_json,
                        personal_opinions_json = EXCLUDED.personal_opinions_json,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(npc.id)
                .bind(world_id)
                .bind(agent.reputation.personal_reputation)
                .bind(agent.reputation.acquaintance_reputation)
                .bind(agent.reputation.professional_reputation)
                .bind(agent.reputation.public_reputation)
                .bind(deeds_json)
                .bind(opinions_json)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }

            // Stage 2.3.1: persist authoritative profession, shift, workplace, skills & daily duties
            if agent.dirty.work_profile && !agent.work_profile.is_uninitialized() {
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
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22)
                    ON CONFLICT (npc_id) DO UPDATE SET
                        profession = EXCLUDED.profession,
                        role_title = EXCLUDED.role_title,
                        workplace_name = EXCLUDED.workplace_name,
                        workplace_district = EXCLUDED.workplace_district,
                        workplace_x = EXCLUDED.workplace_x,
                        workplace_y = EXCLUDED.workplace_y,
                        station_role = EXCLUDED.station_role,
                        workplace_capacity = EXCLUDED.workplace_capacity,
                        shift_start_hour = EXCLUDED.shift_start_hour,
                        shift_end_hour = EXCLUDED.shift_end_hour,
                        break_start_hour = EXCLUDED.break_start_hour,
                        break_duration_minutes = EXCLUDED.break_duration_minutes,
                        shift_cadence = EXCLUDED.shift_cadence,
                        shift_label = EXCLUDED.shift_label,
                        work_fatigue = EXCLUDED.work_fatigue,
                        shifts_completed_total = EXCLUDED.shifts_completed_total,
                        duties_completed_today = EXCLUDED.duties_completed_today,
                        last_work_date = EXCLUDED.last_work_date,
                        active_duty_title = EXCLUDED.active_duty_title,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(npc.id)
                .bind(world_id)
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
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;

                for skill in &wp.skills {
                    sqlx::query(
                        r#"
                        INSERT INTO npc_work_skills (
                            npc_id, world_id, skill_key, display_name, level, xp, mastery_tier, updated_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                        ON CONFLICT (npc_id, skill_key) DO UPDATE SET
                            display_name = EXCLUDED.display_name,
                            level = EXCLUDED.level,
                            xp = EXCLUDED.xp,
                            mastery_tier = EXCLUDED.mastery_tier,
                            updated_at = EXCLUDED.updated_at
                        "#,
                    )
                    .bind(npc.id)
                    .bind(world_id)
                    .bind(&skill.skill_key)
                    .bind(&skill.display_name)
                    .bind(skill.level)
                    .bind(skill.xp)
                    .bind(skill.mastery_tier.as_db_str())
                    .bind(saved_at)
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
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                        ON CONFLICT (npc_id, duty_key) DO UPDATE SET
                            title = EXCLUDED.title,
                            target_hour = EXCLUDED.target_hour,
                            duration_minutes = EXCLUDED.duration_minutes,
                            progress_minutes = EXCLUDED.progress_minutes,
                            completed_today = EXCLUDED.completed_today,
                            energy_cost = EXCLUDED.energy_cost,
                            skill_key = EXCLUDED.skill_key,
                            skill_xp_reward = EXCLUDED.skill_xp_reward,
                            updated_at = EXCLUDED.updated_at
                        "#,
                    )
                    .bind(duty.id)
                    .bind(npc.id)
                    .bind(world_id)
                    .bind(&duty.duty_key)
                    .bind(&duty.title)
                    .bind(duty.target_hour as i16)
                    .bind(duty.duration_minutes as i16)
                    .bind(duty.progress_minutes)
                    .bind(duty.completed_today)
                    .bind(duty.energy_cost)
                    .bind(&duty.skill_key)
                    .bind(duty.skill_xp_reward)
                    .bind(saved_at)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            // Stage 2.3.2 & 2.3.3: persist authoritative DailyPlan, PlannedBlocks & bounded adaptations
            if agent.dirty.daily_plan && !agent.daily_plan.is_uninitialized() {
                let dp = &agent.daily_plan;
                sqlx::query(
                    r#"
                    INSERT INTO npc_daily_plans (
                        npc_id, world_id, plan_date, generation_seed, focus_theme,
                        completed_blocks, rebuilt_count, adaptation_count,
                        last_adapted_hour, last_adaptation_reason, preferred_leisure_style, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                    ON CONFLICT (npc_id) DO UPDATE SET
                        plan_date = EXCLUDED.plan_date,
                        generation_seed = EXCLUDED.generation_seed,
                        focus_theme = EXCLUDED.focus_theme,
                        completed_blocks = EXCLUDED.completed_blocks,
                        rebuilt_count = EXCLUDED.rebuilt_count,
                        adaptation_count = EXCLUDED.adaptation_count,
                        last_adapted_hour = EXCLUDED.last_adapted_hour,
                        last_adaptation_reason = EXCLUDED.last_adaptation_reason,
                        preferred_leisure_style = EXCLUDED.preferred_leisure_style,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(npc.id)
                .bind(world_id)
                .bind(&dp.plan_date)
                .bind(dp.generation_seed as i64)
                .bind(&dp.focus_theme)
                .bind(dp.completed_blocks as i16)
                .bind(dp.rebuilt_count as i32)
                .bind(dp.adaptation_count as i16)
                .bind(dp.last_adapted_hour.map(|h| h as i16))
                .bind(&dp.last_adaptation_reason)
                .bind(dp.preferred_leisure_style.as_db_str())
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query("DELETE FROM npc_daily_plan_blocks WHERE npc_id = $1")
                    .bind(npc.id)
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
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
                        ON CONFLICT (npc_id, block_order) DO UPDATE SET
                            id = EXCLUDED.id,
                            kind = EXCLUDED.kind,
                            title = EXCLUDED.title,
                            start_hour = EXCLUDED.start_hour,
                            end_hour = EXCLUDED.end_hour,
                            target_x = EXCLUDED.target_x,
                            target_y = EXCLUDED.target_y,
                            activity = EXCLUDED.activity,
                            priority = EXCLUDED.priority,
                            related_npc_id = EXCLUDED.related_npc_id,
                            related_npc_name = EXCLUDED.related_npc_name,
                            reason = EXCLUDED.reason,
                            status = EXCLUDED.status,
                            updated_at = EXCLUDED.updated_at
                        "#,
                    )
                    .bind(block.id)
                    .bind(npc.id)
                    .bind(world_id)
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
                    .bind(saved_at)
                    .execute(&mut *tx)
                    .await?;
                }

                sqlx::query("DELETE FROM npc_daily_plan_adaptations WHERE npc_id = $1")
                    .bind(npc.id)
                    .execute(&mut *tx)
                    .await?;

                for (idx, adapt) in dp
                    .adaptations
                    .iter()
                    .take(crate::domain::daily_life::MAX_DAILY_PLAN_ADAPTATIONS as usize)
                    .enumerate()
                {
                    sqlx::query(
                        r#"
                        INSERT INTO npc_daily_plan_adaptations (
                            id, npc_id, world_id, adaptation_order, trigger_kind,
                            hour, summary, affected_block_order, created_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                        ON CONFLICT (npc_id, adaptation_order) DO UPDATE SET
                            id = EXCLUDED.id,
                            trigger_kind = EXCLUDED.trigger_kind,
                            hour = EXCLUDED.hour,
                            summary = EXCLUDED.summary,
                            affected_block_order = EXCLUDED.affected_block_order,
                            created_at = EXCLUDED.created_at
                        "#,
                    )
                    .bind(adapt.id)
                    .bind(npc.id)
                    .bind(world_id)
                    .bind(idx as i16)
                    .bind(adapt.trigger.as_db_str())
                    .bind(adapt.hour as i16)
                    .bind(&adapt.summary)
                    .bind(adapt.affected_block_order.map(|v| v as i16))
                    .bind(saved_at)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        // Pass 3: Stage 2.2 world-level social interactions, events, rumors & emergent social groups
        for rec in social_state
            .recent_interactions
            .iter()
            .filter(|r| !r.persisted)
        {
            sqlx::query(
                r#"
                INSERT INTO social_interactions (
                    id, world_id, initiator_id, recipient_id, initiator_name, recipient_name,
                    kind, reason, context, world_time, location_name, outcome, summary,
                    initiator_trust_delta, recipient_trust_delta,
                    initiator_friendship_delta, recipient_friendship_delta, created_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
                ON CONFLICT (id) DO NOTHING
                "#,
            )
            .bind(rec.id)
            .bind(world_id)
            .bind(rec.initiator_id)
            .bind(rec.recipient_id)
            .bind(&rec.initiator_name)
            .bind(&rec.recipient_name)
            .bind(rec.kind.as_db_str())
            .bind(&rec.reason)
            .bind(&rec.context)
            .bind(&rec.world_time)
            .bind(&rec.location_name)
            .bind(rec.outcome.as_db_str())
            .bind(&rec.summary)
            .bind(rec.initiator_trust_delta)
            .bind(rec.recipient_trust_delta)
            .bind(rec.initiator_friendship_delta)
            .bind(rec.recipient_friendship_delta)
            .bind(saved_at)
            .execute(&mut *tx)
            .await?;
        }

        for ev in social_state.social_events.iter().filter(|e| !e.persisted) {
            sqlx::query(
                r#"
                INSERT INTO social_events (
                    id, world_id, kind, world_time, location_name,
                    primary_npc_id, primary_npc_name, secondary_npc_id, secondary_npc_name,
                    group_id, summary, emotional_impact, created_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                ON CONFLICT (id) DO NOTHING
                "#,
            )
            .bind(ev.id)
            .bind(world_id)
            .bind(ev.kind.as_db_str())
            .bind(&ev.world_time)
            .bind(&ev.location_name)
            .bind(ev.primary_npc_id)
            .bind(&ev.primary_npc_name)
            .bind(ev.secondary_npc_id)
            .bind(&ev.secondary_npc_name)
            .bind(ev.group_id)
            .bind(&ev.summary)
            .bind(ev.emotional_impact)
            .bind(saved_at)
            .execute(&mut *tx)
            .await?;
        }

        for rumor in &social_state.rumors {
            if !rumor.persisted {
                sqlx::query(
                    r#"
                    INSERT INTO rumors (
                        id, world_id, source_event_id, origin_npc_id, origin_npc_name,
                        subject_npc_id, subject_name, topic, original_claim, current_claim,
                        reliability, emotional_tone, spread_count, max_spread,
                        verification_status, created_at, last_spread_at, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
                    ON CONFLICT (id) DO UPDATE SET
                        current_claim = EXCLUDED.current_claim,
                        reliability = EXCLUDED.reliability,
                        emotional_tone = EXCLUDED.emotional_tone,
                        spread_count = EXCLUDED.spread_count,
                        verification_status = EXCLUDED.verification_status,
                        last_spread_at = EXCLUDED.last_spread_at,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(rumor.id)
                .bind(world_id)
                .bind(rumor.source_event_id)
                .bind(rumor.origin_npc_id)
                .bind(&rumor.origin_npc_name)
                .bind(rumor.subject_npc_id)
                .bind(&rumor.subject_name)
                .bind(&rumor.topic)
                .bind(&rumor.original_claim)
                .bind(&rumor.current_claim)
                .bind(rumor.reliability)
                .bind(rumor.emotional_tone)
                .bind(rumor.spread_count as i32)
                .bind(rumor.max_spread as i32)
                .bind(rumor.verification_status.as_db_str())
                .bind(&rumor.created_at)
                .bind(&rumor.last_spread_at)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }
            for tx_rec in rumor.transmissions.iter().filter(|t| !t.persisted) {
                sqlx::query(
                    r#"
                    INSERT INTO rumor_transmissions (
                        id, world_id, rumor_id, from_npc_id, from_name,
                        to_npc_id, to_name, world_time, accepted, distorted,
                        reliability_after, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(tx_rec.id)
                .bind(world_id)
                .bind(rumor.id)
                .bind(tx_rec.from_npc_id)
                .bind(&tx_rec.from_name)
                .bind(tx_rec.to_npc_id)
                .bind(&tx_rec.to_name)
                .bind(&tx_rec.world_time)
                .bind(tx_rec.accepted)
                .bind(tx_rec.distorted)
                .bind(tx_rec.reliability_after)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }
        }

        for group in &social_state.groups {
            if group.dirty {
                let interests_json = serde_json::to_value(&group.shared_interests)?;
                sqlx::query(
                    r#"
                    INSERT INTO social_groups (
                        id, world_id, name, kind, shared_interests_json,
                        leader_npc_id, leader_name, cohesion, internal_tension,
                        created_at, updated_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                    ON CONFLICT (id) DO UPDATE SET
                        name = EXCLUDED.name,
                        shared_interests_json = EXCLUDED.shared_interests_json,
                        leader_npc_id = EXCLUDED.leader_npc_id,
                        leader_name = EXCLUDED.leader_name,
                        cohesion = EXCLUDED.cohesion,
                        internal_tension = EXCLUDED.internal_tension,
                        updated_at = EXCLUDED.updated_at
                    "#,
                )
                .bind(group.id)
                .bind(world_id)
                .bind(&group.name)
                .bind(group.kind.as_db_str())
                .bind(interests_json)
                .bind(group.leader_npc_id)
                .bind(&group.leader_name)
                .bind(group.cohesion)
                .bind(group.internal_tension)
                .bind(&group.created_at)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;

                sqlx::query("DELETE FROM social_group_members WHERE group_id = $1")
                    .bind(group.id)
                    .execute(&mut *tx)
                    .await?;

                for (idx, &member_id) in group.member_ids.iter().enumerate() {
                    let m_name = group
                        .member_names
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| "Житель".to_string());
                    sqlx::query(
                        r#"
                        INSERT INTO social_group_members (group_id, npc_id, world_id, npc_name, joined_at)
                        VALUES ($1, $2, $3, $4, $5)
                        ON CONFLICT (group_id, npc_id) DO NOTHING
                        "#,
                    )
                    .bind(group.id)
                    .bind(member_id)
                    .bind(world_id)
                    .bind(m_name)
                    .bind(saved_at)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            for h in group.history.iter().filter(|e| !e.persisted) {
                sqlx::query(
                    r#"
                    INSERT INTO social_group_history (
                        id, group_id, world_id, world_time, event_type, summary, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7)
                    ON CONFLICT (id) DO NOTHING
                    "#,
                )
                .bind(h.id)
                .bind(group.id)
                .bind(world_id)
                .bind(&h.world_time)
                .bind(&h.event_type)
                .bind(&h.summary)
                .bind(saved_at)
                .execute(&mut *tx)
                .await?;
            }
        }

        sqlx::query("UPDATE worlds SET updated_at = $2 WHERE id = $1")
            .bind(world_id)
            .bind(saved_at)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(SaveResult {
            snapshot_id,
            world_id,
            revision: next_revision,
            saved_at,
        })
    }
}
