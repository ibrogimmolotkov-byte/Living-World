use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::daily_life::{
    DailyPlan, DailyPlanSummary, DailyWorkProfile, WorkProfileSummary,
};
use crate::domain::identity::{AutobiographyEntry, NpcAutobiography, NpcIdentity};
use crate::domain::memory::{MemoryEntry, MemoryLayer, NpcMemory};
use crate::domain::needs::NpcNeeds;
use crate::domain::personality::{
    DevelopmentAccumulator, EmotionalState, Personality, PersonalityChangeRecord,
    PsychologicalProfile, PERSONALITY_HISTORY_CAPACITY,
};
use crate::domain::player::GridCoord;
use crate::domain::relationships::{Relationship, RelationshipBook};
pub use crate::domain::schedule::ScheduleSlot;
use crate::domain::social::{
    NpcGroupMembershipView, NpcInformationItem, NpcKnowledgeBase, NpcReputationProfile,
    ReputationOpinion, SocialInteractionRecord, RECENT_NPC_INTERACTIONS_CAPACITY,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum NpcActivity {
    Idle,
    Walking,
    Working,
    Resting,
    Eating,
    Socializing,
    Sleeping,
}

impl NpcActivity {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            NpcActivity::Idle => "Idle",
            NpcActivity::Walking => "Walking",
            NpcActivity::Working => "Working",
            NpcActivity::Resting => "Resting",
            NpcActivity::Eating => "Eating",
            NpcActivity::Socializing => "Socializing",
            NpcActivity::Sleeping => "Sleeping",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Walking" => NpcActivity::Walking,
            "Working" => NpcActivity::Working,
            "Resting" => NpcActivity::Resting,
            "Eating" => NpcActivity::Eating,
            "Socializing" => NpcActivity::Socializing,
            "Sleeping" => NpcActivity::Sleeping,
            _ => NpcActivity::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum NpcGender {
    #[default]
    Male,
    Female,
}

/// Multi-frequency simulation tier for scaling from 20 to hundreds/thousands of NPCs.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SimulationTier {
    /// Inside the active camera / player neighborhood (full frequency, every tick).
    #[default]
    Active,
    /// Mid-range district zone (updates every 3 ticks with accumulated time).
    Nearby,
    /// Distant district area (updates every 8 ticks with accumulated time).
    Background,
}

/// Tracks which parts of an NPC changed so PostgreSQL persists only modified data.
#[derive(Debug, Clone, Copy, Default)]
pub struct NpcDirtyFlags {
    pub position_or_activity: bool,
    pub profile_or_needs: bool,
    pub memories: bool,
    pub relationships: bool,
    pub personality_history: bool,
    pub autobiography: bool,
    pub social_info: bool,
    pub reputation: bool,
    pub work_profile: bool,
    pub daily_plan: bool,
}

impl NpcDirtyFlags {
    pub fn any(&self) -> bool {
        self.position_or_activity
            || self.profile_or_needs
            || self.memories
            || self.relationships
            || self.personality_history
            || self.autobiography
            || self.social_info
            || self.reputation
            || self.work_profile
            || self.daily_plan
    }

    pub fn clear(&mut self) {
        self.position_or_activity = false;
        self.profile_or_needs = false;
        self.memories = false;
        self.relationships = false;
        self.personality_history = false;
        self.autobiography = false;
        self.social_info = false;
        self.reputation = false;
        self.work_profile = false;
        self.daily_plan = false;
    }
}

/// Stage 2.2 enriched NPC state — 100% backward-compatible with Stage 1, Stage 2.0 & Stage 2.1 saves.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NpcState {
    pub id: Uuid,
    pub name: String,
    pub role: String,
    pub position_x: f32,
    pub position_y: f32,
    pub current_activity: NpcActivity,
    pub destination_x: Option<f32>,
    pub destination_y: Option<f32>,
    pub appearance_seed: u32,

    // --- Stage 2.0 Living World Simulation fields (defaultable for Stage 1 saves) ---
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default = "default_age")]
    pub age: u8,
    #[serde(default)]
    pub gender: NpcGender,
    #[serde(default)]
    pub biography: String,
    #[serde(default)]
    pub appearance_summary: String,
    #[serde(default)]
    pub home_name: String,
    #[serde(default)]
    pub workplace_name: String,
    #[serde(default)]
    pub personality: Personality,
    #[serde(default)]
    pub needs: NpcNeeds,
    #[serde(default)]
    pub current_goal: String,
    #[serde(default)]
    pub mood: f32,
    #[serde(default)]
    pub recent_memories: Vec<MemoryEntry>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub schedule: Vec<ScheduleSlot>,

    // --- Stage 2.1 Deep Personality, Identity & Human Memory fields (defaultable for Stage 2.0 saves) ---
    #[serde(default)]
    pub identity: NpcIdentity,
    #[serde(default)]
    pub psychological_profile: PsychologicalProfile,
    #[serde(default)]
    pub emotional_state: EmotionalState,
    #[serde(default)]
    pub personality_history: Vec<PersonalityChangeRecord>,
    #[serde(default)]
    pub autobiography: Vec<AutobiographyEntry>,
    #[serde(default)]
    pub semantic_memories: Vec<MemoryEntry>,
    #[serde(default)]
    pub procedural_memories: Vec<MemoryEntry>,

    // --- Stage 2.2 Relationship & Communication System fields (defaultable for Stage 2.1 saves) ---
    #[serde(default)]
    pub reputation: NpcReputationProfile,
    #[serde(default)]
    pub known_information: Vec<NpcInformationItem>,
    #[serde(default)]
    pub recent_interactions: Vec<SocialInteractionRecord>,
    #[serde(default)]
    pub social_groups: Vec<NpcGroupMembershipView>,

    // --- Stage 2.3.1 Autonomous Daily Life summary (defaultable for Stage 1..2.2 saves) ---
    #[serde(default)]
    pub work_summary: Option<WorkProfileSummary>,
    // --- Stage 2.3.2 Individual Daily Plan summary (defaultable for Stage 1..2.3.1 saves) ---
    #[serde(default)]
    pub daily_plan_summary: Option<DailyPlanSummary>,
}

