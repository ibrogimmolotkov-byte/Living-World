use crate::domain::memory::MemoryEntry;
use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const KNOWLEDGE_CAPACITY: usize = 40;
pub const RECENT_NPC_INTERACTIONS_CAPACITY: usize = 12;
pub const WORLD_INTERACTIONS_CAPACITY: usize = 60;
pub const WORLD_SOCIAL_EVENTS_CAPACITY: usize = 60;
pub const WORLD_RUMORS_CAPACITY: usize = 30;
pub const WORLD_GROUPS_CAPACITY: usize = 16;
pub const MAX_PUBLIC_REPUTATION_SINGLE_SHIFT: f32 = 6.0;
pub const DEFAULT_RUMOR_MAX_SPREAD: u32 = 6;

/// All 20 autonomous Stage 2.2 social interaction types.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum SocialInteractionKind {
    Greeting,
    SmallTalk,
    DeepConversation,
    SharingNews,
    AskingForHelp,
    OfferingHelp,
    Compliment,
    Criticism,
    Argument,
    Apology,
    Reconciliation,
    Joke,
    Comfort,
    Invitation,
    Refusal,
    Gossip,
    Promise,
    Betrayal,
    Cooperation,
    Conflict,
}

impl SocialInteractionKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Greeting => "Greeting",
            Self::SmallTalk => "SmallTalk",
            Self::DeepConversation => "DeepConversation",
            Self::SharingNews => "SharingNews",
            Self::AskingForHelp => "AskingForHelp",
            Self::OfferingHelp => "OfferingHelp",
            Self::Compliment => "Compliment",
            Self::Criticism => "Criticism",
            Self::Argument => "Argument",
            Self::Apology => "Apology",
            Self::Reconciliation => "Reconciliation",
            Self::Joke => "Joke",
            Self::Comfort => "Comfort",
            Self::Invitation => "Invitation",
            Self::Refusal => "Refusal",
            Self::Gossip => "Gossip",
            Self::Promise => "Promise",
            Self::Betrayal => "Betrayal",
            Self::Cooperation => "Cooperation",
            Self::Conflict => "Conflict",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Greeting" => Self::Greeting,
            "SmallTalk" => Self::SmallTalk,
            "DeepConversation" => Self::DeepConversation,
            "SharingNews" => Self::SharingNews,
            "AskingForHelp" => Self::AskingForHelp,
            "OfferingHelp" => Self::OfferingHelp,
            "Compliment" => Self::Compliment,
            "Criticism" => Self::Criticism,
            "Argument" => Self::Argument,
            "Apology" => Self::Apology,
            "Reconciliation" => Self::Reconciliation,
            "Joke" => Self::Joke,
            "Comfort" => Self::Comfort,
            "Invitation" => Self::Invitation,
            "Refusal" => Self::Refusal,
            "Gossip" => Self::Gossip,
            "Promise" => Self::Promise,
            "Betrayal" => Self::Betrayal,
            "Cooperation" => Self::Cooperation,
            "Conflict" => Self::Conflict,
            _ => Self::SmallTalk,
        }
    }

    pub fn label_ru(&self) -> &'static str {
        match self {
            Self::Greeting => "Приветствие",
            Self::SmallTalk => "Короткий разговор",
            Self::DeepConversation => "Разговор по душам",
            Self::SharingNews => "Обмен новостями",
            Self::AskingForHelp => "Просьба о помощи",
            Self::OfferingHelp => "Предложение помощи",
            Self::Compliment => "Комплимент",
            Self::Criticism => "Критика",
            Self::Argument => "Спор",
            Self::Apology => "Извинение",
            Self::Reconciliation => "Примирение",
            Self::Joke => "Шутка",
            Self::Comfort => "Утешение",
            Self::Invitation => "Приглашение",
            Self::Refusal => "Отказ",
            Self::Gossip => "Сплетни",
            Self::Promise => "Обещание",
            Self::Betrayal => "Предательство",
            Self::Cooperation => "Сотрудничество",
            Self::Conflict => "Конфликт",
        }
    }

    pub fn is_negative(&self) -> bool {
        matches!(
            self,
            Self::Criticism | Self::Argument | Self::Refusal | Self::Betrayal | Self::Conflict
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InteractionOutcome {
    Positive,
    Neutral,
    Negative,
    Refused,
    Escalated,
}

impl InteractionOutcome {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Positive => "Positive",
            Self::Neutral => "Neutral",
            Self::Negative => "Negative",
            Self::Refused => "Refused",
            Self::Escalated => "Escalated",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Positive" => Self::Positive,
            "Negative" => Self::Negative,
            "Refused" => Self::Refused,
            "Escalated" => Self::Escalated,
            _ => Self::Neutral,
        }
    }
}

