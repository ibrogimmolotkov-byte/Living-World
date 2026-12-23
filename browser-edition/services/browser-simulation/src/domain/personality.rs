use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub const PERSONALITY_HISTORY_CAPACITY: usize = 64;
/// Maximum single-event permanent trait delta — prevents sudden unrealistic character flips.
pub const MAX_GRADUAL_TRAIT_DELTA: f32 = 0.025;

fn default_mid() -> f32 {
    0.5
}
fn default_shyness() -> f32 {
    0.35
}
fn default_honesty() -> f32 {
    0.65
}
fn default_patience() -> f32 {
    0.55
}
fn default_ambition() -> f32 {
    0.45
}
fn default_empathy() -> f32 {
    0.60
}

/// Multi-layer Stage 2.1 Stable Personality Traits (all normalized in 0.0..=1.0).
/// Preserves all 8 Stage 2.0 fields and adds the 5 Stage 2.1 traits with serde defaults
/// so legacy Stage 1 and Stage 2.0 JSON saves deserialize cleanly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Personality {
    /// Общительность
    #[serde(default = "default_mid")]
    pub sociability: f32,
    /// Смелость
    #[serde(default = "default_mid")]
    pub bravery: f32,
    /// Доброта
    #[serde(default = "default_mid")]
    pub kindness: f32,
    /// Агрессивность
    #[serde(default)]
    pub aggression: f32,
    /// Ответственность
    #[serde(default = "default_mid")]
    pub responsibility: f32,
    /// Любознательность
    #[serde(default = "default_mid")]
    pub curiosity: f32,
    /// Доверчивость
    #[serde(default = "default_mid")]
    pub trustfulness: f32,
    /// Трудолюбие (Stage 2.0 compatibility)
    #[serde(default = "default_mid")]
    pub diligence: f32,

    // --- Stage 2.1 Stable Traits ---
    /// Застенчивость
    #[serde(default = "default_shyness")]
    pub shyness: f32,
    /// Честность
    #[serde(default = "default_honesty")]
    pub honesty: f32,
    /// Терпение
    #[serde(default = "default_patience")]
    pub patience: f32,
    /// Амбициозность
    #[serde(default = "default_ambition")]
    pub ambition: f32,
    /// Эмпатия
    #[serde(default = "default_empathy")]
    pub empathy: f32,
}

impl Default for Personality {
    fn default() -> Self {
        Self {
            sociability: 0.5,
            bravery: 0.5,
            kindness: 0.6,
            aggression: 0.2,
            responsibility: 0.6,
            curiosity: 0.5,
            trustfulness: 0.5,
            diligence: 0.6,
            shyness: 0.35,
            honesty: 0.65,
            patience: 0.55,
            ambition: 0.45,
            empathy: 0.60,
        }
    }
}

