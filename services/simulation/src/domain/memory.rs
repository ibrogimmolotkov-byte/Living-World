use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use uuid::Uuid;

pub const SHORT_TERM_CAPACITY: usize = 16;
pub const LONG_TERM_CAPACITY: usize = 80;
/// Hard RAM ceiling for active `long_term` memories (`2 * LONG_TERM_CAPACITY`).
/// Strictly guaranteed never to be exceeded, even if all entries are protected or unpersisted.
pub const LONG_TERM_HARD_LIMIT: usize = LONG_TERM_CAPACITY * 2;
/// Bounded retry buffer for overflow memories waiting on PostgreSQL persistence before admission.
pub const DEFERRED_OVERFLOW_CAPACITY: usize = 32;
pub const LONG_TERM_IMPORTANCE_THRESHOLD: f32 = 0.65;
/// Memories at or above this importance are immune to natural strength decay and eviction.
pub const PROTECTED_IMPORTANCE_THRESHOLD: f32 = 0.75;
/// Number of reinforcements of a repeated short-term event required to consolidate into long-term.
pub const REINFORCEMENT_CONSOLIDATION_THRESHOLD: u32 = 3;

fn default_strength() -> f32 {
    1.0
}

fn default_reinforcement() -> u32 {
    1
}

/// Multi-layer human memory taxonomy (Stage 2.1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum MemoryLayer {
    /// Конкретные события из жизни NPC (встреча, конфликт, помощь, потеря, достижение).
    #[default]
    Episodic,
    /// Знания о людях, местах, профессиях, правилах общества, убеждениях.
    Semantic,
    /// Эмоциональные воспоминания, связанные с событиями и людьми.
    Emotional,
    /// Приобретённые навыки и привычки.
    Procedural,
    /// Память о конкретных людях (кто помогал, обманывал, причинял вред, кому доверять).
    Social,
}

impl MemoryLayer {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            MemoryLayer::Episodic => "Episodic",
            MemoryLayer::Semantic => "Semantic",
            MemoryLayer::Emotional => "Emotional",
            MemoryLayer::Procedural => "Procedural",
            MemoryLayer::Social => "Social",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Semantic" => MemoryLayer::Semantic,
            "Emotional" => MemoryLayer::Emotional,
            "Procedural" => MemoryLayer::Procedural,
            "Social" => MemoryLayer::Social,
            _ => MemoryLayer::Episodic,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MemoryCategory {
    Conversation,
    Acquaintance,
    Conflict,
    Help,
    WorldEvent,
    RelationshipChange,
    // --- Stage 2.1 Deep Memory categories ---
    FirstMeeting,
    Loss,
    Achievement,
    Humiliation,
    HappyEvent,
    Knowledge,
    HabitSkill,
    SocialImpression,
    PersonalGrowth,
}

impl MemoryCategory {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            MemoryCategory::Conversation => "Conversation",
            MemoryCategory::Acquaintance => "Acquaintance",
            MemoryCategory::Conflict => "Conflict",
            MemoryCategory::Help => "Help",
            MemoryCategory::WorldEvent => "WorldEvent",
            MemoryCategory::RelationshipChange => "RelationshipChange",
            MemoryCategory::FirstMeeting => "FirstMeeting",
            MemoryCategory::Loss => "Loss",
            MemoryCategory::Achievement => "Achievement",
            MemoryCategory::Humiliation => "Humiliation",
            MemoryCategory::HappyEvent => "HappyEvent",
            MemoryCategory::Knowledge => "Knowledge",
            MemoryCategory::HabitSkill => "HabitSkill",
            MemoryCategory::SocialImpression => "SocialImpression",
            MemoryCategory::PersonalGrowth => "PersonalGrowth",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Conversation" => MemoryCategory::Conversation,
            "Acquaintance" => MemoryCategory::Acquaintance,
            "Conflict" => MemoryCategory::Conflict,
            "Help" => MemoryCategory::Help,
            "RelationshipChange" => MemoryCategory::RelationshipChange,
            "FirstMeeting" => MemoryCategory::FirstMeeting,
            "Loss" => MemoryCategory::Loss,
            "Achievement" => MemoryCategory::Achievement,
            "Humiliation" => MemoryCategory::Humiliation,
            "HappyEvent" => MemoryCategory::HappyEvent,
            "Knowledge" => MemoryCategory::Knowledge,
            "HabitSkill" => MemoryCategory::HabitSkill,
            "SocialImpression" => MemoryCategory::SocialImpression,
            "PersonalGrowth" => MemoryCategory::PersonalGrowth,
            _ => MemoryCategory::WorldEvent,
        }
    }

    pub fn default_layer(&self) -> MemoryLayer {
        match self {
            MemoryCategory::Knowledge => MemoryLayer::Semantic,
            MemoryCategory::HabitSkill => MemoryLayer::Procedural,
            MemoryCategory::SocialImpression | MemoryCategory::RelationshipChange => {
                MemoryLayer::Social
            }
            MemoryCategory::Loss | MemoryCategory::Humiliation | MemoryCategory::HappyEvent => {
                MemoryLayer::Emotional
            }
            _ => MemoryLayer::Episodic,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntry {
    pub id: Uuid,
    pub world_time: String,
    pub category: MemoryCategory,
    pub summary: String,
    pub other_npc_id: Option<Uuid>,
    /// 0.0..=1.0 — entries >= 0.65 (or reinforced >= 3x) consolidate into long-term memory.
    pub importance: f32,
    /// -1.0..=1.0 — negative for conflicts/fear/loss, positive for help/friendship/achievement.
    pub emotional_impact: f32,
    #[serde(default)]
    pub persisted: bool,

    // --- Stage 2.1 Deep Memory fields (all defaultable for Stage 2.0 saves) ---
    #[serde(default)]
    pub layer: MemoryLayer,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub location: Option<String>,
    /// Natural memory strength in [0.0..=1.0]; decays slowly for minor memories, protected for important ones.
    #[serde(default = "default_strength")]
    pub strength: f32,
    /// Number of times this recurring experience was consolidated/reinforced instead of duplicated.
    #[serde(default = "default_reinforcement")]
    pub reinforcement_count: u32,
    #[serde(default)]
    pub last_recalled_time: Option<String>,
}

/// Context query used by the associative memory retrieval engine.
#[derive(Debug, Clone, Default)]
pub struct MemoryQuery<'a> {
    pub target_npc_id: Option<Uuid>,
    pub context_tags: &'a [&'a str],
    pub location: Option<&'a str>,
    pub preferred_layer: Option<MemoryLayer>,
    pub limit: usize,
}