/// Complete record of a real social interaction between two NPCs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SocialInteractionRecord {
    pub id: Uuid,
    pub initiator_id: Uuid,
    pub initiator_name: String,
    pub recipient_id: Uuid,
    pub recipient_name: String,
    pub kind: SocialInteractionKind,
    pub reason: String,
    pub context: String,
    pub world_time: String,
    pub location_name: String,
    pub outcome: InteractionOutcome,
    pub summary: String,
    #[serde(default)]
    pub initiator_trust_delta: f32,
    #[serde(default)]
    pub recipient_trust_delta: f32,
    #[serde(default)]
    pub initiator_friendship_delta: f32,
    #[serde(default)]
    pub recipient_friendship_delta: f32,
    #[serde(skip)]
    pub persisted: bool,
}

/// Real sources of NPC knowledge — strictly no global omniscience.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InformationSourceKind {
    PersonalObservation,
    EyewitnessAccount,
    AcquaintanceReport,
    Rumor,
    PublicEvent,
    ProfessionalChannel,
}

impl InformationSourceKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::PersonalObservation => "PersonalObservation",
            Self::EyewitnessAccount => "EyewitnessAccount",
            Self::AcquaintanceReport => "AcquaintanceReport",
            Self::Rumor => "Rumor",
            Self::PublicEvent => "PublicEvent",
            Self::ProfessionalChannel => "ProfessionalChannel",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "PersonalObservation" => Self::PersonalObservation,
            "EyewitnessAccount" => Self::EyewitnessAccount,
            "AcquaintanceReport" => Self::AcquaintanceReport,
            "Rumor" => Self::Rumor,
            "PublicEvent" => Self::PublicEvent,
            "ProfessionalChannel" => Self::ProfessionalChannel,
            _ => Self::Rumor,
        }
    }

    pub fn base_reliability(&self) -> f32 {
        match self {
            Self::PersonalObservation => 0.96,
            Self::EyewitnessAccount => 0.84,
            Self::ProfessionalChannel => 0.78,
            Self::PublicEvent => 0.88,
            Self::AcquaintanceReport => 0.68,
            Self::Rumor => 0.48,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum VerificationStatus {
    #[default]
    Unverified,
    Doubtful,
    Verified,
    Refuted,
}

impl VerificationStatus {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Unverified => "Unverified",
            Self::Doubtful => "Doubtful",
            Self::Verified => "Verified",
            Self::Refuted => "Refuted",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Doubtful" => Self::Doubtful,
            "Verified" => Self::Verified,
            "Refuted" => Self::Refuted,
            _ => Self::Unverified,
        }
    }
}

/// Piece of information or rumor known to a specific NPC.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcInformationItem {
    pub id: Uuid,
    pub npc_id: Uuid,
    #[serde(default)]
    pub event_id: Option<Uuid>,
    #[serde(default)]
    pub subject_npc_id: Option<Uuid>,
    #[serde(default)]
    pub subject_name: String,
    pub topic: String,
    pub content: String,
    pub source_kind: InformationSourceKind,
    #[serde(default)]
    pub received_from_npc_id: Option<Uuid>,
    #[serde(default)]
    pub received_from_name: Option<String>,
    pub received_at: String,
    pub reliability: f32,
    #[serde(default)]
    pub transmission_count: u16,
    #[serde(default)]
    pub distortion_level: f32,
    #[serde(default)]
    pub emotional_tone: f32,
    #[serde(default)]
    pub verification_status: VerificationStatus,
    #[serde(default)]
    pub is_eyewitness: bool,
    #[serde(skip)]
    pub persisted: bool,
}

/// Per-NPC non-omniscient knowledge base.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NpcKnowledgeBase {
    #[serde(default)]
    pub items: Vec<NpcInformationItem>,
}

