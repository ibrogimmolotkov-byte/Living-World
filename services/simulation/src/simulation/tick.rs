use chrono::Timelike;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::clock::SimulationClock;
use crate::domain::map::WorldMap;
use crate::domain::memory::MemoryEntry;
use crate::domain::npc::{NpcActivity, NpcAgent, NpcState};
use crate::domain::player::{GridCoord, MovementState, PlayerState};
use crate::domain::social::WorldSocialState;
use crate::simulation::decision_engine::WorldEventKind;
use crate::simulation::movement::step_along_path;
use crate::simulation::npc_scheduler::update_npc_autonomous_with_overflow;
use crate::simulation::social_engine::{
    evaluate_social_groups, execute_social_interaction_with_overflow,
};
use crate::simulation::update_scheduler::prepare_npc_step;

const SPATIAL_CELL_SIZE: f32 = 8.0;
/// Bounded per-tick non-blocking retry budget so retry processing never stalls the 10Hz tick loop.
pub const MAX_MEMORY_RETRIES_PER_TICK: usize = 4;

pub struct TickOutcome {
    pub clock_changed: bool,
    pub player_changed: bool,
    pub changed_npcs: Vec<NpcState>,
    /// Newly overflowed memories produced during this tick (forwarded to durable WAL by engine).
    pub overflow_memories: Vec<(Uuid, MemoryEntry)>,
    /// Count of previously deferred/overflowed memories admitted via `retry_push_long_term()` this tick.
    pub retried_memory_count: usize,
}

fn cell_for(x: f32, y: f32) -> (i32, i32) {
    (
        (x / SPATIAL_CELL_SIZE).floor() as i32,
        (y / SPATIAL_CELL_SIZE).floor() as i32,
    )
}

/// Runs one authoritative Stage 2.1 simulation step driven by server game time.
/// Uses multi-frequency NPC scheduling (Active / Nearby / Background), an O(N) spatial hash
/// grid for neighbor & encounter queries, and personality-driven autonomous encounters.
pub fn execute_tick(
    clock: &mut SimulationClock,
    map: &WorldMap,
    player: &mut PlayerState,
    npcs: &mut [NpcAgent],
    real_delta_seconds: f64,
    tick_counter: u64,
) -> TickOutcome {
    execute_tick_with_event(
        clock,
        map,
        player,
        npcs,
        real_delta_seconds,
        tick_counter,
        WorldEventKind::Calm,
    )
}

