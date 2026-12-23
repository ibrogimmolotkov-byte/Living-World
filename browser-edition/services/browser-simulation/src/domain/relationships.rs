use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::personality::{EmotionalState, Personality, PsychologicalProfile};

/// Maximum per-interaction gradual shift for normal social interactions.
pub const MAX_NORMAL_RELATIONSHIP_DELTA: f32 = 12.0;
/// Maximum per-interaction shift for extreme events (betrayal, rescue, life-saving help).
pub const MAX_EXTREME_RELATIONSHIP_DELTA: f32 = 25.0;
/// Maximum history milestones kept per directed relationship pair.
pub const RELATIONSHIP_HISTORY_CAPACITY: usize = 10;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RelationshipKind {
    Stranger,
    Acquaintance,
    Colleague,
    Neighbor,
    Friend,
    Rival,
    Family,
}

impl RelationshipKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            RelationshipKind::Stranger => "Stranger",
            RelationshipKind::Acquaintance => "Acquaintance",
            RelationshipKind::Colleague => "Colleague",
            RelationshipKind::Neighbor => "Neighbor",
            RelationshipKind::Friend => "Friend",
            RelationshipKind::Rival => "Rival",
            RelationshipKind::Family => "Family",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Acquaintance" => RelationshipKind::Acquaintance,
            "Colleague" => RelationshipKind::Colleague,
            "Neighbor" => RelationshipKind::Neighbor,
            "Friend" => RelationshipKind::Friend,
            "Rival" => RelationshipKind::Rival,
            "Family" => RelationshipKind::Family,
            _ => RelationshipKind::Stranger,
        }
    }
}

/// Concise milestone in the shared history between two NPCs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipHistoryEntry {
    pub world_time: String,
    pub summary: String,
    pub trust_delta: f32,
    pub friendship_delta: f32,
}

/// Stage 2.2 multi-dimensional human relationship metrics (14 distinct dimensions — never collapsed into one number).
/// All fields default cleanly for backward compatibility with Stage 2.0 / 2.1 saves.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipMetrics {
    /// Дружба (0.0..=100.0)
    #[serde(default)]
    pub friendship: f32,
    /// Симпатия / теплота (0.0..=100.0)
    #[serde(default)]
    pub affection: f32,
    /// Уважение (0.0..=100.0)
    #[serde(default = "default_neutral_respect")]
    pub respect: f32,
    /// Романтическая симпатия, если применимо (0.0..=100.0)
    #[serde(default)]
    pub attraction: f32,
    /// Страх перед конкретным NPC (0.0..=100.0)
    #[serde(default)]
    pub fear: f32,
    /// Неприязнь (0.0..=100.0)
    #[serde(default)]
    pub dislike: f32,
    /// Обида (0.0..=100.0)
    #[serde(default)]
    pub resentment: f32,
    /// Соперничество (0.0..=100.0)
    #[serde(default)]
    pub rivalry: f32,
    /// Преданность (0.0..=100.0)
    #[serde(default)]
    pub loyalty: f32,
    /// Благодарность (0.0..=100.0)
    #[serde(default)]
    pub gratitude: f32,
    /// Ревность / зависть (0.0..=100.0)
    #[serde(default)]
    pub jealousy: f32,
    /// Враждебность (0.0..=100.0)
    #[serde(default)]
    pub hostility: f32,
}

fn default_neutral_respect() -> f32 {
    35.0
}

impl RelationshipMetrics {
    pub fn clamp_all(&mut self) {
        for v in [
            &mut self.friendship,
            &mut self.affection,
            &mut self.respect,
            &mut self.attraction,
            &mut self.fear,
            &mut self.dislike,
            &mut self.resentment,
            &mut self.rivalry,
            &mut self.loyalty,
            &mut self.gratitude,
            &mut self.jealousy,
            &mut self.hostility,
        ] {
            if !v.is_finite() {
                *v = 0.0;
            }
            *v = v.clamp(0.0, 100.0);
        }
    }