impl NpcKnowledgeBase {
    pub fn knows_event(&self, event_id: Uuid) -> bool {
        self.items
            .iter()
            .any(|item| item.event_id == Some(event_id))
    }

    pub fn get_by_event(&self, event_id: Uuid) -> Option<&NpcInformationItem> {
        self.items
            .iter()
            .find(|item| item.event_id == Some(event_id))
    }

    /// Records a new piece of information or updates an existing item for the same `event_id`
    /// when a more reliable or eyewitness source arrives. Never drops unpersisted entries.
    pub fn record_information(&mut self, mut item: NpcInformationItem) -> bool {
        item.reliability = item.reliability.clamp(0.05, 1.0);
        item.distortion_level = item.distortion_level.clamp(0.0, 1.0);
        item.emotional_tone = item.emotional_tone.clamp(-1.0, 1.0);

        if let Some(event_id) = item.event_id {
            if let Some(existing) = self
                .items
                .iter_mut()
                .find(|entry| entry.event_id == Some(event_id))
            {
                if item.is_eyewitness || item.reliability > existing.reliability + 0.08 {
                    existing.reliability = item.reliability.max(existing.reliability);
                    existing.verification_status = if item.is_eyewitness {
                        VerificationStatus::Verified
                    } else {
                        item.verification_status
                    };
                    existing.is_eyewitness |= item.is_eyewitness;
                    existing.distortion_level =
                        existing.distortion_level.min(item.distortion_level);
                    existing.persisted = false;
                    return true;
                }
                return false;
            }
        }

        self.items.push(item);
        if self.items.len() > KNOWLEDGE_CAPACITY {
            if let Some(evict_idx) = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.persisted && !entry.is_eyewitness)
                .min_by(|(_, a), (_, b)| {
                    a.reliability
                        .partial_cmp(&b.reliability)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(idx, _)| idx)
            {
                self.items.remove(evict_idx);
            }
        }
        true
    }

    pub fn pending_unpersisted(&self) -> Vec<&NpcInformationItem> {
        self.items.iter().filter(|item| !item.persisted).collect()
    }

    pub fn mark_persisted_ids(&mut self, ids: &[Uuid]) {
        for item in &mut self.items {
            if ids.contains(&item.id) {
                item.persisted = true;
            }
        }
    }
}

/// Single step in the spread history of a rumor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RumorTransmission {
    pub id: Uuid,
    pub rumor_id: Uuid,
    pub from_npc_id: Uuid,
    pub from_name: String,
    pub to_npc_id: Uuid,
    pub to_name: String,
    pub world_time: String,
    pub accepted: bool,
    pub distorted: bool,
    pub reliability_after: f32,
    #[serde(skip)]
    pub persisted: bool,
}

/// World-level rumor grounded in a real simulated event (`source_event_id`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RumorRecord {
    pub id: Uuid,
    pub source_event_id: Uuid,
    pub origin_npc_id: Uuid,
    pub origin_npc_name: String,
    #[serde(default)]
    pub subject_npc_id: Option<Uuid>,
    #[serde(default)]
    pub subject_name: String,
    pub topic: String,
    pub original_claim: String,
    pub current_claim: String,
    pub reliability: f32,
    pub emotional_tone: f32,
    pub spread_count: u32,
    #[serde(default = "default_max_spread")]
    pub max_spread: u32,
    #[serde(default)]
    pub verification_status: VerificationStatus,
    pub created_at: String,
    pub last_spread_at: String,
    #[serde(default)]
    pub transmissions: Vec<RumorTransmission>,
    #[serde(skip)]
    pub persisted: bool,
}

fn default_max_spread() -> u32 {
    DEFAULT_RUMOR_MAX_SPREAD
}

impl RumorRecord {
    pub fn can_spread(&self) -> bool {
        self.spread_count < self.max_spread
            && self.verification_status != VerificationStatus::Refuted
    }

    pub fn has_reached_npc(&self, npc_id: Uuid) -> bool {
        self.origin_npc_id == npc_id
            || self
                .transmissions
                .iter()
                .any(|tx| tx.to_npc_id == npc_id || tx.from_npc_id == npc_id)
    }
}

