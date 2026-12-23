use crate::domain::npc::{NpcAgent, SimulationTier};
use crate::domain::player::Position;

/// Distance thresholds (in map tiles) for multi-frequency NPC simulation.
/// Enables scaling from 20 NPCs to hundreds/thousands while keeping iPhone 14 Pro Max smooth.
pub const ACTIVE_RADIUS_TILES: f32 = 24.0;
pub const NEARBY_RADIUS_TILES: f32 = 46.0;

/// Classifies an NPC into Active / Nearby / Background tier based on distance to active focus.
pub fn classify_tier(npc_x: f32, npc_y: f32, focus: Position) -> SimulationTier {
    let dx = npc_x - focus.x;
    let dy = npc_y - focus.y;
    let dist_sq = dx * dx + dy * dy;
    if dist_sq <= ACTIVE_RADIUS_TILES * ACTIVE_RADIUS_TILES {
        SimulationTier::Active
    } else if dist_sq <= NEARBY_RADIUS_TILES * NEARBY_RADIUS_TILES {
        SimulationTier::Nearby
    } else {
        SimulationTier::Background
    }
}

/// Returns true if this NPC should run a full simulation step on `tick_counter`.
/// Staggers Nearby (every 3 ticks) and Background (every 8 ticks) NPCs across ticks
/// using `npc_index` so CPU load stays completely flat.
pub fn should_step_on_tick(tier: SimulationTier, tick_counter: u64, npc_index: usize) -> bool {
    match tier {
        SimulationTier::Active => true,
        SimulationTier::Nearby => (tick_counter + npc_index as u64).is_multiple_of(3),
        SimulationTier::Background => (tick_counter + npc_index as u64).is_multiple_of(8),
    }
}

/// Updates tier assignments and returns the accumulated game-minutes to apply when stepping.
pub fn prepare_npc_step(
    agent: &mut NpcAgent,
    focus: Position,
    tick_counter: u64,
    npc_index: usize,
    tick_game_minutes: f32,
) -> Option<f32> {
    agent.sim_tier = classify_tier(agent.state.position_x, agent.state.position_y, focus);
    agent.accumulated_game_minutes += tick_game_minutes;

    if should_step_on_tick(agent.sim_tier, tick_counter, npc_index) {
        let elapsed = agent.accumulated_game_minutes;
        agent.accumulated_game_minutes = 0.0;
        Some(elapsed)
    } else {
        None
    }
}