#[derive(Debug, Clone)]
pub struct RetrievedMemory<'a> {
    pub entry: &'a MemoryEntry,
    pub relevance_score: f32,
}

/// Explicit admission outcome when inserting into long-term memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LongTermInsertOutcome {
    /// Inserted into `long_term` within normal `LONG_TERM_CAPACITY`.
    Inserted,
    /// Updated an existing entry with the same ID in place.
    UpdatedExisting,
    /// Admitted into `long_term` by evicting a persisted, non-protected (`< 0.75`) entry.
    EvictedNonProtectedPersisted { evicted_id: Uuid },
    /// Admitted into the bounded soft buffer (`LONG_TERM_CAPACITY..=LONG_TERM_HARD_LIMIT`)
    /// because no persisted non-protected entry could be safely evicted.
    InsertedInSoftBuffer { long_term_len: usize },
    /// Could not fit into `long_term` without violating `LONG_TERM_HARD_LIMIT` or evicting
    /// protected/unpersisted data; queued in bounded `deferred_long_term` for automatic retry
    /// after PostgreSQL persistence completes.
    DeferredForRetry { deferred_len: usize },
}

/// Explicit backpressure error returned when neither `long_term` (at `LONG_TERM_HARD_LIMIT`)
/// nor `deferred_long_term` (at `DEFERRED_OVERFLOW_CAPACITY`) can safely admit a new entry
/// without evicting protected (`importance >= 0.75`) or unpersisted memories.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryOverflowError {
    pub entry: Box<MemoryEntry>,
    pub long_term_len: usize,
    pub deferred_len: usize,
    pub unpersisted_count: usize,
    pub protected_count: usize,
}

impl std::fmt::Display for MemoryOverflowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "long-term memory overflow backpressure: long_term={}/{} deferred={}/{} (unpersisted={}, protected={})",
            self.long_term_len,
            LONG_TERM_HARD_LIMIT,
            self.deferred_len,
            DEFERRED_OVERFLOW_CAPACITY,
            self.unpersisted_count,
            self.protected_count,
        )
    }
}

impl std::error::Error for MemoryOverflowError {}

/// Multi-layer human memory system with short-term working buffer, bounded long-term store,
/// and bounded deferred overflow retry queue:
/// - `short_term`: bounded ring buffer in RAM (never floods PostgreSQL with routine events).
/// - `long_term`: consolidated episodic, semantic, emotional, procedural, and social memories
///   strictly bounded by `LONG_TERM_HARD_LIMIT`.
/// - `deferred_long_term`: bounded retry queue (`DEFERRED_OVERFLOW_CAPACITY`) for entries
///   waiting on PostgreSQL persistence when `long_term` is full of protected/unpersisted items.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcMemory {
    #[serde(default)]
    pub short_term: VecDeque<MemoryEntry>,
    #[serde(default)]
    pub long_term: Vec<MemoryEntry>,
    #[serde(default)]
    pub deferred_long_term: VecDeque<MemoryEntry>,
    #[serde(default)]
    pub overflow_rejected_count: u64,
}

impl NpcMemory {
    /// Stage 2.0 compatible recording helper (delegates to `record_rich` with inferred layer/tags).
    /// Returns `Ok(true)` if the event was promoted/updated in long-term memory (needs DB persistence),
    /// or `Err(MemoryOverflowError)` if both `long_term` and `deferred_long_term` are full.
    pub fn record(
        &mut self,
        world_time: impl Into<String>,
        category: MemoryCategory,
        summary: impl Into<String>,
        other_npc_id: Option<Uuid>,
        importance: f32,
        emotional_impact: f32,
    ) -> Result<bool, MemoryOverflowError> {
        let layer = category.default_layer();
        let default_tag = match category {
            MemoryCategory::Conflict => "conflict",
            MemoryCategory::Help => "help",
            MemoryCategory::WorldEvent => "world_event",
            MemoryCategory::RelationshipChange => "relationship",
            MemoryCategory::FirstMeeting => "first_meeting",
            MemoryCategory::Loss => "loss",
            MemoryCategory::Achievement => "achievement",
            MemoryCategory::Humiliation => "humiliation",
            MemoryCategory::HappyEvent => "happy",
            MemoryCategory::Knowledge => "knowledge",
            MemoryCategory::HabitSkill => "habit",
            MemoryCategory::SocialImpression => "social",
            MemoryCategory::PersonalGrowth => "growth",
            MemoryCategory::Conversation => "conversation",
            MemoryCategory::Acquaintance => "acquaintance",
        };
        self.record_rich(
            world_time,
            layer,
            category,
            summary,
            other_npc_id,
            importance,
            emotional_impact,
            vec![default_tag.to_string()],
            None,
        )
    }

    /// Stage 2.1 rich recording with automatic deduplication & consolidation of repeated events.
    /// Explicitly returns `Result<bool, MemoryOverflowError>` — never hides overflow backpressure.
    #[allow(clippy::too_many_arguments)]
    pub fn record_rich(
        &mut self,
        world_time: impl Into<String>,
        layer: MemoryLayer,
        category: MemoryCategory,
        summary: impl Into<String>,
        other_npc_id: Option<Uuid>,
        importance: f32,
        emotional_impact: f32,
        tags: Vec<String>,
        location: Option<String>,
    ) -> Result<bool, MemoryOverflowError> {
        self.try_record_rich(
            world_time,
            layer,
            category,
            summary,
            other_npc_id,
            importance,
            emotional_impact,
            tags,
            location,
        )
    }