/// Observer-specific personal opinion of one NPC about another NPC.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReputationOpinion {
    pub target_npc_id: Uuid,
    pub target_name: String,
    /// Personal assessment (-100.0..=100.0)
    pub score: f32,
    /// Confidence in this assessment (0.0..=1.0)
    pub confidence: f32,
    #[serde(default)]
    pub known_deeds: Vec<String>,
    pub last_updated: String,
}

/// Multi-layer reputation profile for an NPC — strictly separating personal,
/// acquaintance, professional, and district-wide public reputation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcReputationProfile {
    /// Average direct personal opinion among NPCs who know this resident (-100..=100)
    #[serde(default)]
    pub personal_reputation: f32,
    /// Reputation among acquaintances, neighbors, and friends (-100..=100)
    #[serde(default)]
    pub acquaintance_reputation: f32,
    /// Reputation for work reliability, craft, or duty (-100..=100)
    #[serde(default)]
    pub professional_reputation: f32,
    /// Slow-moving district-wide public reputation (-100..=100)
    #[serde(default)]
    pub public_reputation: f32,
    /// Concrete known deeds or incidents shaping this reputation
    #[serde(default)]
    pub known_deeds: Vec<String>,
}

impl Default for NpcReputationProfile {
    fn default() -> Self {
        Self {
            personal_reputation: 12.0,
            acquaintance_reputation: 14.0,
            professional_reputation: 20.0,
            public_reputation: 10.0,
            known_deeds: Vec::new(),
        }
    }
}

impl NpcReputationProfile {
    pub fn clamp_all(&mut self) {
        for v in [
            &mut self.personal_reputation,
            &mut self.acquaintance_reputation,
            &mut self.professional_reputation,
            &mut self.public_reputation,
        ] {
            if !v.is_finite() {
                *v = 0.0;
            }
            *v = v.clamp(-100.0, 100.0);
        }
    }

    /// Public reputation changes slowly; a single rumor or incident cannot swing the whole district instantly.
    pub fn apply_public_shift(&mut self, delta: f32) {
        let bounded = delta.clamp(
            -MAX_PUBLIC_REPUTATION_SINGLE_SHIFT,
            MAX_PUBLIC_REPUTATION_SINGLE_SHIFT,
        );
        self.public_reputation = (self.public_reputation + bounded).clamp(-100.0, 100.0);
    }

    pub fn record_deed(&mut self, deed: String) {
        if deed.is_empty() || self.known_deeds.iter().any(|existing| existing == &deed) {
            return;
        }
        self.known_deeds.push(deed);
        if self.known_deeds.len() > 8 {
            self.known_deeds.remove(0);
        }
    }
}

/// Emergent social group categories.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SocialGroupKind {
    FriendsCircle,
    InterestGroup,
    ProfessionalCircle,
    NeighborhoodCommunity,
    MutualAidGroup,
    RivalFaction,
}

impl SocialGroupKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::FriendsCircle => "FriendsCircle",
            Self::InterestGroup => "InterestGroup",
            Self::ProfessionalCircle => "ProfessionalCircle",
            Self::NeighborhoodCommunity => "NeighborhoodCommunity",
            Self::MutualAidGroup => "MutualAidGroup",
            Self::RivalFaction => "RivalFaction",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "FriendsCircle" => Self::FriendsCircle,
            "InterestGroup" => Self::InterestGroup,
            "ProfessionalCircle" => Self::ProfessionalCircle,
            "NeighborhoodCommunity" => Self::NeighborhoodCommunity,
            "MutualAidGroup" => Self::MutualAidGroup,
            "RivalFaction" => Self::RivalFaction,
            _ => Self::FriendsCircle,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SocialGroupEvent {
    pub id: Uuid,
    pub group_id: Uuid,
    pub world_time: String,
    pub event_type: String,
    pub summary: String,
    #[serde(skip)]
    pub persisted: bool,
}

/// Emergent social group formed from real relationships, shared interests, work, or neighborhood.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SocialGroup {
    pub id: Uuid,
    pub name: String,
    pub kind: SocialGroupKind,
    #[serde(default)]
    pub shared_interests: Vec<String>,
    pub member_ids: Vec<Uuid>,
    #[serde(default)]
    pub member_names: Vec<String>,
    #[serde(default)]
    pub leader_npc_id: Option<Uuid>,
    #[serde(default)]
    pub leader_name: Option<String>,
    pub cohesion: f32,
    #[serde(default)]
    pub internal_tension: f32,
    pub created_at: String,
    #[serde(default)]
    pub history: Vec<SocialGroupEvent>,
    #[serde(skip)]
    pub dirty: bool,
}