    /// Derives plausible baseline Stage 2.2 metrics from legacy Stage 2.0/2.1 affinity/trust/familiarity/kind.
    pub fn from_legacy(affinity: i16, trust: i16, familiarity: u8, kind: RelationshipKind) -> Self {
        let aff_pos = (affinity.max(0) as f32).clamp(0.0, 100.0);
        let aff_neg = ((-affinity).max(0) as f32).clamp(0.0, 100.0);
        let trust_pos = (trust.max(0) as f32).clamp(0.0, 100.0);
        let fam = familiarity as f32;

        let mut m = Self {
            friendship: match kind {
                RelationshipKind::Friend => (aff_pos * 0.85 + fam * 0.25).clamp(40.0, 100.0),
                RelationshipKind::Family => (aff_pos * 0.7 + 45.0).clamp(45.0, 100.0),
                _ => (aff_pos * 0.65 + fam * 0.15).clamp(0.0, 100.0),
            },
            affection: (aff_pos * 0.75 + trust_pos * 0.15).clamp(0.0, 100.0),
            respect: (35.0 + trust_pos * 0.45 - aff_neg * 0.30).clamp(0.0, 100.0),
            attraction: 0.0,
            fear: (aff_neg * 0.25).clamp(0.0, 100.0),
            dislike: (aff_neg * 0.85).clamp(0.0, 100.0),
            resentment: (aff_neg * 0.55).clamp(0.0, 100.0),
            rivalry: if kind == RelationshipKind::Rival {
                (35.0 + aff_neg * 0.55).clamp(35.0, 100.0)
            } else {
                (aff_neg * 0.30).clamp(0.0, 100.0)
            },
            loyalty: match kind {
                RelationshipKind::Family => (55.0 + trust_pos * 0.35).clamp(0.0, 100.0),
                RelationshipKind::Friend => (trust_pos * 0.65 + aff_pos * 0.20).clamp(0.0, 100.0),
                _ => (trust_pos * 0.35).clamp(0.0, 100.0),
            },
            gratitude: (aff_pos * 0.25).clamp(0.0, 100.0),
            jealousy: 0.0,
            hostility: (aff_neg * 0.65).clamp(0.0, 100.0),
        };
        m.clamp_all();
        m
    }

    pub fn is_all_zero(&self) -> bool {
        self.friendship == 0.0
            && self.affection == 0.0
            && self.respect == 0.0
            && self.attraction == 0.0
            && self.fear == 0.0
            && self.dislike == 0.0
            && self.resentment == 0.0
            && self.rivalry == 0.0
            && self.loyalty == 0.0
            && self.gratitude == 0.0
            && self.jealousy == 0.0
            && self.hostility == 0.0
    }
}

/// Bounded delta applied to a directed relationship after a real social interaction or witnessed event.
#[derive(Debug, Clone, Default)]
pub struct RelationshipDelta {
    pub trust: f32,
    pub friendship: f32,
    pub affection: f32,
    pub respect: f32,
    pub attraction: f32,
    pub fear: f32,
    pub dislike: f32,
    pub resentment: f32,
    pub rivalry: f32,
    pub loyalty: f32,
    pub gratitude: f32,
    pub jealousy: f32,
    pub hostility: f32,
    pub familiarity: u8,
    pub extreme_event: bool,
}