    /// Fallible variant of `record_rich` that surfaces explicit `MemoryOverflowError` backpressure
    /// instead of silently discarding data when `long_term` and `deferred_long_term` are full of
    /// protected (`>= 0.75`) or unpersisted entries.
    #[allow(clippy::too_many_arguments)]
    pub fn try_record_rich(
        &mut self,
        world_time: impl Into<String>,
        layer: MemoryLayer,
        category: MemoryCategory,
        summary: impl Into<String>,
        other_npc_id: Option<Uuid>,
        importance: f32,
        emotional_impact: f32,
        tags: Vec<String>,
        location: Option<String>,
    ) -> Result<bool, MemoryOverflowError> {
        let wt = world_time.into();
        let sum = summary.into();
        let imp = if importance.is_finite() {
            importance.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let emo = if emotional_impact.is_finite() {
            emotional_impact.clamp(-1.0, 1.0)
        } else {
            0.0
        };

        // 1. Check for repeating/duplicate event in long-term or deferred overflow queue -> reinforce in place
        if let Some(existing_lt) = self
            .long_term
            .iter_mut()
            .rev()
            .chain(self.deferred_long_term.iter_mut().rev())
            .find(|m| {
                m.layer == layer
                    && m.category == category
                    && m.other_npc_id == other_npc_id
                    && m.summary == sum
            })
        {
            existing_lt.reinforcement_count = existing_lt.reinforcement_count.saturating_add(1);
            existing_lt.world_time = wt;
            existing_lt.importance = (existing_lt.importance.max(imp) + 0.03).clamp(0.0, 1.0);
            existing_lt.emotional_impact =
                ((existing_lt.emotional_impact * 0.7) + (emo * 0.3)).clamp(-1.0, 1.0);
            existing_lt.strength = 1.0;
            for tag in tags {
                if !existing_lt.tags.contains(&tag) {
                    existing_lt.tags.push(tag);
                }
            }
            existing_lt.persisted = false;
            return Ok(true);
        }

        // 2. Check for repeating event in short-term memory -> merge & potentially promote to long-term
        if let Some(pos) = self.short_term.iter().rposition(|m| {
            m.layer == layer
                && m.category == category
                && m.other_npc_id == other_npc_id
                && m.summary == sum
        }) {
            let should_promote = {
                let existing_st = &mut self.short_term[pos];
                existing_st.reinforcement_count = existing_st.reinforcement_count.saturating_add(1);
                existing_st.world_time = wt;
                existing_st.importance = (existing_st.importance.max(imp) + 0.05).clamp(0.0, 1.0);
                existing_st.emotional_impact =
                    ((existing_st.emotional_impact * 0.65) + (emo * 0.35)).clamp(-1.0, 1.0);
                existing_st.strength = 1.0;
                for tag in tags {
                    if !existing_st.tags.contains(&tag) {
                        existing_st.tags.push(tag);
                    }
                }
                existing_st.importance >= LONG_TERM_IMPORTANCE_THRESHOLD
                    || existing_st.reinforcement_count >= REINFORCEMENT_CONSOLIDATION_THRESHOLD
                    || existing_st.emotional_impact.abs() >= 0.72
            };
            if should_promote {
                if let Some(mut promoted) = self.short_term.remove(pos) {
                    promoted.importance = promoted.importance.max(LONG_TERM_IMPORTANCE_THRESHOLD);
                    promoted.persisted = false;
                    match self.push_long_term(promoted) {
                        Ok(_) => return Ok(true),
                        Err(err) => {
                            // Keep entry in short-term working buffer while surfacing explicit overflow error
                            if self.short_term.len() >= SHORT_TERM_CAPACITY {
                                self.short_term.pop_front();
                            }
                            self.short_term.push_back((*err.entry).clone());
                            return Err(err);
                        }
                    }
                }
                return Ok(true);
            }
            return Ok(false);
        }

        // 3. Brand-new memory entry
        let entry = MemoryEntry {
            id: Uuid::new_v4(),
            world_time: wt,
            category,
            summary: sum,
            other_npc_id,
            importance: imp,
            emotional_impact: emo,
            persisted: false,
            layer,
            tags,
            location,
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        };

        if self.short_term.len() >= SHORT_TERM_CAPACITY {
            self.short_term.pop_front();
        }
        self.short_term.push_back(entry.clone());

        // Semantic and Procedural knowledge/skills, high-importance events, or emotionally
        // intense experiences consolidate directly into long-term memory.
        let promote_directly = entry.importance >= LONG_TERM_IMPORTANCE_THRESHOLD
            || entry.emotional_impact.abs() >= 0.72
            || matches!(entry.layer, MemoryLayer::Semantic | MemoryLayer::Procedural);

        if promote_directly {
            self.push_long_term(entry)?;
            return Ok(true);
        }

        Ok(false)
    }

    fn find_evictable_long_term_index(&self) -> Option<usize> {
        self.long_term
            .iter()
            .enumerate()
            .filter(|(_, m)| m.persisted && m.importance < PROTECTED_IMPORTANCE_THRESHOLD)
            .min_by(|a, b| {
                let score_a = a.1.importance * a.1.strength;
                let score_b = b.1.importance * b.1.strength;
                score_a
                    .partial_cmp(&score_b)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.cmp(&b.0))
            })
            .map(|(i, _)| i)
    }

    /// Safely admits a memory entry into `long_term` with strict RAM bounds and zero silent data loss:
    /// 1. Never evicts important (`importance >= 0.75`) or unpersisted (`!persisted`) memories.
    /// 2. Strictly enforces `long_term.len() <= LONG_TERM_HARD_LIMIT` (`2 * LONG_TERM_CAPACITY`).
    /// 3. When `long_term` reaches `LONG_TERM_HARD_LIMIT` with no safely evictable entries, queues
    ///    the entry in bounded `deferred_long_term` (`DEFERRED_OVERFLOW_CAPACITY`) for retry after DB commit.
    /// 4. If `deferred_long_term` is also full, returns `Err(MemoryOverflowError)` with the entry
    ///    intact so the caller can explicitly handle backpressure and retry after PostgreSQL recovers.
    pub fn push_long_term(
        &mut self,
        entry: MemoryEntry,
    ) -> Result<LongTermInsertOutcome, MemoryOverflowError> {
        if let Some(existing) = self.long_term.iter_mut().find(|m| m.id == entry.id) {
            *existing = entry;
            return Ok(LongTermInsertOutcome::UpdatedExisting);
        }
        if let Some(existing) = self
            .deferred_long_term
            .iter_mut()
            .find(|m| m.id == entry.id)
        {
            *existing = entry;
            return Ok(LongTermInsertOutcome::DeferredForRetry {
                deferred_len: self.deferred_long_term.len(),
            });
        }

        if self.long_term.len() < LONG_TERM_CAPACITY {
            self.long_term.push(entry);
            return Ok(LongTermInsertOutcome::Inserted);
        }

        // At or above normal capacity: first try to evict a persisted non-protected (< 0.75) entry.
        if let Some(evict_idx) = self.find_evictable_long_term_index() {
            let evicted = self.long_term.remove(evict_idx);
            self.long_term.push(entry);
            return Ok(LongTermInsertOutcome::EvictedNonProtectedPersisted {
                evicted_id: evicted.id,
            });
        }

        // No safely evictable entries exist (all are protected >= 0.75 or unpersisted).
        // Use the strictly bounded soft buffer up to LONG_TERM_HARD_LIMIT.
        if self.long_term.len() < LONG_TERM_HARD_LIMIT {
            self.long_term.push(entry);
            return Ok(LongTermInsertOutcome::InsertedInSoftBuffer {
                long_term_len: self.long_term.len(),
            });
        }

        // Hard ceiling reached with zero safely evictable entries: queue for deferred retry.
        if self.deferred_long_term.len() < DEFERRED_OVERFLOW_CAPACITY {
            self.deferred_long_term.push_back(entry);
            return Ok(LongTermInsertOutcome::DeferredForRetry {
                deferred_len: self.deferred_long_term.len(),
            });
        }

        // Explicit backpressure: refuse to silently drop existing protected/unpersisted data
        // and refuse to grow RAM unboundedly during prolonged PostgreSQL outage.
        self.overflow_rejected_count = self.overflow_rejected_count.saturating_add(1);
        Err(MemoryOverflowError {
            entry: Box::new(entry),
            long_term_len: self.long_term.len(),
            deferred_len: self.deferred_long_term.len(),
            unpersisted_count: self.unpersisted_count(),
            protected_count: self.protected_count(),
        })
    }