/// Compact per-NPC group membership view included in `NpcState`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcGroupMembershipView {
    pub group_id: Uuid,
    pub group_name: String,
    pub kind: SocialGroupKind,
    pub is_leader: bool,
    pub leader_name: Option<String>,
    pub member_count: usize,
    pub cohesion: f32,
    #[serde(default)]
    pub shared_interests: Vec<String>,
}

/// All 14 Stage 2.2 social events that actually happen in the simulation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SocialEventKind {
    AcquaintanceFormed,
    FriendshipFormed,
    Quarrel,
    Reconciliation,
    TrustBroken,
    TrustRestored,
    RivalryStarted,
    RumorSpread,
    PublicConflict,
    MutualAid,
    GroupCreated,
    GroupJoined,
    GroupLeft,
    LeadershipChanged,
}

impl SocialEventKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::AcquaintanceFormed => "AcquaintanceFormed",
            Self::FriendshipFormed => "FriendshipFormed",
            Self::Quarrel => "Quarrel",
            Self::Reconciliation => "Reconciliation",
            Self::TrustBroken => "TrustBroken",
            Self::TrustRestored => "TrustRestored",
            Self::RivalryStarted => "RivalryStarted",
            Self::RumorSpread => "RumorSpread",
            Self::PublicConflict => "PublicConflict",
            Self::MutualAid => "MutualAid",
            Self::GroupCreated => "GroupCreated",
            Self::GroupJoined => "GroupJoined",
            Self::GroupLeft => "GroupLeft",
            Self::LeadershipChanged => "LeadershipChanged",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "AcquaintanceFormed" => Self::AcquaintanceFormed,
            "FriendshipFormed" => Self::FriendshipFormed,
            "Quarrel" => Self::Quarrel,
            "Reconciliation" => Self::Reconciliation,
            "TrustBroken" => Self::TrustBroken,
            "TrustRestored" => Self::TrustRestored,
            "RivalryStarted" => Self::RivalryStarted,
            "RumorSpread" => Self::RumorSpread,
            "PublicConflict" => Self::PublicConflict,
            "MutualAid" => Self::MutualAid,
            "GroupCreated" => Self::GroupCreated,
            "GroupJoined" => Self::GroupJoined,
            "GroupLeft" => Self::GroupLeft,
            "LeadershipChanged" => Self::LeadershipChanged,
            _ => Self::AcquaintanceFormed,
        }
    }
}

/// Persisted record of a simulated social event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SocialEventRecord {
    pub id: Uuid,
    pub kind: SocialEventKind,
    pub world_time: String,
    pub location_name: String,
    pub primary_npc_id: Uuid,
    pub primary_npc_name: String,
    #[serde(default)]
    pub secondary_npc_id: Option<Uuid>,
    #[serde(default)]
    pub secondary_npc_name: Option<String>,
    #[serde(default)]
    pub group_id: Option<Uuid>,
    pub summary: String,
    pub emotional_impact: f32,
    #[serde(skip)]
    pub persisted: bool,
}