pub fn execute_tick_with_event(
    clock: &mut SimulationClock,
    map: &WorldMap,
    player: &mut PlayerState,
    npcs: &mut [NpcAgent],
    real_delta_seconds: f64,
    tick_counter: u64,
    active_event: WorldEventKind,
) -> TickOutcome {
    let mut ephemeral_social = WorldSocialState::default();
    execute_tick_full(
        clock,
        map,
        player,
        npcs,
        &mut ephemeral_social,
        real_delta_seconds,
        tick_counter,
        active_event,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn execute_tick_full(
    clock: &mut SimulationClock,
    map: &WorldMap,
    player: &mut PlayerState,
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    real_delta_seconds: f64,
    tick_counter: u64,
    active_event: WorldEventKind,
) -> TickOutcome {
    let prev_minute = clock.current_datetime().minute();
    let prev_hour = clock.current_datetime().hour();
    let game_seconds = clock.advance(real_delta_seconds);

    if game_seconds <= 0.0 {
        return TickOutcome {
            clock_changed: false,
            player_changed: false,
            changed_npcs: Vec::new(),
            overflow_memories: Vec::new(),
            retried_memory_count: 0,
        };
    }

    let clock_changed = clock.current_datetime().minute() != prev_minute
        || clock.current_datetime().hour() != prev_hour;
    let tick_game_minutes = (game_seconds / 60.0) as f32;
    let movement_delta = (real_delta_seconds as f32) * (clock.speed().max(1) as f32);

    // 1. Update player along A* path
    let mut player_changed = false;
    if !player.path.is_empty() {
        let player_speed_tiles_per_sec = 3.8f32;
        let (moved, dir) = step_along_path(
            &mut player.position,
            &mut player.path,
            player_speed_tiles_per_sec * movement_delta,
        );
        if moved {
            player.direction = dir;
            player.movement_state = if player.path.is_empty() {
                MovementState::Idle
            } else {
                MovementState::Walking
            };
            player_changed = true;
        }
    } else if player.movement_state != MovementState::Idle {
        player.movement_state = MovementState::Idle;
        player_changed = true;
    }

    // Build O(N) spatial hash grid once per tick for scalable neighbor & encounter queries (20..1000+ NPCs)
    let positions: Vec<(Uuid, f32, f32, NpcActivity)> = npcs
        .iter()
        .map(|n| {
            (
                n.state.id,
                n.state.position_x,
                n.state.position_y,
                n.state.current_activity,
            )
        })
        .collect();

    let mut spatial_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(npcs.len());
    for (idx, &(_, x, y, act)) in positions.iter().enumerate() {
        if act != NpcActivity::Sleeping {
            spatial_grid.entry(cell_for(x, y)).or_default().push(idx);
        }
    }

    // 2. Multi-frequency autonomous NPC updates
    let current_hour = clock.current_datetime().hour() as u8;
    let world_time = clock.iso_string();
    let mut changed_flags = vec![false; npcs.len()];
    let mut overflow_memories: Vec<(Uuid, MemoryEntry)> = Vec::new();
    let mut retried_memory_count: usize = 0;

    // 1b. Non-blocking bounded retry pass for queued overflow memories (O(1) fast path when empty)
    if !social_state.pending_memory_retries.is_empty() {
        let attempts = social_state
            .pending_memory_retries
            .len()
            .min(MAX_MEMORY_RETRIES_PER_TICK);
        for _ in 0..attempts {
            if let Some((npc_id, entry)) = social_state.pending_memory_retries.pop_front() {
                if let Some((idx, agent)) = npcs
                    .iter_mut()
                    .enumerate()
                    .find(|(_, n)| n.state.id == npc_id)
                {
                    match agent.memory.retry_push_long_term(entry) {
                        Ok(_) => {
                            agent.mark_memories_dirty();
                            changed_flags[idx] = true;
                            retried_memory_count += 1;
                        }
                        Err(err) => {
                            // Keep queued for retry after next PostgreSQL save; do not block tick.
                            if let Err(full_err) =
                                social_state.enqueue_memory_retry(npc_id, *err.entry)
                            {
                                overflow_memories.push((full_err.npc_id, *full_err.entry));
                            }
                        }
                    }
                }
            }
        }
    }

    for (idx, agent) in npcs.iter_mut().enumerate() {
        let Some(elapsed_game_min) =
            prepare_npc_step(agent, player.position, tick_counter, idx, tick_game_minutes)
        else {
            continue;
        };

        let tier_mult = match agent.sim_tier {
            crate::domain::npc::SimulationTier::Active => 1.0,
            crate::domain::npc::SimulationTier::Nearby => 3.0,
            crate::domain::npc::SimulationTier::Background => 8.0,
        };

        // O(1) average spatial lookup for closest awake neighbor within 6 tiles
        let (cx, cy) = cell_for(agent.state.position_x, agent.state.position_y);
        let mut nearby_pos: Option<GridCoord> = None;
        let mut nearby_id: Option<Uuid> = None;
        let mut best_d2 = 36.0f32;
        for dcx in -1..=1 {
            for dcy in -1..=1 {
                if let Some(bucket) = spatial_grid.get(&(cx + dcx, cy + dcy)) {
                    for &other_idx in bucket {
                        if other_idx == idx {
                            continue;
                        }
                        let (oid, ox, oy, _) = positions[other_idx];
                        let dx = ox - agent.state.position_x;
                        let dy = oy - agent.state.position_y;
                        let d2 = dx * dx + dy * dy;
                        if d2 < best_d2 {
                            best_d2 = d2;
                            nearby_id = Some(oid);
                            nearby_pos = Some(GridCoord {
                                x: ox.round().max(0.0) as u32,
                                y: oy.round().max(0.0) as u32,
                            });
                        }
                    }
                }
            }
        }

        if update_npc_autonomous_with_overflow(
            agent,
            map,
            current_hour,
            &world_time,
            movement_delta * tier_mult,
            elapsed_game_min,
            tick_counter,
            active_event,
            nearby_pos,
            nearby_id,
            &mut overflow_memories,
        ) {
            changed_flags[idx] = true;
        }
    }

    social_state.decay_cooldowns(movement_delta);

    // 3. Autonomous Stage 2.2 resident-to-resident interactions using refreshed O(N) spatial grid
    if tick_counter.is_multiple_of(5) {
        spatial_grid.clear();
        for (idx, npc) in npcs.iter().enumerate() {
            if npc.state.current_activity != NpcActivity::Sleeping {
                spatial_grid
                    .entry(cell_for(npc.state.position_x, npc.state.position_y))
                    .or_default()
                    .push(idx);
            }
        }
        let len = npcs.len();
        for i in 0..len {
            if npcs[i].social_cooldown_seconds > 0.0
                || npcs[i].state.current_activity == NpcActivity::Sleeping
            {
                continue;
            }
            let (cx, cy) = cell_for(npcs[i].state.position_x, npcs[i].state.position_y);
            let mut partner: Option<usize> = None;
            'search: for dcx in -1..=1 {
                for dcy in -1..=1 {
                    if let Some(bucket) = spatial_grid.get(&(cx + dcx, cy + dcy)) {
                        for &j in bucket {
                            if j <= i {
                                continue;
                            }
                            if npcs[j].social_cooldown_seconds > 0.0
                                || npcs[j].state.current_activity == NpcActivity::Sleeping
                                || social_state
                                    .is_pair_on_cooldown(npcs[i].state.id, npcs[j].state.id)
                            {
                                continue;
                            }
                            let dx = npcs[i].state.position_x - npcs[j].state.position_x;
                            let dy = npcs[i].state.position_y - npcs[j].state.position_y;
                            if dx * dx + dy * dy <= 9.0 {
                                partner = Some(j);
                                break 'search;
                            }
                        }
                    }
                }
            }
            if let Some(j) = partner {
                // Collect nearby eyewitnesses within 6 tiles (O(1) spatial grid lookup, never global)
                let mut eyewitnesses: Vec<usize> = Vec::new();
                for dcx in -1..=1 {
                    for dcy in -1..=1 {
                        if let Some(bucket) = spatial_grid.get(&(cx + dcx, cy + dcy)) {
                            for &k in bucket {
                                if k == i || k == j {
                                    continue;
                                }
                                let dx = npcs[k].state.position_x - npcs[i].state.position_x;
                                let dy = npcs[k].state.position_y - npcs[i].state.position_y;
                                if dx * dx + dy * dy <= 36.0 {
                                    eyewitnesses.push(k);
                                    if eyewitnesses.len() >= 6 {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                let loc_label = if npcs[i].state.workplace_name == npcs[j].state.workplace_name
                    && !npcs[i].state.workplace_name.is_empty()
                {
                    npcs[i].state.workplace_name.clone()
                } else {
                    "Улицы Сигансины".to_string()
                };
                execute_social_interaction_with_overflow(
                    npcs,
                    social_state,
                    i,
                    j,
                    None,
                    &eyewitnesses,
                    &loc_label,
                    &world_time,
                    &mut overflow_memories,
                );
                changed_flags[i] = true;
                changed_flags[j] = true;
                for w_idx in eyewitnesses {
                    changed_flags[w_idx] = true;
                }
            }
        }
    }

    // 4. Periodic emergent social group evaluation (event-driven / throttled, never every tick)
    if social_state.group_eval_cooldown <= 0.0 && npcs.len() >= 3 {
        let group_events = evaluate_social_groups(npcs, social_state, &world_time);
        social_state.group_eval_cooldown = 45.0;
        if !group_events.is_empty() {
            changed_flags.fill(true);
        }
    }

    let mut changed_npcs = Vec::new();
    for (idx, changed) in changed_flags.into_iter().enumerate() {
        if changed {
            let groups = social_state.memberships_for_npc(npcs[idx].state.id);
            npcs[idx].sync_public_views_with_groups(groups);
            changed_npcs.push(npcs[idx].state.clone());
        }
    }

    // Ensure any autonomous-update overflow entries are also queued in social_state for tick retry;
    // if local retry queue is full, the entry remains in `overflow_memories` for durable WAL routing.
    for (npc_id, entry) in &overflow_memories {
        if let Err(full_err) = social_state.enqueue_memory_retry(*npc_id, entry.clone()) {
            tracing::warn!(
                npc_id = %full_err.npc_id,
                entry_id = %full_err.entry.id,
                "Local retry queue full during tick; entry forwarded via TickOutcome.overflow_memories to WAL"
            );
        }
    }

    TickOutcome {
        clock_changed,
        player_changed,
        changed_npcs,
        overflow_memories,
        retried_memory_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::memory::{
        MemoryCategory, MemoryEntry, MemoryLayer, DEFERRED_OVERFLOW_CAPACITY, LONG_TERM_HARD_LIMIT,
    };
    use crate::domain::social::{
        RetryQueueFullError, SocialInteractionKind, MAX_PENDING_MEMORY_RETRIES,
    };
    use crate::simulation::npc_scheduler::create_initial_npcs;
    use crate::simulation::social_engine::execute_social_interaction;
    use std::time::Instant;

    fn fill_agent_memory_to_192(agent: &mut NpcAgent, importance: f32) {
        agent.memory.long_term.clear();
        agent.memory.deferred_long_term.clear();
        for i in 0..(LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY) {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-01T07:{:02}:00Z", i % 60),
                category: MemoryCategory::WorldEvent,
                summary: format!("Заполнение памяти #{i}"),
                other_npc_id: None,
                importance,
                emotional_impact: 0.25,
                persisted: false,
                layer: MemoryLayer::Episodic,
                tags: vec!["fill".to_string()],
                location: Some("Сигансина".to_string()),
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            agent.memory.push_long_term(entry).unwrap();
        }
        assert_eq!(agent.memory.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(
            agent.memory.deferred_long_term.len(),
            DEFERRED_OVERFLOW_CAPACITY
        );
    }

    /// Test 14: Real production call sites (`update_npc_autonomous_with_overflow` on GateAlarm AND
    /// `execute_social_interaction`) explicitly capture `MemoryOverflowError` into the retry queue
    /// and `execute_tick_full` admits them via `retry_push_long_term()` once persistence frees space.
    #[test]
    fn real_production_callers_capture_overflow_and_tick_retries_without_duplicates() {
        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut clock = SimulationClock::from_iso("0844-04-01T09:00:00", 1, false, 1.0).unwrap();
        let mut player = PlayerState::new(world_id, "Traveler".into(), 32.0, 32.0);
        let mut npcs = create_initial_npcs(&map);
        let mut social_state = WorldSocialState::default();

        // Fill NPC #0 and NPC #1 to exact 192/192 unpersisted capacity
        fill_agent_memory_to_192(&mut npcs[0], 0.70);
        fill_agent_memory_to_192(&mut npcs[1], 0.70);
        npcs[0].state.position_x = 32.0;
        npcs[0].state.position_y = 32.0;
        npcs[1].state.position_x = 32.5;
        npcs[1].state.position_y = 32.0;
        let npc0_id = npcs[0].state.id;
        let npc1_id = npcs[1].state.id;

        // 1. Trigger GateAlarm via real tick (`update_npc_autonomous_with_overflow`)
        let outcome = execute_tick_full(
            &mut clock,
            &map,
            &mut player,
            &mut npcs,
            &mut social_state,
            1.0,
            1,
            WorldEventKind::GateAlarm,
        );
        assert!(
            outcome
                .overflow_memories
                .iter()
                .any(|(nid, e)| *nid == npc0_id && e.summary.contains("Тревожный колокол")),
            "GateAlarm overflow memory must be captured in TickOutcome.overflow_memories"
        );
        let alarm_entry_id = outcome
            .overflow_memories
            .iter()
            .find(|(nid, e)| *nid == npc0_id && e.summary.contains("Тревожный колокол"))
            .unwrap()
            .1
            .id;

        // 2. Trigger real social interaction on full NPC #0 and NPC #1
        execute_social_interaction(
            &mut npcs,
            &mut social_state,
            0,
            1,
            Some(SocialInteractionKind::OfferingHelp),
            &[],
            "Площадь",
            "0844-04-01T09:02:00",
        );
        let queued_for_0: Vec<Uuid> = social_state
            .pending_memory_retries
            .iter()
            .filter(|(nid, _)| *nid == npc0_id)
            .map(|(_, e)| e.id)
            .collect();
        let queued_for_1: Vec<Uuid> = social_state
            .pending_memory_retries
            .iter()
            .filter(|(nid, _)| *nid == npc1_id)
            .map(|(_, e)| e.id)
            .collect();
        assert!(
            queued_for_0.contains(&alarm_entry_id) && queued_for_0.len() >= 2,
            "both GateAlarm and SocialEngine overflow memories for NPC #0 must be queued"
        );
        assert!(
            !queued_for_1.is_empty(),
            "SocialEngine overflow memory for recipient NPC #1 must be queued"
        );

        // 3. Simulate PostgreSQL commit freeing space for NPC #0 and NPC #1
        let ids0: Vec<Uuid> = npcs[0]
            .memory
            .pending_long_term()
            .into_iter()
            .map(|m| m.id)
            .collect();
        let ids1: Vec<Uuid> = npcs[1]
            .memory
            .pending_long_term()
            .into_iter()
            .map(|m| m.id)
            .collect();
        npcs[0].memory.mark_persisted_ids(&ids0);
        npcs[1].memory.mark_persisted_ids(&ids1);

        // 4. Run next tick -> `execute_tick_full` MUST automatically admit queued memories via retry_push_long_term()
        let retry_outcome = execute_tick_full(
            &mut clock,
            &map,
            &mut player,
            &mut npcs,
            &mut social_state,
            1.0,
            2,
            WorldEventKind::Calm,
        );
        assert!(
            retry_outcome.retried_memory_count >= 3,
            "tick must automatically retry and admit queued overflow memories (got {})",
            retry_outcome.retried_memory_count
        );
        assert!(
            npcs[0].memory.contains_id(alarm_entry_id),
            "original GateAlarm memory ID must be admitted into NPC #0 long_term memory"
        );
        let alarm_mem = npcs[0]
            .memory
            .long_term
            .iter()
            .find(|m| m.id == alarm_entry_id)
            .unwrap();
        assert!(
            !alarm_mem.persisted,
            "admitted retry memory must stay persisted=false until PostgreSQL COMMIT"
        );
        assert!((alarm_mem.importance - 0.78).abs() < 1e-5);
        assert!(npcs[1].memory.contains_id(queued_for_1[0]));
        assert!(social_state.pending_memory_retries.is_empty());
    }

    /// Test 15: Normal game ticks are NEVER blocked by retry queue backpressure even when all
    /// 64 retry slots are full and target NPCs remain at 192/192 capacity.
    #[test]
    fn tick_remains_non_blocking_under_full_retry_queue_backpressure() {
        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut clock = SimulationClock::from_iso("0844-04-01T10:00:00", 1, false, 1.0).unwrap();
        let mut player = PlayerState::new(world_id, "Traveler".into(), 32.0, 32.0);
        let mut npcs = create_initial_npcs(&map);
        let mut social_state = WorldSocialState::default();

        fill_agent_memory_to_192(&mut npcs[0], 0.70);
        let npc0_id = npcs[0].state.id;

        // Saturate retry queue to MAX_PENDING_MEMORY_RETRIES (64)
        for i in 0..(MAX_PENDING_MEMORY_RETRIES + 10) {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-01T10:{:02}:00Z", i % 60),
                category: MemoryCategory::Help,
                summary: format!("Очередь повтора #{i}"),
                other_npc_id: None,
                importance: 0.72,
                emotional_impact: 0.4,
                persisted: false,
                layer: MemoryLayer::Social,
                tags: vec!["retry".to_string()],
                location: None,
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            let res = social_state.enqueue_memory_retry(npc0_id, entry);
            if i < MAX_PENDING_MEMORY_RETRIES {
                assert!(res.is_ok());
            } else {
                assert!(matches!(res, Err(RetryQueueFullError { .. })));
            }
        }
        assert_eq!(
            social_state.pending_memory_retries.len(),
            MAX_PENDING_MEMORY_RETRIES
        );

        let start = Instant::now();
        for t in 1..=25 {
            let outcome = execute_tick_full(
                &mut clock,
                &map,
                &mut player,
                &mut npcs,
                &mut social_state,
                0.1,
                t,
                WorldEventKind::Calm,
            );
            assert_eq!(
                outcome.retried_memory_count, 0,
                "while NPC #0 is still full, retries stay queued without dropping"
            );
        }
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(
            elapsed_ms < 250.0,
            "25 ticks under full retry backpressure must stay non-blocking (took {elapsed_ms:.2}ms)"
        );
        assert_eq!(
            social_state.pending_memory_retries.len(),
            MAX_PENDING_MEMORY_RETRIES,
            "no queued retry entries may be dropped during non-blocking ticks"
        );
    }

    #[test]
    fn retry_test16_local_queue_overflow_routes_entries_to_overflow_outbox_without_drop() {
        use crate::domain::memory::{
            MemoryCategory, MemoryEntry, MemoryLayer, DEFERRED_OVERFLOW_CAPACITY,
            LONG_TERM_HARD_LIMIT,
        };
        use crate::domain::social::{
            SocialInteractionKind, WorldSocialState, MAX_PENDING_MEMORY_RETRIES,
        };
        use crate::simulation::social_engine::execute_social_interaction_with_overflow;

        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut npcs = create_initial_npcs(&map);
        let mut social_state = WorldSocialState::default();

        let npc0_id = npcs[0].state.id;
        npcs[0].memory.long_term.clear();
        npcs[0].memory.deferred_long_term.clear();
        for i in 0..(LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY) {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-01T08:{:02}:00Z", i % 60),
                category: MemoryCategory::WorldEvent,
                summary: format!("Unpersisted important #{i}"),
                other_npc_id: None,
                importance: 0.90,
                emotional_impact: 0.5,
                persisted: false,
                layer: MemoryLayer::Episodic,
                tags: vec!["full".to_string()],
                location: None,
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            npcs[0].memory.push_long_term(entry).unwrap();
        }

        // Fill local retry queue to MAX_PENDING_MEMORY_RETRIES (64)
        for i in 0..MAX_PENDING_MEMORY_RETRIES {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-01T09:{:02}:00Z", i % 60),
                category: MemoryCategory::Conversation,
                summary: format!("Queued retry #{i}"),
                other_npc_id: None,
                importance: 0.72,
                emotional_impact: 0.3,
                persisted: false,
                layer: MemoryLayer::Social,
                tags: vec!["queued".to_string()],
                location: None,
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            assert!(social_state.enqueue_memory_retry(npc0_id, entry).is_ok());
        }
        assert_eq!(
            social_state.pending_memory_retries.len(),
            MAX_PENDING_MEMORY_RETRIES
        );

        // One more direct enqueue must return explicit Err(RetryQueueFullError) with original entry
        let extra = MemoryEntry {
            id: Uuid::new_v4(),
            world_time: "0844-04-01T10:00:00Z".to_string(),
            category: MemoryCategory::Help,
            summary: "65th retry must return explicit error".to_string(),
            other_npc_id: None,
            importance: 0.85,
            emotional_impact: 0.6,
            persisted: false,
            layer: MemoryLayer::Social,
            tags: vec!["overflow".to_string()],
            location: None,
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        };
        let extra_id = extra.id;
        let err = social_state
            .enqueue_memory_retry(npc0_id, extra)
            .expect_err("65th entry must fail with RetryQueueFullError");
        assert_eq!(err.capacity, MAX_PENDING_MEMORY_RETRIES);
        assert_eq!(err.entry.id, extra_id);

        // Trigger a real high-importance social interaction involving NPC #0 while local retry queue is full:
        // overflow_outbox MUST receive the spilled memory (zero silent drops).
        let mut overflow_outbox: Vec<(Uuid, MemoryEntry)> = Vec::new();
        let before_overflow_count = social_state.retry_queue_overflow_count;
        let _event = execute_social_interaction_with_overflow(
            &mut npcs,
            &mut social_state,
            0,
            1,
            Some(SocialInteractionKind::Conflict),
            &[],
            "Площадь",
            "0844-04-01T10:05:00Z",
            &mut overflow_outbox,
        );
        assert!(
            !overflow_outbox.is_empty(),
            "overflowing social memory must be routed to overflow_outbox when local retry queue is full"
        );
        assert!(
            overflow_outbox.iter().any(|(nid, _)| *nid == npc0_id),
            "NPC #0's overflowed memory must be present in overflow_outbox"
        );
        assert!(
            social_state.retry_queue_overflow_count > before_overflow_count,
            "retry_queue_overflow_count must increment on local queue overflow"
        );
        assert_eq!(
            social_state.pending_memory_retries.len(),
            MAX_PENDING_MEMORY_RETRIES
        );
    }

    #[test]
    fn retry_test20_distinct_events_with_identical_summary_are_not_deduplicated() {
        use crate::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};
        use crate::domain::social::{RetryEnqueueOutcome, WorldSocialState};

        let npc_id = Uuid::new_v4();
        let mut social_state = WorldSocialState::default();

        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        let make_entry = |id: Uuid| MemoryEntry {
            id,
            world_time: "0844-04-01T12:00:00Z".to_string(),
            category: MemoryCategory::Conversation,
            summary: "Встретил старого знакомого у ворот".to_string(),
            other_npc_id: None,
            importance: 0.78,
            emotional_impact: 0.4,
            persisted: false,
            layer: MemoryLayer::Social,
            tags: vec!["gate".to_string()],
            location: Some("Ворота".to_string()),
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        };

        // Two distinct events (different UUIDs) with identical text/time must BOTH be queued
        assert!(matches!(
            social_state
                .enqueue_memory_retry(npc_id, make_entry(id1))
                .unwrap(),
            RetryEnqueueOutcome::Enqueued { queue_len: 1 }
        ));
        assert!(matches!(
            social_state
                .enqueue_memory_retry(npc_id, make_entry(id2))
                .unwrap(),
            RetryEnqueueOutcome::Enqueued { queue_len: 2 }
        ));
        // Same UUID again is idempotently recognized as AlreadyQueued
        assert!(matches!(
            social_state
                .enqueue_memory_retry(npc_id, make_entry(id1))
                .unwrap(),
            RetryEnqueueOutcome::AlreadyQueued { id } if id == id1
        ));
        assert_eq!(social_state.pending_memory_retries.len(), 2);
        assert!(social_state
            .pending_memory_retries
            .iter()
            .any(|(_, e)| e.id == id1));
        assert!(social_state
            .pending_memory_retries
            .iter()
            .any(|(_, e)| e.id == id2));
    }
}