impl Personality {
    /// Stage 2.0 compatible constructor; derives sensible defaults for the 5 Stage 2.1 traits.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sociability: f32,
        bravery: f32,
        kindness: f32,
        aggression: f32,
        responsibility: f32,
        curiosity: f32,
        trustfulness: f32,
        diligence: f32,
    ) -> Self {
        let soc = sociability.clamp(0.0, 1.0);
        let brv = bravery.clamp(0.0, 1.0);
        let knd = kindness.clamp(0.0, 1.0);
        let agg = aggression.clamp(0.0, 1.0);
        let rsp = responsibility.clamp(0.0, 1.0);
        let cur = curiosity.clamp(0.0, 1.0);
        let trs = trustfulness.clamp(0.0, 1.0);
        let dil = diligence.clamp(0.0, 1.0);

        Self {
            sociability: soc,
            bravery: brv,
            kindness: knd,
            aggression: agg,
            responsibility: rsp,
            curiosity: cur,
            trustfulness: trs,
            diligence: dil,
            shyness: (1.0 - soc * 0.75 - brv * 0.25).clamp(0.05, 0.95),
            honesty: (rsp * 0.55 + knd * 0.45).clamp(0.10, 0.98),
            patience: ((1.0 - agg) * 0.60 + rsp * 0.40).clamp(0.10, 0.98),
            ambition: (dil * 0.55 + cur * 0.30 + brv * 0.15).clamp(0.10, 0.98),
            empathy: (knd * 0.65 + trs * 0.20 + (1.0 - agg) * 0.15).clamp(0.10, 0.98),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_deep(
        sociability: f32,
        bravery: f32,
        kindness: f32,
        aggression: f32,
        responsibility: f32,
        curiosity: f32,
        trustfulness: f32,
        diligence: f32,
        shyness: f32,
        honesty: f32,
        patience: f32,
        ambition: f32,
        empathy: f32,
    ) -> Self {
        Self {
            sociability: sociability.clamp(0.0, 1.0),
            bravery: bravery.clamp(0.0, 1.0),
            kindness: kindness.clamp(0.0, 1.0),
            aggression: aggression.clamp(0.0, 1.0),
            responsibility: responsibility.clamp(0.0, 1.0),
            curiosity: curiosity.clamp(0.0, 1.0),
            trustfulness: trustfulness.clamp(0.0, 1.0),
            diligence: diligence.clamp(0.0, 1.0),
            shyness: shyness.clamp(0.0, 1.0),
            honesty: honesty.clamp(0.0, 1.0),
            patience: patience.clamp(0.0, 1.0),
            ambition: ambition.clamp(0.0, 1.0),
            empathy: empathy.clamp(0.0, 1.0),
        }
    }

    /// How strongly this NPC prioritizes work duties & career advancement.
    pub fn work_bias(&self) -> f32 {
        (self.diligence * 0.45 + self.responsibility * 0.30 + self.ambition * 0.25).clamp(0.0, 1.0)
    }

    /// How strongly this NPC seeks conversations and community gatherings.
    pub fn social_bias(&self) -> f32 {
        (self.sociability * 0.50
            + self.kindness * 0.15
            + self.trustfulness * 0.15
            + self.empathy * 0.10
            + (1.0 - self.shyness) * 0.10)
            .clamp(0.0, 1.0)
    }

    /// Tendency to investigate unusual events or stroll around the district.
    pub fn explore_bias(&self) -> f32 {
        (self.curiosity * 0.60 + self.bravery * 0.30 + self.ambition * 0.10).clamp(0.0, 1.0)
    }

    /// Tendency to retreat to safety when security drops or an alarm sounds.
    pub fn caution_bias(&self) -> f32 {
        ((1.0 - self.bravery) * 0.60 + (1.0 - self.trustfulness) * 0.25 + self.shyness * 0.15)
            .clamp(0.0, 1.0)
    }

    /// Probability weight that a tense encounter escalates into a conflict instead of friendly help.
    pub fn conflict_tendency(&self) -> f32 {
        (self.aggression * 0.55 + (1.0 - self.kindness) * 0.25 + (1.0 - self.patience) * 0.20)
            .clamp(0.0, 1.0)
    }

    /// Willingness to voluntarily help others even under risk.
    pub fn altruism_bias(&self) -> f32 {
        (self.empathy * 0.45 + self.kindness * 0.35 + self.bravery * 0.20).clamp(0.0, 1.0)
    }

    /// Applies a strictly bounded gradual shift to a named stable trait and returns
    /// a `PersonalityChangeRecord` if the trait actually changed.
    pub fn apply_gradual_trait_shift(
        &mut self,
        trait_name: &str,
        raw_delta: f32,
        world_time: &str,
        reason: impl Into<String>,
    ) -> Option<PersonalityChangeRecord> {
        if !raw_delta.is_finite() || raw_delta.abs() < 0.001 {
            return None;
        }
        let delta = raw_delta.clamp(-MAX_GRADUAL_TRAIT_DELTA, MAX_GRADUAL_TRAIT_DELTA);
        let slot = match trait_name {
            "sociability" => &mut self.sociability,
            "bravery" => &mut self.bravery,
            "kindness" => &mut self.kindness,
            "aggression" => &mut self.aggression,
            "responsibility" => &mut self.responsibility,
            "curiosity" => &mut self.curiosity,
            "trustfulness" => &mut self.trustfulness,
            "diligence" => &mut self.diligence,
            "shyness" => &mut self.shyness,
            "honesty" => &mut self.honesty,
            "patience" => &mut self.patience,
            "ambition" => &mut self.ambition,
            "empathy" => &mut self.empathy,
            _ => return None,
        };
        let old_value = *slot;
        let new_value = (old_value + delta).clamp(0.05, 0.98);
        let actual_delta = new_value - old_value;
        if actual_delta.abs() < 0.0005 {
            return None;
        }
        *slot = new_value;
        Some(PersonalityChangeRecord {
            id: Uuid::new_v4(),
            world_time: world_time.to_string(),
            trait_name: trait_name.to_string(),
            old_value,
            new_value,
            delta: actual_delta,
            reason: reason.into(),
            persisted: false,
        })
    }
}

/// Deep psychological profile layer (all normalized in 0.0..=1.0).
/// Mediates how events affect emotions and how traits translate into risk/social choices.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PsychologicalProfile {
    /// Самооценка
    #[serde(default = "default_mid")]
    pub self_esteem: f32,
    /// Уверенность
    #[serde(default = "default_mid")]
    pub confidence: f32,
    /// Эмоциональная устойчивость
    #[serde(default = "default_mid")]
    pub emotional_stability: f32,
    /// Склонность к риску
    #[serde(default = "default_mid")]
    pub risk_tolerance: f32,
    /// Потребность в признании
    #[serde(default = "default_mid")]
    pub need_for_recognition: f32,
    /// Потребность в принадлежности
    #[serde(default = "default_mid")]
    pub need_for_belonging: f32,
    /// Независимость
    #[serde(default = "default_mid")]
    pub independence: f32,
    /// Чувствительность к критике
    #[serde(default = "default_mid")]
    pub criticism_sensitivity: f32,
}