/// World-level social simulation state (interactions, events, rumors, groups, pair cooldowns).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorldSocialState {
    #[serde(default)]
    pub recent_interactions: Vec<SocialInteractionRecord>,
    #[serde(default)]
    pub social_events: Vec<SocialEventRecord>,
    #[serde(default)]
    pub rumors: Vec<RumorRecord>,
    #[serde(default)]
    pub groups: Vec<SocialGroup>,
    #[serde(skip)]
    pub pair_cooldowns: HashMap<(Uuid, Uuid), f32>,
    #[serde(skip)]
    pub last_pair_interaction: HashMap<(Uuid, Uuid), SocialInteractionKind>,
    #[serde(skip)]
    pub group_eval_cooldown: f32,
    /// Bounded in-memory handoff queue of `(npc_id, MemoryEntry)` records awaiting non-blocking
    /// `retry_push_long_term()` after a `MemoryOverflowError` (mirrored to durable WAL by engine).
    #[serde(skip)]
    pub pending_memory_retries: VecDeque<(Uuid, MemoryEntry)>,
    /// Diagnostic count of entries that overflowed `pending_memory_retries` and were routed to durable WAL.
    #[serde(skip)]
    pub retry_queue_overflow_count: u64,
    /// Diagnostic count of durable WAL write failures observed by the world runtime.
    #[serde(skip)]
    pub wal_write_failures: u64,
    /// Diagnostic count of background WAL `JoinError` events (panic or cancellation).
    #[serde(skip)]
    pub wal_join_errors: u64,
    /// Safety buffer preserving overflow entries whenever a background WAL write fails or panics,
    /// so entries are retried on the next tick or saved directly on PostgreSQL COMMIT with zero loss.
    #[serde(skip)]
    pub wal_retry_outbox: VecDeque<(Uuid, MemoryEntry)>,
}

pub const MAX_PENDING_MEMORY_RETRIES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryEnqueueOutcome {
    Enqueued { queue_len: usize },
    AlreadyQueued { id: Uuid },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetryQueueFullError {
    pub npc_id: Uuid,
    pub entry: Box<MemoryEntry>,
    pub queue_len: usize,
    pub capacity: usize,
}

impl std::fmt::Display for RetryQueueFullError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "local memory retry queue full ({}/{}) for npc {} entry {}",
            self.queue_len, self.capacity, self.npc_id, self.entry.id
        )
    }
}

impl std::error::Error for RetryQueueFullError {}

impl WorldSocialState {
    pub fn canonical_pair(a: Uuid, b: Uuid) -> (Uuid, Uuid) {
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    }

    pub fn is_pair_on_cooldown(&self, a: Uuid, b: Uuid) -> bool {
        let pair = Self::canonical_pair(a, b);
        self.pair_cooldowns.get(&pair).copied().unwrap_or(0.0) > 0.0
    }

    pub fn set_pair_cooldown(
        &mut self,
        a: Uuid,
        b: Uuid,
        seconds: f32,
        kind: SocialInteractionKind,
    ) {
        let pair = Self::canonical_pair(a, b);
        self.pair_cooldowns.insert(pair, seconds.max(1.0));
        self.last_pair_interaction.insert(pair, kind);
    }

    pub fn last_interaction_for_pair(&self, a: Uuid, b: Uuid) -> Option<SocialInteractionKind> {
        let pair = Self::canonical_pair(a, b);
        self.last_pair_interaction.get(&pair).copied()
    }

    pub fn decay_cooldowns(&mut self, dt_seconds: f32) {
        self.pair_cooldowns.retain(|_, remaining| {
            *remaining -= dt_seconds;
            *remaining > 0.0
        });
        if self.group_eval_cooldown > 0.0 {
            self.group_eval_cooldown = (self.group_eval_cooldown - dt_seconds).max(0.0);
        }
    }

    pub fn push_interaction(&mut self, record: SocialInteractionRecord) {
        self.recent_interactions.push(record);
        if self.recent_interactions.len() > WORLD_INTERACTIONS_CAPACITY {
            if let Some(idx) = self.recent_interactions.iter().position(|r| r.persisted) {
                self.recent_interactions.remove(idx);
            }
        }
    }

    pub fn push_event(&mut self, event: SocialEventRecord) {
        self.social_events.push(event);
        if self.social_events.len() > WORLD_SOCIAL_EVENTS_CAPACITY {
            if let Some(idx) = self.social_events.iter().position(|e| e.persisted) {
                self.social_events.remove(idx);
            }
        }
    }

    pub fn push_rumor(&mut self, rumor: RumorRecord) {
        self.rumors.push(rumor);
        if self.rumors.len() > WORLD_RUMORS_CAPACITY {
            if let Some(idx) = self
                .rumors
                .iter()
                .position(|r| r.persisted && !r.can_spread())
                .or_else(|| self.rumors.iter().position(|r| r.persisted))
            {
                self.rumors.remove(idx);
            }
        }
    }