    /// Explicit retry helper for an entry previously returned in `MemoryOverflowError` or
    /// replayed from the durable memory WAL after PostgreSQL recovery/restart.
    /// Preserves the original `id`, metadata, `world_time`, `importance`, and `emotional_impact`,
    /// never creates duplicates, and never marks the entry as persisted before PostgreSQL COMMIT.
    pub fn retry_push_long_term(
        &mut self,
        mut entry: MemoryEntry,
    ) -> Result<LongTermInsertOutcome, MemoryOverflowError> {
        entry.persisted = false;
        self.push_long_term(entry)
    }

    pub fn contains_id(&self, id: Uuid) -> bool {
        self.long_term.iter().any(|m| m.id == id)
            || self.deferred_long_term.iter().any(|m| m.id == id)
    }

    /// Hydrates a persisted long-term memory loaded from PostgreSQL while respecting `LONG_TERM_HARD_LIMIT`.
    pub fn hydrate_persisted_long_term(&mut self, mut entry: MemoryEntry) {
        entry.persisted = true;
        if self.long_term.iter().any(|m| m.id == entry.id) {
            return;
        }
        if self.long_term.len() < LONG_TERM_CAPACITY {
            self.long_term.push(entry);
            return;
        }
        if let Some(evict_idx) = self.find_evictable_long_term_index() {
            self.long_term.remove(evict_idx);
            self.long_term.push(entry);
            return;
        }
        if self.long_term.len() < LONG_TERM_HARD_LIMIT {
            self.long_term.push(entry);
        }
    }

    pub fn unpersisted_count(&self) -> usize {
        self.long_term.iter().filter(|m| !m.persisted).count()
            + self
                .deferred_long_term
                .iter()
                .filter(|m| !m.persisted)
                .count()
    }

    pub fn protected_count(&self) -> usize {
        self.long_term
            .iter()
            .filter(|m| m.importance >= PROTECTED_IMPORTANCE_THRESHOLD)
            .count()
            + self
                .deferred_long_term
                .iter()
                .filter(|m| m.importance >= PROTECTED_IMPORTANCE_THRESHOLD)
                .count()
    }

    pub fn has_overflow_pressure(&self) -> bool {
        self.long_term.len() >= LONG_TERM_HARD_LIMIT
            || !self.deferred_long_term.is_empty()
            || self.overflow_rejected_count > 0
    }

    /// Reconciles `long_term` and `deferred_long_term` after PostgreSQL persistence commits:
    /// 1. Compacts `long_term` back toward `LONG_TERM_CAPACITY` by evicting ONLY persisted,
    ///    non-protected (`< 0.75`) entries.
    /// 2. Promotes queued entries from `deferred_long_term` into `long_term` when safe space
    ///    is available, and releases already-persisted deferred entries when `long_term` is full
    ///    of `LONG_TERM_HARD_LIMIT` protected/unpersisted items (so they stay durably in PostgreSQL
    ///    while freeing the retry queue). Never drops unpersisted entries.
    pub fn reconcile_after_persist(&mut self) -> usize {
        while self.long_term.len() > LONG_TERM_CAPACITY {
            if let Some(evict_idx) = self.find_evictable_long_term_index() {
                self.long_term.remove(evict_idx);
            } else {
                break;
            }
        }

        let mut drained = 0usize;
        let mut remaining = VecDeque::new();
        while let Some(entry) = self.deferred_long_term.pop_front() {
            if self.long_term.iter().any(|m| m.id == entry.id) {
                drained += 1;
                continue;
            }
            if self.long_term.len() < LONG_TERM_CAPACITY {
                self.long_term.push(entry);
                drained += 1;
            } else if let Some(evict_idx) = self.find_evictable_long_term_index() {
                self.long_term.remove(evict_idx);
                self.long_term.push(entry);
                drained += 1;
            } else if self.long_term.len() < LONG_TERM_HARD_LIMIT {
                self.long_term.push(entry);
                drained += 1;
            } else if entry.persisted {
                // Already durably committed in PostgreSQL; release from RAM retry buffer
                // so `long_term` never exceeds `LONG_TERM_HARD_LIMIT` and new writes can proceed.
                drained += 1;
            } else {
                // Still unpersisted (e.g. arrived concurrently during an earlier transaction): retain.
                remaining.push_back(entry);
            }
        }
        self.deferred_long_term = remaining;
        drained
    }

    /// Periodic memory consolidation & gentle natural weakening (called hourly, NOT every tick).
    /// - High-importance memories (`>= 0.75`) are protected from decay and never deleted for age.
    /// - Low-importance memories gradually lose `strength` down to a floor; very weak minor
    ///   short-term traces fade naturally.
    pub fn consolidate_and_decay(&mut self, elapsed_game_hours: f32) {
        if !elapsed_game_hours.is_finite() || elapsed_game_hours <= 0.0 {
            return;
        }
        let decay_step = (elapsed_game_hours * 0.015).clamp(0.0, 0.15);

        for m in &mut self.short_term {
            if m.importance < PROTECTED_IMPORTANCE_THRESHOLD && m.emotional_impact.abs() < 0.65 {
                m.strength = (m.strength - decay_step).max(0.15);
            }
        }
        for m in &mut self.long_term {
            if m.importance >= PROTECTED_IMPORTANCE_THRESHOLD
                || m.emotional_impact.abs() >= 0.70
                || matches!(m.layer, MemoryLayer::Semantic | MemoryLayer::Procedural)
            {
                // Protected important/emotional/semantic/procedural memories keep high strength
                m.strength = m.strength.max(0.85);
            } else {
                // Minor long-term memories weaken gently, floor 0.25 (never uncontrollably lost)
                let rein_resist =
                    1.0 / (1.0 + (m.reinforcement_count.saturating_sub(1) as f32) * 0.4);
                m.strength = (m.strength - decay_step * 0.5 * rein_resist).max(0.25);
            }
        }
    }