impl Default for PsychologicalProfile {
    fn default() -> Self {
        Self {
            self_esteem: 0.55,
            confidence: 0.55,
            emotional_stability: 0.60,
            risk_tolerance: 0.45,
            need_for_recognition: 0.45,
            need_for_belonging: 0.60,
            independence: 0.50,
            criticism_sensitivity: 0.45,
        }
    }
}

impl PsychologicalProfile {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        self_esteem: f32,
        confidence: f32,
        emotional_stability: f32,
        risk_tolerance: f32,
        need_for_recognition: f32,
        need_for_belonging: f32,
        independence: f32,
        criticism_sensitivity: f32,
    ) -> Self {
        Self {
            self_esteem: self_esteem.clamp(0.0, 1.0),
            confidence: confidence.clamp(0.0, 1.0),
            emotional_stability: emotional_stability.clamp(0.0, 1.0),
            risk_tolerance: risk_tolerance.clamp(0.0, 1.0),
            need_for_recognition: need_for_recognition.clamp(0.0, 1.0),
            need_for_belonging: need_for_belonging.clamp(0.0, 1.0),
            independence: independence.clamp(0.0, 1.0),
            criticism_sensitivity: criticism_sensitivity.clamp(0.0, 1.0),
        }
    }

    pub fn derived_from_personality(p: &Personality) -> Self {
        Self::new(
            0.35 + p.confidence_proxy() * 0.55,
            p.confidence_proxy(),
            0.40 + p.patience * 0.35 + (1.0 - p.aggression) * 0.25,
            p.bravery * 0.60 + p.curiosity * 0.25 + (1.0 - p.shyness) * 0.15,
            p.ambition * 0.60 + p.sociability * 0.25 + (1.0 - p.shyness) * 0.15,
            p.sociability * 0.50 + p.empathy * 0.30 + p.trustfulness * 0.20,
            0.30 + p.bravery * 0.30 + (1.0 - p.trustfulness) * 0.20 + p.responsibility * 0.20,
            0.20 + p.shyness * 0.45 + (1.0 - p.bravery) * 0.20 + p.ambition * 0.15,
        )
    }
}

impl Personality {
    fn confidence_proxy(&self) -> f32 {
        (self.bravery * 0.45 + (1.0 - self.shyness) * 0.35 + self.responsibility * 0.20)
            .clamp(0.10, 0.95)
    }
}

/// Temporary emotional state layer (each emotion normalized in 0.0..=1.0).
/// Distinct from stable personality: reacts rapidly to events and naturally decays toward
/// emotional baseline over game time at a rate governed by `emotional_stability`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EmotionalState {
    /// Радость
    #[serde(default)]
    pub joy: f32,
    /// Грусть
    #[serde(default)]
    pub sadness: f32,
    /// Страх
    #[serde(default)]
    pub fear: f32,
    /// Гнев
    #[serde(default)]
    pub anger: f32,
    /// Тревога
    #[serde(default)]
    pub anxiety: f32,
    /// Стресс
    #[serde(default)]
    pub stress: f32,
    /// Одиночество
    #[serde(default)]
    pub loneliness: f32,
    /// Удовлетворённость
    #[serde(default = "default_mid")]
    pub contentment: f32,
}

impl Default for EmotionalState {
    fn default() -> Self {
        Self {
            joy: 0.35,
            sadness: 0.08,
            fear: 0.06,
            anger: 0.05,
            anxiety: 0.12,
            stress: 0.12,
            loneliness: 0.14,
            contentment: 0.55,
        }
    }
}