    /// Enqueues an overflowed memory entry for non-blocking retry (deduplicated strictly by exact
    /// `entry.id`, preserving original UUID and metadata, bounded to `MAX_PENDING_MEMORY_RETRIES`).
    /// Returns explicit `Err(RetryQueueFullError)` with the entry intact when full so callers MUST
    /// route it to durable WAL instead of silently dropping it.
    /// Buffers entries whose WAL write failed or whose background task returned `JoinError`,
    /// deduplicating by `entry.id` so no entry is silently lost.
    pub fn buffer_wal_retry_entries(&mut self, entries: Vec<(Uuid, MemoryEntry)>) -> usize {
        let mut added = 0usize;
        for (npc_id, entry) in entries {
            let already_in_outbox = self
                .wal_retry_outbox
                .iter()
                .any(|(_, existing)| existing.id == entry.id);
            if !already_in_outbox {
                self.wal_retry_outbox.push_back((npc_id, entry));
                added += 1;
            }
        }
        added
    }

    pub fn enqueue_memory_retry(
        &mut self,
        npc_id: Uuid,
        mut entry: MemoryEntry,
    ) -> Result<RetryEnqueueOutcome, RetryQueueFullError> {
        entry.persisted = false;
        if self
            .pending_memory_retries
            .iter()
            .any(|(nid, e)| *nid == npc_id && e.id == entry.id)
        {
            return Ok(RetryEnqueueOutcome::AlreadyQueued { id: entry.id });
        }
        if self.pending_memory_retries.len() >= MAX_PENDING_MEMORY_RETRIES {
            self.retry_queue_overflow_count = self.retry_queue_overflow_count.saturating_add(1);
            return Err(RetryQueueFullError {
                npc_id,
                entry: Box::new(entry),
                queue_len: self.pending_memory_retries.len(),
                capacity: MAX_PENDING_MEMORY_RETRIES,
            });
        }
        self.pending_memory_retries.push_back((npc_id, entry));
        Ok(RetryEnqueueOutcome::Enqueued {
            queue_len: self.pending_memory_retries.len(),
        })
    }

    pub fn has_pending_memory_retries(&self) -> bool {
        !self.pending_memory_retries.is_empty()
    }

    pub fn has_pending_persistence(&self) -> bool {
        self.recent_interactions.iter().any(|r| !r.persisted)
            || self.social_events.iter().any(|e| !e.persisted)
            || self
                .rumors
                .iter()
                .any(|r| !r.persisted || r.transmissions.iter().any(|t| !t.persisted))
            || self
                .groups
                .iter()
                .any(|g| g.dirty || g.history.iter().any(|h| !h.persisted))
            || !self.pending_memory_retries.is_empty()
            || !self.wal_retry_outbox.is_empty()
    }

    pub fn mark_persisted_ids(
        &mut self,
        interaction_ids: &[Uuid],
        event_ids: &[Uuid],
        rumor_ids: &[Uuid],
        transmission_ids: &[Uuid],
        group_ids: &[Uuid],
        group_event_ids: &[Uuid],
    ) {
        for r in &mut self.recent_interactions {
            if interaction_ids.contains(&r.id) {
                r.persisted = true;
            }
        }
        for e in &mut self.social_events {
            if event_ids.contains(&e.id) {
                e.persisted = true;
            }
        }
        for rumor in &mut self.rumors {
            if rumor_ids.contains(&rumor.id) {
                rumor.persisted = true;
            }
            for tx in &mut rumor.transmissions {
                if transmission_ids.contains(&tx.id) {
                    tx.persisted = true;
                }
            }
        }
        for group in &mut self.groups {
            if group_ids.contains(&group.id) {
                group.dirty = false;
            }
            for h in &mut group.history {
                if group_event_ids.contains(&h.id) {
                    h.persisted = true;
                }
            }
        }
    }

    pub fn memberships_for_npc(&self, npc_id: Uuid) -> Vec<NpcGroupMembershipView> {
        self.groups
            .iter()
            .filter(|g| g.member_ids.contains(&npc_id))
            .map(|g| NpcGroupMembershipView {
                group_id: g.id,
                group_name: g.name.clone(),
                kind: g.kind,
                is_leader: g.leader_npc_id == Some(npc_id),
                leader_name: g.leader_name.clone(),
                member_count: g.member_ids.len(),
                cohesion: g.cohesion,
                shared_interests: g.shared_interests.clone(),
            })
            .collect()
    }
}