impl RelationshipDelta {
    /// Scales a raw relationship delta according to the observer's personality,
    /// psychological profile, and current emotional state so identical actions
    /// affect different characters differently, while enforcing strict gradual bounds.
    pub fn modulate_for_character(
        &self,
        personality: &Personality,
        psych: &PsychologicalProfile,
        emotions: &EmotionalState,
    ) -> Self {
        let cap = if self.extreme_event {
            MAX_EXTREME_RELATIONSHIP_DELTA
        } else {
            MAX_NORMAL_RELATIONSHIP_DELTA
        };

        // Trustful & empathetic people gain trust/gratitude faster; suspicious/wounded people lose trust faster
        let pos_trust_scale = 0.65 + personality.trustfulness * 0.55 + personality.empathy * 0.20;
        let neg_trust_scale =
            0.70 + (1.0 - personality.trustfulness) * 0.45 + psych.criticism_sensitivity * 0.35;
        let warm_scale = 0.70 + personality.kindness * 0.35 + personality.sociability * 0.25;
        let resentment_scale = 0.65
            + (1.0 - personality.patience) * 0.40
            + psych.criticism_sensitivity * 0.40
            + emotions.stress * 0.20;
        let fear_scale = 0.60 + (1.0 - personality.bravery) * 0.65 + emotions.anxiety * 0.30;
        let hostility_scale = 0.65 + personality.aggression * 0.55 + emotions.anger * 0.30;
        let respect_scale = 0.75 + personality.responsibility * 0.35 + personality.honesty * 0.20;

        let scale_signed = |v: f32, pos_s: f32, neg_s: f32| -> f32 {
            let scaled = if v >= 0.0 { v * pos_s } else { v * neg_s };
            scaled.clamp(-cap, cap)
        };

        Self {
            trust: scale_signed(self.trust, pos_trust_scale, neg_trust_scale),
            friendship: scale_signed(self.friendship, warm_scale, resentment_scale),
            affection: scale_signed(self.affection, warm_scale, resentment_scale),
            respect: scale_signed(self.respect, respect_scale, neg_trust_scale),
            attraction: scale_signed(self.attraction, warm_scale, 1.0),
            fear: scale_signed(self.fear, fear_scale, 0.85),
            dislike: scale_signed(self.dislike, resentment_scale, warm_scale),
            resentment: scale_signed(self.resentment, resentment_scale, warm_scale),
            rivalry: scale_signed(self.rivalry, 0.70 + personality.ambition * 0.50, warm_scale),
            loyalty: scale_signed(
                self.loyalty,
                0.70 + personality.honesty * 0.35 + personality.responsibility * 0.25,
                neg_trust_scale,
            ),
            gratitude: scale_signed(
                self.gratitude,
                0.70 + personality.empathy * 0.40 + personality.kindness * 0.30,
                1.0,
            ),
            jealousy: scale_signed(
                self.jealousy,
                0.60 + personality.ambition * 0.45 + (1.0 - psych.self_esteem) * 0.40,
                0.85,
            ),
            hostility: scale_signed(self.hostility, hostility_scale, warm_scale),
            familiarity: self.familiarity.min(12),
            extreme_event: self.extreme_event,
        }
    }
}

/// Directed social relationship from one NPC to another (Stage 2.0 + Stage 2.2 14-dimensional model).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Relationship {
    pub target_npc_id: Uuid,
    pub target_name: String,
    /// -100..=100 (overall warmth/hostility summary for Stage 2.0 compatibility)
    pub affinity: i16,
    /// -100..=100 (distrust to deep trust — core Stage 2.2 Trust dimension)
    pub trust: i16,
    /// 0..=100 (how well they know each other — core Stage 2.2 Familiarity dimension)
    pub familiarity: u8,
    pub kind: RelationshipKind,
    pub last_interaction_time: Option<String>,

    // --- Stage 2.2 Deep Relationship Dimensions (defaultable for Stage 2.0/2.1 saves) ---
    #[serde(default)]
    pub metrics: RelationshipMetrics,
    #[serde(default)]
    pub interaction_count: u32,
    #[serde(default)]
    pub history: Vec<RelationshipHistoryEntry>,
}

impl Relationship {
    /// Ensures Stage 2.2 metrics are initialized even when loaded from a Stage 2.0/2.1 record.
    pub fn ensure_metrics_initialized(&mut self) {
        if self.metrics.is_all_zero()
            && (self.affinity != 0 || self.trust != 0 || self.familiarity > 0)
        {
            self.metrics = RelationshipMetrics::from_legacy(
                self.affinity,
                self.trust,
                self.familiarity,
                self.kind,
            );
        }
        self.metrics.clamp_all();
    }