    /// Associative contextual retrieval scored by:
    /// - relevance (matching NPC, context tags, location, layer)
    /// - importance
    /// - recency
    /// - emotional intensity
    /// - memory strength
    ///
    /// Bounded O(SHORT_TERM + LONG_TERM) <= 96 entries — safe for 1000+ NPCs.
    pub fn retrieve_relevant<'a>(&'a self, query: &MemoryQuery<'_>) -> Vec<RetrievedMemory<'a>> {
        let limit = if query.limit == 0 { 4 } else { query.limit };
        let mut scored: Vec<RetrievedMemory<'a>> = Vec::new();
        let mut seen: HashSet<Uuid> = HashSet::new();

        let st_len = self.short_term.len().max(1) as f32;
        let lt_len = self.long_term.len().max(1) as f32;

        let score_entry = |m: &'a MemoryEntry, recency: f32| -> f32 {
            let mut relevance = 0.0f32;
            if let Some(target_id) = query.target_npc_id {
                if m.other_npc_id == Some(target_id) {
                    relevance += 0.55;
                    if m.layer == MemoryLayer::Social {
                        relevance += 0.15;
                    }
                }
            }
            if !query.context_tags.is_empty() && !m.tags.is_empty() {
                let matches = query
                    .context_tags
                    .iter()
                    .filter(|qt| m.tags.iter().any(|t| t.eq_ignore_ascii_case(qt)))
                    .count();
                if matches > 0 {
                    relevance += (matches as f32 * 0.28).min(0.60);
                }
            }
            if let (Some(q_loc), Some(m_loc)) = (query.location, m.location.as_deref()) {
                if q_loc == m_loc {
                    relevance += 0.20;
                }
            }
            if let Some(pref) = query.preferred_layer {
                if m.layer == pref {
                    relevance += 0.15;
                }
            }

            // If caller specified specific constraints (target_npc_id or context_tags) and
            // nothing matched at all, keep score low so unrelated memories don't pollute context.
            let has_filter = query.target_npc_id.is_some()
                || !query.context_tags.is_empty()
                || query.location.is_some();
            if has_filter && relevance <= 0.0 {
                return 0.0;
            }

            let emotional_intensity = m.emotional_impact.abs();
            let base = relevance * 1.15
                + m.importance * 0.45
                + recency * 0.22
                + emotional_intensity * 0.30
                + (m.reinforcement_count.min(6) as f32 * 0.03);
            base * m.strength.clamp(0.15, 1.0)
        };

        for (idx, m) in self.short_term.iter().enumerate() {
            if seen.insert(m.id) {
                let recency = (idx as f32 + 1.0) / st_len;
                let s = score_entry(m, recency);
                if s > 0.05 {
                    scored.push(RetrievedMemory {
                        entry: m,
                        relevance_score: s,
                    });
                }
            }
        }
        for (idx, m) in self.long_term.iter().enumerate() {
            if seen.insert(m.id) {
                let recency = 0.5 * ((idx as f32 + 1.0) / lt_len);
                let s = score_entry(m, recency);
                if s > 0.05 {
                    scored.push(RetrievedMemory {
                        entry: m,
                        relevance_score: s,
                    });
                }
            }
        }
        let def_len = self.deferred_long_term.len().max(1) as f32;
        for (idx, m) in self.deferred_long_term.iter().enumerate() {
            if seen.insert(m.id) {
                let recency = 0.75 * ((idx as f32 + 1.0) / def_len);
                let s = score_entry(m, recency);
                if s > 0.05 {
                    scored.push(RetrievedMemory {
                        entry: m,
                        relevance_score: s,
                    });
                }
            }
        }