impl EmotionalState {
    pub fn clamp_all(&mut self) {
        let fix = |v: &mut f32| {
            *v = if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            };
        };
        fix(&mut self.joy);
        fix(&mut self.sadness);
        fix(&mut self.fear);
        fix(&mut self.anger);
        fix(&mut self.anxiety);
        fix(&mut self.stress);
        fix(&mut self.loneliness);
        fix(&mut self.contentment);
    }

    /// Decays acute temporary emotions back toward calm baseline over elapsed game minutes.
    /// Higher `emotional_stability` recovers faster from negative spikes.
    pub fn decay_toward_baseline(&mut self, game_minutes: f32, emotional_stability: f32) {
        if !game_minutes.is_finite() || game_minutes <= 0.0 {
            return;
        }
        let stab = emotional_stability.clamp(0.1, 1.0);
        let rate = (game_minutes / 180.0) * (0.55 + stab * 0.75);
        let alpha = rate.clamp(0.0, 0.35);

        let approach = |cur: &mut f32, target: f32, a: f32| {
            *cur += (target - *cur) * a;
        };
        approach(&mut self.joy, 0.32, alpha * 0.7);
        approach(&mut self.sadness, 0.06, alpha);
        approach(&mut self.fear, 0.05, alpha * 1.15);
        approach(&mut self.anger, 0.04, alpha * 1.25);
        approach(&mut self.anxiety, 0.10, alpha);
        approach(&mut self.stress, 0.10, alpha * 0.9);
        approach(&mut self.loneliness, 0.12, alpha * 0.6);
        approach(&mut self.contentment, 0.52, alpha * 0.65);
        self.clamp_all();
    }

    /// Applies an emotional impulse scaled by sensitivity / stability.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_impulse(
        &mut self,
        d_joy: f32,
        d_sadness: f32,
        d_fear: f32,
        d_anger: f32,
        d_anxiety: f32,
        d_stress: f32,
        d_loneliness: f32,
        d_contentment: f32,
        emotional_stability: f32,
    ) {
        let neg_scale = 1.25 - emotional_stability.clamp(0.0, 1.0) * 0.55;
        self.joy += d_joy;
        self.contentment += d_contentment;
        self.sadness += if d_sadness > 0.0 {
            d_sadness * neg_scale
        } else {
            d_sadness
        };
        self.fear += if d_fear > 0.0 {
            d_fear * neg_scale
        } else {
            d_fear
        };
        self.anger += if d_anger > 0.0 {
            d_anger * neg_scale
        } else {
            d_anger
        };
        self.anxiety += if d_anxiety > 0.0 {
            d_anxiety * neg_scale
        } else {
            d_anxiety
        };
        self.stress += if d_stress > 0.0 {
            d_stress * neg_scale
        } else {
            d_stress
        };
        self.loneliness += d_loneliness;
        self.clamp_all();
    }

    /// Net emotional valence in [-1.0, 1.0].
    pub fn net_valence(&self) -> f32 {
        let pos = self.joy * 0.55 + self.contentment * 0.45;
        let neg = self.sadness * 0.20
            + self.fear * 0.22
            + self.anger * 0.18
            + self.anxiety * 0.15
            + self.stress * 0.15
            + self.loneliness * 0.10;
        (pos - neg).clamp(-1.0, 1.0)
    }
}

/// Audit log record of a gradual, experience-driven change to a stable personality trait.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonalityChangeRecord {
    pub id: Uuid,
    pub world_time: String,
    pub trait_name: String,
    pub old_value: f32,
    pub new_value: f32,
    pub delta: f32,
    pub reason: String,
    #[serde(default)]
    pub persisted: bool,
}

/// Tracks accumulated life experience pressure so permanent traits only shift after
/// sustained or deeply significant experiences — never from a single trivial event.
#[derive(Debug, Clone, Default)]
pub struct DevelopmentAccumulator {
    pub positive_social_pressure: f32,
    pub conflict_pressure: f32,
    pub danger_courage_pressure: f32,
    pub danger_fear_pressure: f32,
    pub work_mastery_pressure: f32,
}

pub fn mark_personality_history_persisted(
    history: &mut [PersonalityChangeRecord],
    committed_ids: &[Uuid],
) {
    if committed_ids.is_empty() {
        return;
    }
    let id_set: HashSet<Uuid> = committed_ids.iter().copied().collect();
    for rec in history {
        if id_set.contains(&rec.id) {
            rec.persisted = true;
        }
    }
}