    /// Recomputes backward-compatible `affinity` summary from the 14 distinct dimensions.
    pub fn recompute_summary_affinity(&mut self) {
        let pos = self.metrics.friendship * 0.35
            + self.metrics.affection * 0.25
            + self.metrics.respect * 0.15
            + self.metrics.loyalty * 0.10
            + self.metrics.gratitude * 0.15;
        let neg = self.metrics.dislike * 0.35
            + self.metrics.resentment * 0.25
            + self.metrics.hostility * 0.25
            + self.metrics.rivalry * 0.10
            + self.metrics.fear * 0.05;
        self.affinity = (pos - neg).round().clamp(-100.0, 100.0) as i16;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipBook {
    #[serde(default)]
    pub entries: Vec<Relationship>,
}

impl RelationshipBook {
    pub fn get(&self, target_id: Uuid) -> Option<&Relationship> {
        self.entries.iter().find(|r| r.target_npc_id == target_id)
    }

    pub fn get_mut(&mut self, target_id: Uuid) -> Option<&mut Relationship> {
        self.entries
            .iter_mut()
            .find(|r| r.target_npc_id == target_id)
    }

    /// Stage 2.0 backward-compatible entry point; updates both legacy fields and Stage 2.2 metrics.
    pub fn record_interaction(
        &mut self,
        target_id: Uuid,
        target_name: impl Into<String>,
        delta_affinity: i16,
        delta_trust: i16,
        world_time: impl Into<String>,
    ) -> Option<RelationshipKind> {
        let d_aff = delta_affinity as f32;
        let delta = RelationshipDelta {
            trust: delta_trust as f32,
            friendship: if d_aff > 0.0 {
                d_aff * 0.8
            } else {
                d_aff * 0.5
            },
            affection: if d_aff > 0.0 {
                d_aff * 0.7
            } else {
                d_aff * 0.4
            },
            respect: if delta_trust > 0 {
                (delta_trust as f32) * 0.5
            } else {
                (delta_trust as f32) * 0.4
            },
            dislike: if d_aff < 0.0 {
                -d_aff * 0.8
            } else {
                -d_aff * 0.3
            },
            resentment: if d_aff < 0.0 {
                -d_aff * 0.6
            } else {
                -d_aff * 0.2
            },
            hostility: if d_aff < -5.0 { -d_aff * 0.5 } else { 0.0 },
            familiarity: 8,
            ..Default::default()
        };
        let now_str = world_time.into();
        let summary = if delta_affinity >= 0 {
            "Тёплое взаимодействие".to_string()
        } else {
            "Напряжённое столкновение".to_string()
        };
        let prev_aff = self.get(target_id).map(|r| r.affinity).unwrap_or(0);
        let res = self.apply_deep_interaction(target_id, target_name, &delta, now_str, summary);
        if let Some(rel) = self
            .entries
            .iter_mut()
            .find(|r| r.target_npc_id == target_id)
        {
            rel.affinity = (prev_aff + delta_affinity).clamp(-100, 100);
        }
        res
    }

    /// Stage 2.2 deep directed relationship update applying bounded deltas across all 14 dimensions.
    /// Returns `Some(new_kind)` if the relationship category changed.
    pub fn apply_deep_interaction(
        &mut self,
        target_id: Uuid,
        target_name: impl Into<String>,
        delta: &RelationshipDelta,
        world_time: impl Into<String>,
        history_summary: impl Into<String>,
    ) -> Option<RelationshipKind> {
        let now_str = world_time.into();
        let target_name_str = target_name.into();
        let hist_summary = history_summary.into();

        if let Some(rel) = self
            .entries
            .iter_mut()
            .find(|r| r.target_npc_id == target_id)
        {
            rel.ensure_metrics_initialized();
            let prev_kind = rel.kind;
            rel.trust = ((rel.trust as f32) + delta.trust)
                .round()
                .clamp(-100.0, 100.0) as i16;
            rel.familiarity = rel.familiarity.saturating_add(delta.familiarity).min(100);
            rel.metrics.friendship += delta.friendship;
            rel.metrics.affection += delta.affection;
            rel.metrics.respect += delta.respect;
            rel.metrics.attraction += delta.attraction;
            rel.metrics.fear += delta.fear;
            rel.metrics.dislike += delta.dislike;
            rel.metrics.resentment += delta.resentment;
            rel.metrics.rivalry += delta.rivalry;
            rel.metrics.loyalty += delta.loyalty;
            rel.metrics.gratitude += delta.gratitude;
            rel.metrics.jealousy += delta.jealousy;
            rel.metrics.hostility += delta.hostility;
            rel.metrics.clamp_all();
            rel.recompute_summary_affinity();
            rel.interaction_count = rel.interaction_count.saturating_add(1);
            rel.last_interaction_time = Some(now_str.clone());

            if !hist_summary.is_empty() {
                rel.history.push(RelationshipHistoryEntry {
                    world_time: now_str,
                    summary: hist_summary,
                    trust_delta: delta.trust,
                    friendship_delta: delta.friendship,
                });
                if rel.history.len() > RELATIONSHIP_HISTORY_CAPACITY {
                    rel.history.remove(0);
                }
            }

            rel.kind = classify_kind_deep(rel);
            if rel.kind != prev_kind {
                return Some(rel.kind);
            }
            return None;
        }

        let mut metrics = RelationshipMetrics {
            friendship: delta.friendship.max(0.0),
            affection: delta.affection.max(0.0),
            respect: (35.0 + delta.respect).clamp(0.0, 100.0),
            attraction: delta.attraction.max(0.0),
            fear: delta.fear.max(0.0),
            dislike: delta.dislike.max(0.0),
            resentment: delta.resentment.max(0.0),
            rivalry: delta.rivalry.max(0.0),
            loyalty: delta.loyalty.max(0.0),
            gratitude: delta.gratitude.max(0.0),
            jealousy: delta.jealousy.max(0.0),
            hostility: delta.hostility.max(0.0),
        };
        metrics.clamp_all();

        let mut rel = Relationship {
            target_npc_id: target_id,
            target_name: target_name_str,
            affinity: 0,
            trust: delta.trust.round().clamp(-100.0, 100.0) as i16,
            familiarity: delta.familiarity.clamp(10, 100),
            kind: RelationshipKind::Stranger,
            last_interaction_time: Some(now_str.clone()),
            metrics,
            interaction_count: 1,
            history: if hist_summary.is_empty() {
                Vec::new()
            } else {
                vec![RelationshipHistoryEntry {
                    world_time: now_str,
                    summary: hist_summary,
                    trust_delta: delta.trust,
                    friendship_delta: delta.friendship,
                }]
            },
        };
        rel.recompute_summary_affinity();
        rel.kind = classify_kind_deep(&rel);
        let new_kind = rel.kind;
        self.entries.push(rel);
        Some(new_kind)
    }
}

fn classify_kind_deep(rel: &Relationship) -> RelationshipKind {
    if rel.kind == RelationshipKind::Family {
        return RelationshipKind::Family;
    }
    if rel.metrics.hostility >= 35.0 || rel.metrics.rivalry >= 40.0 || rel.affinity <= -30 {
        RelationshipKind::Rival
    } else if (rel.metrics.friendship >= 40.0 || rel.affinity >= 35)
        && rel.trust >= 15
        && rel.familiarity >= 28
    {
        RelationshipKind::Friend
    } else if rel.familiarity >= 10 {
        if rel.kind == RelationshipKind::Colleague || rel.kind == RelationshipKind::Neighbor {
            rel.kind
        } else {
            RelationshipKind::Acquaintance
        }
    } else {
        RelationshipKind::Stranger
    }
}