        scored.sort_by(|a, b| {
            b.relevance_score
                .partial_cmp(&a.relevance_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        scored.truncate(limit);
        scored
    }

    /// Computes a contextual memory bias [-1.0, +1.0] specifically about a person this NPC
    /// is encountering (e.g. recalling past help vs. past conflict/harm).
    pub fn social_memory_bias_for(&self, other_npc_id: Uuid) -> f32 {
        let query = MemoryQuery {
            target_npc_id: Some(other_npc_id),
            context_tags: &[
                "help",
                "conflict",
                "trust",
                "betrayal",
                "social",
                "first_meeting",
            ],
            location: None,
            preferred_layer: Some(MemoryLayer::Social),
            limit: 4,
        };
        let recalled = self.retrieve_relevant(&query);
        if recalled.is_empty() {
            return 0.0;
        }
        let mut w_sum = 0.0f32;
        let mut total_w = 0.0f32;
        for r in recalled {
            if r.entry.other_npc_id == Some(other_npc_id) {
                let w = r.relevance_score;
                w_sum += r.entry.emotional_impact * w;
                total_w += w;
            }
        }
        if total_w <= 0.0 {
            0.0
        } else {
            (w_sum / total_w).clamp(-1.0, 1.0)
        }
    }

    /// Computes a contextual caution/danger memory bias [0.0, 1.0] when facing a threat/alarm
    /// based on recalled past frightening or harmful experiences.
    pub fn danger_memory_bias(&self) -> f32 {
        let query = MemoryQuery {
            target_npc_id: None,
            context_tags: &[
                "danger",
                "gate_alarm",
                "fear",
                "loss",
                "conflict",
                "world_event",
            ],
            location: None,
            preferred_layer: Some(MemoryLayer::Emotional),
            limit: 4,
        };
        let recalled = self.retrieve_relevant(&query);
        let mut neg_acc = 0.0f32;
        for r in recalled {
            if r.entry.emotional_impact < -0.15 {
                neg_acc += (-r.entry.emotional_impact) * r.entry.importance * r.entry.strength;
            }
        }
        (neg_acc * 0.45).clamp(0.0, 1.0)
    }

    /// Returns unpersisted long-term memories (including bounded deferred overflow entries)
    /// ready for atomic delta-write into PostgreSQL.
    pub fn pending_long_term(&self) -> Vec<&MemoryEntry> {
        self.long_term
            .iter()
            .chain(self.deferred_long_term.iter())
            .filter(|m| !m.persisted)
            .collect()
    }

    /// Marks ONLY the specific memory IDs that were actually committed in a PostgreSQL transaction,
    /// then safely compacts overflow and drains `deferred_long_term`.
    pub fn mark_persisted_ids(&mut self, committed_ids: &[Uuid]) {
        if committed_ids.is_empty() {
            return;
        }
        let id_set: HashSet<Uuid> = committed_ids.iter().copied().collect();
        for m in &mut self.long_term {
            if id_set.contains(&m.id) {
                m.persisted = true;
            }
        }
        for m in &mut self.deferred_long_term {
            if id_set.contains(&m.id) {
                m.persisted = true;
            }
        }
        self.reconcile_after_persist();
    }

    pub fn has_pending_long_term(&self) -> bool {
        self.long_term.iter().any(|m| !m.persisted)
            || self.deferred_long_term.iter().any(|m| !m.persisted)
    }

    pub fn mark_all_persisted(&mut self) {
        for m in &mut self.long_term {
            m.persisted = true;
        }
        for m in &mut self.deferred_long_term {
            m.persisted = true;
        }
        self.reconcile_after_persist();
    }

    /// Computes a net emotional bias in [-1.0, 1.0] from recent episodic/emotional memories.
    pub fn recent_emotional_bias(&self) -> f32 {
        let mut weighted_sum = 0.0f32;
        let mut total_weight = 0.0f32;

        for m in self.short_term.iter().rev().take(6) {
            let w = (0.6 + m.importance) * m.strength;
            weighted_sum += m.emotional_impact * w;
            total_weight += w;
        }
        for m in self.long_term.iter().rev().take(4) {
            let w = (0.4 + m.importance * 0.8) * m.strength;
            weighted_sum += m.emotional_impact * w;
            total_weight += w;
        }

        if total_weight <= 0.0 {
            0.0
        } else {
            (weighted_sum / total_weight).clamp(-1.0, 1.0)
        }
    }

    /// Compact list of memories filtered by layer (for Character Profile UI).
    pub fn by_layer(&self, layer: MemoryLayer, limit: usize) -> Vec<MemoryEntry> {
        self.long_term
            .iter()
            .rev()
            .filter(|m| m.layer == layer)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Compact list of most recent important memories for HUD / API / snapshot views.
    /// Reserves space for recent non-promoted short-term memories even when long_term is full.
    pub fn recent_highlights(&self, limit: usize) -> Vec<MemoryEntry> {
        if limit == 0 {
            return Vec::new();
        }
        let mut combined: Vec<MemoryEntry> = Vec::with_capacity(limit);
        let short_only: Vec<&MemoryEntry> = self
            .short_term
            .iter()
            .rev()
            .filter(|m| {
                m.importance < LONG_TERM_IMPORTANCE_THRESHOLD
                    && !matches!(m.layer, MemoryLayer::Semantic | MemoryLayer::Procedural)
            })
            .collect();
        let short_quota = short_only.len().min((limit / 2).clamp(1, 4));
        let long_quota = limit.saturating_sub(short_quota);

        for lt in self.long_term.iter().rev().take(long_quota) {
            combined.push(lt.clone());
        }
        for st in short_only.into_iter().take(short_quota) {
            if !combined.iter().any(|m| m.id == st.id) {
                combined.push(st.clone());
            }
        }
        if combined.len() < limit {
            for lt in self.long_term.iter().rev().skip(long_quota) {
                if combined.len() >= limit {
                    break;
                }
                if !combined.iter().any(|m| m.id == lt.id) {
                    combined.push(lt.clone());
                }
            }
        }
        combined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(label: &str, importance: f32, persisted: bool) -> MemoryEntry {
        MemoryEntry {
            id: Uuid::new_v4(),
            world_time: "0844-04-01T09:00:00Z".to_string(),
            category: MemoryCategory::WorldEvent,
            summary: label.to_string(),
            other_npc_id: None,
            importance,
            emotional_impact: 0.35,
            persisted,
            layer: MemoryLayer::Episodic,
            tags: vec!["audit".to_string()],
            location: Some("Shiganshina".to_string()),
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        }
    }

    /// 1. Overflow with ONLY unpersisted memories:
    ///    - Strictly enforces LONG_TERM_HARD_LIMIT (2 * LONG_TERM_CAPACITY) and DEFERRED_OVERFLOW_CAPACITY.
    ///    - Never silently evicts any unpersisted memory.
    ///    - Returns explicit MemoryOverflowError once both buffers are full.
    ///    - After DB commit (`mark_persisted_ids`), compacts cleanly and explicit retry succeeds.
    #[test]
    fn memory_overflow_unpersisted_only_enforces_hard_limit_and_explicit_retry() {
        let mut mem = NpcMemory::default();
        let mut admitted_ids = Vec::new();

        for i in 0..LONG_TERM_HARD_LIMIT {
            let entry = make_entry(&format!("Несохранённая запись #{i}"), 0.70, false);
            admitted_ids.push(entry.id);
            let outcome = mem
                .push_long_term(entry)
                .expect("must fit within hard limit");
            if i < LONG_TERM_CAPACITY {
                assert_eq!(outcome, LongTermInsertOutcome::Inserted);
            } else {
                assert!(matches!(
                    outcome,
                    LongTermInsertOutcome::InsertedInSoftBuffer { .. }
                ));
            }
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(mem.deferred_long_term.len(), 0);

        // Next DEFERRED_OVERFLOW_CAPACITY entries queue cleanly for retry
        for i in 0..DEFERRED_OVERFLOW_CAPACITY {
            let entry = make_entry(&format!("Отложенная запись #{i}"), 0.70, false);
            admitted_ids.push(entry.id);
            let outcome = mem
                .push_long_term(entry)
                .expect("must enter deferred retry queue");
            assert_eq!(
                outcome,
                LongTermInsertOutcome::DeferredForRetry {
                    deferred_len: i + 1
                }
            );
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(mem.deferred_long_term.len(), DEFERRED_OVERFLOW_CAPACITY);

        // Further writes MUST return explicit MemoryOverflowError without growing RAM or dropping data
        let mut rejected_entries = Vec::new();
        for i in 0..40 {
            let entry = make_entry(&format!("Запись при переполнении #{i}"), 0.70, false);
            let err = mem.push_long_term(entry).expect_err(
                "must return explicit backpressure error when full of unpersisted data",
            );
            assert_eq!(err.long_term_len, LONG_TERM_HARD_LIMIT);
            assert_eq!(err.deferred_len, DEFERRED_OVERFLOW_CAPACITY);
            assert_eq!(
                err.unpersisted_count,
                LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY
            );
            rejected_entries.push(*err.entry);
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(mem.deferred_long_term.len(), DEFERRED_OVERFLOW_CAPACITY);
        assert_eq!(mem.overflow_rejected_count, 40);

        // Verify ZERO previously admitted unpersisted entries were evicted
        let pending_ids: Vec<Uuid> = mem.pending_long_term().into_iter().map(|m| m.id).collect();
        assert_eq!(pending_ids.len(), admitted_ids.len());
        for id in &admitted_ids {
            assert!(
                pending_ids.contains(id),
                "unpersisted memory {id} must never be dropped"
            );
        }

        // Simulate successful PostgreSQL transaction commit of all pending IDs
        mem.mark_persisted_ids(&pending_ids);
        assert!(!mem.has_pending_long_term());
        assert_eq!(mem.deferred_long_term.len(), 0);
        assert!(
            mem.long_term.len() <= LONG_TERM_CAPACITY,
            "persisted non-protected memories must compact back to LONG_TERM_CAPACITY after commit"
        );

        // Explicit retry of previously rejected entries now succeeds
        for entry in rejected_entries.into_iter().take(5) {
            let outcome = mem
                .retry_push_long_term(entry)
                .expect("retry after persistence must succeed");
            assert!(matches!(
                outcome,
                LongTermInsertOutcome::Inserted
                    | LongTermInsertOutcome::EvictedNonProtectedPersisted { .. }
            ));
        }
    }

    /// 2. Overflow with ONLY important memories (importance >= 0.75):
    ///    - NEVER evicts any important memory, even when persisted and above LONG_TERM_HARD_LIMIT.
    ///    - Strictly enforces LONG_TERM_HARD_LIMIT and DEFERRED_OVERFLOW_CAPACITY.
    ///    - Once deferred entries are persisted in DB, frees retry queue while keeping all 160 important
    ///      entries in `long_term` intact so subsequent retries can be persisted.
    #[test]
    fn memory_overflow_important_only_never_evicts_protected_memories() {
        let mut mem = NpcMemory::default();
        let mut long_term_important_ids = Vec::new();

        for i in 0..LONG_TERM_HARD_LIMIT {
            let entry = make_entry(&format!("Критическое событие #{i}"), 0.88, true);
            long_term_important_ids.push(entry.id);
            mem.push_long_term(entry)
                .expect("important entry within hard limit must succeed");
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_HARD_LIMIT);

        let mut deferred_ids = Vec::new();
        for i in 0..DEFERRED_OVERFLOW_CAPACITY {
            let entry = make_entry(&format!("Важное событие очереди #{i}"), 0.92, false);
            deferred_ids.push(entry.id);
            let outcome = mem
                .push_long_term(entry)
                .expect("important overflow entry must queue for deferred retry");
            assert!(matches!(
                outcome,
                LongTermInsertOutcome::DeferredForRetry { .. }
            ));
        }

        // Next important entry must trigger explicit MemoryOverflowError, NOT evict existing important memories
        let overflow_entry = make_entry("Сверхлимитное важное событие", 0.99, false);
        let overflow_id = overflow_entry.id;
        let err = mem
            .push_long_term(overflow_entry)
            .expect_err("must return MemoryOverflowError instead of evicting protected memories");
        assert_eq!(err.long_term_len, LONG_TERM_HARD_LIMIT);
        assert_eq!(err.deferred_len, DEFERRED_OVERFLOW_CAPACITY);
        assert_eq!(
            err.protected_count,
            LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY
        );

        // All 160 important long_term entries MUST remain untouched
        for id in &long_term_important_ids {
            assert!(
                mem.long_term.iter().any(|m| m.id == *id),
                "protected important memory {id} must NEVER be evicted"
            );
        }

        // After PostgreSQL persists the 32 deferred entries, retry queue frees while all 160 remain intact
        mem.mark_persisted_ids(&deferred_ids);
        assert_eq!(mem.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(mem.deferred_long_term.len(), 0);
        for id in &long_term_important_ids {
            assert!(mem.long_term.iter().any(|m| m.id == *id));
        }

        // Explicit retry of the rejected important memory now succeeds into deferred queue for DB save
        let retry_outcome = mem
            .retry_push_long_term(*err.entry)
            .expect("retry after DB commit must succeed");
        assert_eq!(
            retry_outcome,
            LongTermInsertOutcome::DeferredForRetry { deferred_len: 1 }
        );
        assert!(mem.pending_long_term().iter().any(|m| m.id == overflow_id));
    }

    /// 3. Overflow with mixed entries (persisted important, unpersisted non-important, persisted non-important):
    ///    - Evicts ONLY persisted non-important (< 0.75) entries in lowest importance*strength order.
    ///    - Preserves 100% of important (>= 0.75) and 100% of unpersisted entries.
    #[test]
    fn memory_overflow_mixed_entries_evicts_only_persisted_non_protected() {
        let mut mem = NpcMemory::default();
        let mut protected_ids = Vec::new();
        let mut unpersisted_ids = Vec::new();
        let mut evictable_ids = Vec::new();

        // 30 persisted important (>= 0.75)
        for i in 0..30 {
            let e = make_entry(&format!("Важная #{i}"), 0.85, true);
            protected_ids.push(e.id);
            mem.push_long_term(e).unwrap();
        }
        // 30 unpersisted non-important (< 0.75)
        for i in 0..30 {
            let e = make_entry(&format!("Несохранённая #{i}"), 0.68, false);
            unpersisted_ids.push(e.id);
            mem.push_long_term(e).unwrap();
        }
        // 20 persisted non-important (< 0.75) -> total = 80 = LONG_TERM_CAPACITY
        for i in 0..20 {
            let e = make_entry(
                &format!("Обычная сохранённая #{i}"),
                0.66 + (i as f32) * 0.002,
                true,
            );
            evictable_ids.push(e.id);
            mem.push_long_term(e).unwrap();
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_CAPACITY);

        // Push 20 new unpersisted entries -> MUST evict exactly the 20 persisted non-important entries
        for i in 0..20 {
            let e = make_entry(&format!("Новая смешанная #{i}"), 0.69, false);
            unpersisted_ids.push(e.id);
            let outcome = mem.push_long_term(e).unwrap();
            match outcome {
                LongTermInsertOutcome::EvictedNonProtectedPersisted { evicted_id } => {
                    assert!(
                        evictable_ids.contains(&evicted_id),
                        "only persisted non-protected entries may be evicted"
                    );
                }
                other => panic!("expected EvictedNonProtectedPersisted, got {other:?}"),
            }
        }
        assert_eq!(mem.long_term.len(), LONG_TERM_CAPACITY);

        // Now zero persisted non-protected entries remain -> next entries enter soft buffer up to LONG_TERM_HARD_LIMIT
        let extra = make_entry("Вход в мягкий буфер", 0.70, false);
        let extra_id = extra.id;
        unpersisted_ids.push(extra_id);
        let outcome = mem.push_long_term(extra).unwrap();
        assert_eq!(
            outcome,
            LongTermInsertOutcome::InsertedInSoftBuffer {
                long_term_len: LONG_TERM_CAPACITY + 1
            }
        );

        for id in &protected_ids {
            assert!(mem.long_term.iter().any(|m| m.id == *id));
        }
        for id in &unpersisted_ids {
            assert!(mem.long_term.iter().any(|m| m.id == *id));
        }
        for id in &evictable_ids {
            assert!(!mem.long_term.iter().any(|m| m.id == *id));
        }
    }

    /// 4. Concurrent save safety with `mark_persisted_ids()`:
    ///    - Captures pending IDs from an overflowed memory state (long_term + deferred_long_term).
    ///    - Concurrently adds new unpersisted memories while DB transaction is in-flight.
    ///    - Calls `mark_persisted_ids` ONLY for the snapshot IDs.
    ///    - Verifies concurrently added memories remain unpersisted, are NOT dropped, and
    ///      `has_pending_long_term()` remains true for the next transaction.
    #[test]
    fn memory_overflow_concurrent_save_partial_mark_persisted_ids_preserves_new_entries() {
        let mut mem = NpcMemory::default();
        for i in 0..(LONG_TERM_HARD_LIMIT + 10) {
            let e = make_entry(&format!("Снимок #{i}"), 0.70, false);
            mem.push_long_term(e).unwrap();
        }
        let snapshot_ids: Vec<Uuid> = mem.pending_long_term().into_iter().map(|m| m.id).collect();
        assert_eq!(snapshot_ids.len(), LONG_TERM_HARD_LIMIT + 10);

        // Concurrent mutations arrive in deferred queue while DB transaction is running
        let mut concurrent_ids = Vec::new();
        for i in 0..8 {
            let e = make_entry(&format!("Конкурентная запись #{i}"), 0.72, false);
            concurrent_ids.push(e.id);
            let outcome = mem.push_long_term(e).unwrap();
            assert!(matches!(
                outcome,
                LongTermInsertOutcome::DeferredForRetry { .. }
            ));
        }

        // First transaction commits ONLY snapshot_ids
        mem.mark_persisted_ids(&snapshot_ids);

        // Concurrent entries must still be unpersisted and promoted into long_term
        assert!(mem.has_pending_long_term());
        let still_pending: Vec<Uuid> = mem.pending_long_term().into_iter().map(|m| m.id).collect();
        assert_eq!(still_pending.len(), concurrent_ids.len());
        for cid in &concurrent_ids {
            assert!(
                still_pending.contains(cid),
                "concurrent memory {cid} must remain unpersisted after first commit"
            );
            assert!(
                mem.long_term.iter().any(|m| m.id == *cid && !m.persisted),
                "concurrent memory {cid} must be safely retained in long_term"
            );
        }
        assert!(mem.long_term.len() <= LONG_TERM_CAPACITY);
    }

    /// 5. Explicit error propagation from record()/record_rich(), original ID/metadata preservation,
    ///    and idempotency (zero duplicates) on repeated retry_push_long_term().
    #[test]
    fn memory_record_and_retry_preserve_ids_metadata_and_prevent_duplicates() {
        let mut mem = NpcMemory::default();
        for i in 0..(LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY) {
            let e = make_entry(&format!("Заполнение #{i}"), 0.70, false);
            mem.push_long_term(e).unwrap();
        }

        // Both record() and record_rich() MUST surface Err(MemoryOverflowError), never hide it.
        let err_record = mem
            .record(
                "0844-04-05T11:22:00Z",
                MemoryCategory::Help,
                "Спас соседа на рынке",
                None,
                0.84,
                0.76,
            )
            .expect_err("record() must explicitly return Err(MemoryOverflowError)");
        let saved_entry = (*err_record.entry).clone();
        let orig_id = saved_entry.id;

        let err_rich = mem
            .record_rich(
                "0844-04-05T11:25:00Z",
                MemoryLayer::Social,
                MemoryCategory::Conflict,
                "Острый спор у ворот",
                None,
                0.82,
                -0.65,
                vec!["gate".to_string(), "dispute".to_string()],
                Some("Ворота".to_string()),
            )
            .expect_err("record_rich() must explicitly return Err(MemoryOverflowError)");
        let rich_entry = (*err_rich.entry).clone();
        let rich_id = rich_entry.id;

        // Commit existing pending entries -> frees space
        let pending_ids: Vec<Uuid> = mem.pending_long_term().into_iter().map(|m| m.id).collect();
        mem.mark_persisted_ids(&pending_ids);

        // Retry saved_entry TWICE -> must preserve exact ID/metadata, stay persisted=false, zero duplicates
        mem.retry_push_long_term(saved_entry.clone()).unwrap();
        mem.retry_push_long_term(saved_entry.clone()).unwrap();
        mem.retry_push_long_term(rich_entry.clone()).unwrap();

        let matches: Vec<&MemoryEntry> = mem.long_term.iter().filter(|m| m.id == orig_id).collect();
        assert_eq!(
            matches.len(),
            1,
            "repeated retry with same ID must not create duplicates"
        );
        let recovered = matches[0];
        assert_eq!(recovered.id, orig_id);
        assert_eq!(recovered.world_time, "0844-04-05T11:22:00Z");
        assert!((recovered.importance - 0.84).abs() < 1e-5);
        assert!((recovered.emotional_impact - 0.76).abs() < 1e-5);
        assert!(
            !recovered.persisted,
            "retried entry must NOT be marked persisted before DB COMMIT"
        );

        let rich_recovered = mem
            .long_term
            .iter()
            .find(|m| m.id == rich_id)
            .expect("retried rich entry must be present");
        assert_eq!(rich_recovered.location.as_deref(), Some("Ворота"));
        assert!(rich_recovered.tags.contains(&"gate".to_string()));
        assert!(!rich_recovered.persisted);
    }
}