fn default_age() -> u8 {
    28
}

/// Full authoritative runtime agent for an autonomous Shiganshina resident.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcAgent {
    pub state: NpcState,
    pub home_tile: GridCoord,
    pub work_tile: GridCoord,
    pub leisure_tile: GridCoord,
    #[serde(default)]
    pub food_tile: GridCoord,
    pub schedule: Vec<ScheduleSlot>,
    #[serde(default)]
    pub memory: NpcMemory,
    #[serde(default)]
    pub relationship_book: RelationshipBook,
    #[serde(default)]
    pub autobiography: NpcAutobiography,
    #[serde(default)]
    pub personality_history: Vec<PersonalityChangeRecord>,
    #[serde(default)]
    pub knowledge: NpcKnowledgeBase,
    #[serde(default)]
    pub personal_opinions: Vec<ReputationOpinion>,
    #[serde(default)]
    pub reputation: NpcReputationProfile,
    #[serde(default)]
    pub recent_interactions: Vec<SocialInteractionRecord>,
    #[serde(default)]
    pub work_profile: DailyWorkProfile,
    #[serde(default)]
    pub daily_plan: DailyPlan,
    #[serde(skip)]
    pub development_accumulator: DevelopmentAccumulator,
    #[serde(skip)]
    pub path: Vec<GridCoord>,
    #[serde(skip)]
    pub wait_timer_seconds: f32,
    #[serde(skip)]
    pub decision_cooldown_seconds: f32,
    #[serde(skip)]
    pub social_cooldown_seconds: f32,
    #[serde(skip)]
    pub last_consolidation_hour: Option<u8>,
    #[serde(skip)]
    pub last_event_memory_tag: Option<String>,
    #[serde(skip)]
    pub target_activity: Option<NpcActivity>,
    #[serde(skip)]
    pub sim_tier: SimulationTier,
    #[serde(skip)]
    pub accumulated_game_minutes: f32,
    #[serde(skip)]
    pub dirty: NpcDirtyFlags,
    /// Per-NPC monotonic mutation counter so a finishing DB save never clears dirty flags
    /// on an NPC that was concurrently modified while the transaction was in flight.
    #[serde(skip)]
    pub mutation_generation: u64,
    /// Last needs snapshot sent over WebSocket WorldDelta so meaningful need changes
    /// are always propagated to connected clients even when the NPC is stationary.
    #[serde(skip)]
    pub last_broadcast_needs: NpcNeeds,
}

impl NpcAgent {
    pub fn current_tile(&self) -> GridCoord {
        GridCoord {
            x: self.state.position_x.round().max(0.0) as u32,
            y: self.state.position_y.round().max(0.0) as u32,
        }
    }

    pub fn bump_generation(&mut self) {
        self.mutation_generation = self.mutation_generation.wrapping_add(1);
    }

    pub fn mark_position_dirty(&mut self) {
        self.dirty.position_or_activity = true;
        self.bump_generation();
    }

    pub fn mark_profile_dirty(&mut self) {
        self.dirty.profile_or_needs = true;
        self.bump_generation();
    }

    pub fn mark_memories_dirty(&mut self) {
        self.dirty.memories = true;
        self.bump_generation();
    }

    pub fn mark_relationships_dirty(&mut self) {
        self.dirty.relationships = true;
        self.bump_generation();
    }

    pub fn mark_personality_history_dirty(&mut self) {
        self.dirty.personality_history = true;
        self.dirty.profile_or_needs = true;
        self.bump_generation();
    }

    pub fn mark_autobiography_dirty(&mut self) {
        self.dirty.autobiography = true;
        self.bump_generation();
    }

    pub fn mark_social_info_dirty(&mut self) {
        self.dirty.social_info = true;
        self.bump_generation();
    }

    pub fn mark_reputation_dirty(&mut self) {
        self.dirty.reputation = true;
        self.bump_generation();
    }

    pub fn mark_work_profile_dirty(&mut self) {
        self.dirty.work_profile = true;
        self.bump_generation();
    }

    pub fn mark_daily_plan_dirty(&mut self) {
        self.dirty.daily_plan = true;
        self.bump_generation();
    }

    pub fn record_personality_change(&mut self, record: PersonalityChangeRecord) {
        self.personality_history.push(record);
        if self.personality_history.len() > PERSONALITY_HISTORY_CAPACITY {
            if let Some(idx) = self.personality_history.iter().position(|r| r.persisted) {
                self.personality_history.remove(idx);
            }
        }
        self.mark_personality_history_dirty();
    }

    pub fn pending_personality_history(&self) -> Vec<&PersonalityChangeRecord> {
        self.personality_history
            .iter()
            .filter(|r| !r.persisted)
            .collect()
    }

    pub fn personal_opinion_of(&self, target_npc_id: Uuid) -> Option<&ReputationOpinion> {
        self.personal_opinions
            .iter()
            .find(|op| op.target_npc_id == target_npc_id)
    }

    /// Updates this NPC's own subjective opinion of `target_npc_id`.
    pub fn update_personal_opinion(
        &mut self,
        target_npc_id: Uuid,
        target_name: &str,
        delta: f32,
        confidence_boost: f32,
        deed: Option<String>,
        world_time: &str,
    ) {
        let bounded = delta.clamp(-18.0, 18.0);
        if let Some(existing) = self
            .personal_opinions
            .iter_mut()
            .find(|op| op.target_npc_id == target_npc_id)
        {
            existing.score = (existing.score + bounded).clamp(-100.0, 100.0);
            existing.confidence = (existing.confidence + confidence_boost).clamp(0.1, 1.0);
            existing.last_updated = world_time.to_string();
            if let Some(d) = deed {
                if !existing.known_deeds.iter().any(|k| k == &d) {
                    existing.known_deeds.push(d);
                    if existing.known_deeds.len() > 6 {
                        existing.known_deeds.remove(0);
                    }
                }
            }
        } else {
            let mut known_deeds = Vec::new();
            if let Some(d) = deed {
                known_deeds.push(d);
            }
            self.personal_opinions.push(ReputationOpinion {
                target_npc_id,
                target_name: target_name.to_string(),
                score: bounded.clamp(-100.0, 100.0),
                confidence: (0.35 + confidence_boost).clamp(0.1, 1.0),
                known_deeds,
                last_updated: world_time.to_string(),
            });
            if self.personal_opinions.len() > 32 {
                self.personal_opinions.remove(0);
            }
        }
        self.mark_reputation_dirty();
    }

    pub fn push_recent_interaction(&mut self, record: SocialInteractionRecord) {
        self.recent_interactions.push(record);
        if self.recent_interactions.len() > RECENT_NPC_INTERACTIONS_CAPACITY {
            self.recent_interactions.remove(0);
        }
    }

    pub fn sync_public_views(&mut self) {
        self.state.needs.clamp_all();
        self.state.emotional_state.clamp_all();
        self.reputation.clamp_all();
        // Mood blends physiological needs with temporary emotional state
        let needs_mood = self.state.needs.mood_index();
        let emo_mood = self.state.emotional_state.net_valence();
        self.state.mood = (needs_mood * 0.65 + emo_mood * 0.35).clamp(-1.0, 1.0);
        self.state.recent_memories = self.memory.recent_highlights(10);
        self.state.semantic_memories = self.memory.by_layer(MemoryLayer::Semantic, 6);
        self.state.procedural_memories = self.memory.by_layer(MemoryLayer::Procedural, 6);
        self.state.relationships = self.relationship_book.entries.clone();
        self.state.schedule = self.schedule.clone();
        self.state.personality_history = self.personality_history.clone();
        self.state.autobiography = self.autobiography.entries.clone();
        self.state.reputation = self.reputation.clone();
        let info_len = self.knowledge.items.len();
        let start = info_len.saturating_sub(14);
        self.state.known_information = self.knowledge.items[start..].to_vec();
        self.state.recent_interactions = self.recent_interactions.clone();
        self.work_profile.clamp_all();
        self.state.work_summary = if self.work_profile.is_uninitialized() {
            None
        } else {
            Some(self.work_profile.to_summary_view())
        };
        self.daily_plan.clamp_all();
        self.state.daily_plan_summary = if self.daily_plan.is_uninitialized() {
            None
        } else {
            Some(self.daily_plan.to_summary_view(None))
        };
    }

    pub fn sync_public_views_with_groups(&mut self, groups: Vec<NpcGroupMembershipView>) {
        self.sync_public_views();
        self.state.social_groups = groups;
    }
}
