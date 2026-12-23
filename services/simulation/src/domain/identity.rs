use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub const AUTOBIOGRAPHY_CAPACITY: usize = 64;

/// Socio-economic standing within Shiganshina District.
/// Participates directly in Utility AI weighting (work vigilance, ambition, social expectations).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SocialStanding {
    Destitute,
    #[default]
    WorkingClass,
    Artisan,
    Merchant,
    Garrison,
    Notable,
}

/// Family upbringing background that shapes lifelong behavioral tendencies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum FamilyBackground {
    Poor,
    #[default]
    Modest,
    ArtisanGuild,
    Prosperous,
    Military,
}

/// Rich, behavior-driving identity profile for an autonomous NPC.
/// Biography is NOT decorative text — its structured fields compute concrete behavioral
/// biases consumed by the Utility AI decision engine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcIdentity {
    #[serde(default)]
    pub birth_date: String,
    #[serde(default)]
    pub birthplace: String,
    #[serde(default)]
    pub family_background: FamilyBackground,
    #[serde(default)]
    pub family_origin_summary: String,
    #[serde(default)]
    pub childhood_memories: Vec<String>,
    #[serde(default)]
    pub education: String,
    #[serde(default)]
    pub life_experience: String,
    #[serde(default)]
    pub social_standing: SocialStanding,
    #[serde(default)]
    pub habits: Vec<String>,
    #[serde(default)]
    pub preferences: Vec<String>,
    #[serde(default)]
    pub beliefs: Vec<String>,
    #[serde(default)]
    pub personal_goals: Vec<String>,
    #[serde(default)]
    pub life_ambitions: Vec<String>,
}

impl Default for NpcIdentity {
    fn default() -> Self {
        Self {
            birth_date: "0816-05-12".to_string(),
            birthplace: "Сигансина".to_string(),
            family_background: FamilyBackground::Modest,
            family_origin_summary: "Скромная семья ремесленников из района Сигансина.".to_string(),
            childhood_memories: Vec::new(),
            education: "Приходская школа Сигансины".to_string(),
            life_experience: "Повседневная жизнь и труд у подножия Стены Мария.".to_string(),
            social_standing: SocialStanding::WorkingClass,
            habits: Vec::new(),
            preferences: Vec::new(),
            beliefs: Vec::new(),
            personal_goals: Vec::new(),
            life_ambitions: Vec::new(),
        }
    }
}

impl NpcIdentity {
    pub fn is_uninitialized(&self) -> bool {
        self.childhood_memories.is_empty()
            && self.habits.is_empty()
            && self.beliefs.is_empty()
            && self.personal_goals.is_empty()
    }

    /// How strongly upbringing & standing push the NPC to prioritize work and material security.
    /// Returns a bias in [-0.15, +0.35].
    pub fn economic_security_bias(&self) -> f32 {
        let bg: f32 = match self.family_background {
            FamilyBackground::Poor => 0.24,
            FamilyBackground::Modest => 0.10,
            FamilyBackground::ArtisanGuild => 0.14,
            FamilyBackground::Prosperous => -0.06,
            FamilyBackground::Military => 0.08,
        };
        let standing = match self.social_standing {
            SocialStanding::Destitute => 0.10,
            SocialStanding::WorkingClass => 0.06,
            SocialStanding::Artisan => 0.05,
            SocialStanding::Merchant => 0.04,
            SocialStanding::Garrison => 0.02,
            SocialStanding::Notable => -0.05,
        };
        (bg + standing).clamp(-0.15_f32, 0.35_f32)
    }

    /// How strongly upbringing & beliefs increase caution / safety vigilance during uncertainty.
    /// Returns a bias in [-0.20, +0.35].
    pub fn safety_vigilance_bias(&self) -> f32 {
        let bg: f32 = match self.family_background {
            FamilyBackground::Poor => 0.20,
            FamilyBackground::Modest => 0.08,
            FamilyBackground::ArtisanGuild => 0.04,
            FamilyBackground::Prosperous => 0.10,
            FamilyBackground::Military => -0.14,
        };
        let belief_bonus: f32 = if self
            .beliefs
            .iter()
            .any(|b| b.contains("осторож") || b.contains("безопас") || b.contains("стена"))
        {
            0.08
        } else if self
            .beliefs
            .iter()
            .any(|b| b.contains("долг") || b.contains("защит") || b.contains("смел"))
        {
            -0.06
        } else {
            0.0
        };
        (bg + belief_bonus).clamp(-0.20, 0.35)
    }

    /// How strongly background, standing & ambitions push career/status advancement.
    /// Returns a bias in [0.0, 0.35].
    pub fn status_ambition_bias(&self) -> f32 {
        let base: f32 = match self.social_standing {
            SocialStanding::Merchant => 0.18,
            SocialStanding::Notable => 0.16,
            SocialStanding::Garrison => 0.14,
            SocialStanding::Artisan => 0.12,
            SocialStanding::WorkingClass => 0.08,
            SocialStanding::Destitute => 0.04,
        };
        let ambition_bonus = if !self.life_ambitions.is_empty() {
            0.08
        } else {
            0.0
        };
        let bg_mod = match self.family_background {
            FamilyBackground::Prosperous => 0.08,
            FamilyBackground::ArtisanGuild => 0.05,
            _ => 0.0,
        };
        (base + ambition_bonus + bg_mod).clamp(0.0_f32, 0.35_f32)
    }

    /// How strongly habits & beliefs encourage community solidarity and helping neighbors.
    /// Returns a bias in [-0.10, 0.30].
    pub fn community_solidarity_bias(&self) -> f32 {
        let mut score: f32 = match self.family_background {
            FamilyBackground::Modest | FamilyBackground::ArtisanGuild => 0.10,
            FamilyBackground::Poor => 0.06,
            FamilyBackground::Military => 0.08,
            FamilyBackground::Prosperous => 0.02,
        };
        if self.beliefs.iter().any(|b| {
            b.contains("помог") || b.contains("сосед") || b.contains("общин") || b.contains("люд")
        }) {
            score += 0.12;
        }
        if self
            .habits
            .iter()
            .any(|h| h.contains("таверн") || h.contains("разговор") || h.contains("приветств"))
        {
            score += 0.06;
        }
        score.clamp(-0.10, 0.30)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AutobiographyCategory {
    Birth,
    Childhood,
    Education,
    Career,
    Acquaintance,
    Friendship,
    Conflict,
    Achievement,
    Loss,
    GoalChange,
    WorldEvent,
    PersonalGrowth,
}

impl AutobiographyCategory {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            AutobiographyCategory::Birth => "Birth",
            AutobiographyCategory::Childhood => "Childhood",
            AutobiographyCategory::Education => "Education",
            AutobiographyCategory::Career => "Career",
            AutobiographyCategory::Acquaintance => "Acquaintance",
            AutobiographyCategory::Friendship => "Friendship",
            AutobiographyCategory::Conflict => "Conflict",
            AutobiographyCategory::Achievement => "Achievement",
            AutobiographyCategory::Loss => "Loss",
            AutobiographyCategory::GoalChange => "GoalChange",
            AutobiographyCategory::WorldEvent => "WorldEvent",
            AutobiographyCategory::PersonalGrowth => "PersonalGrowth",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Birth" => AutobiographyCategory::Birth,
            "Childhood" => AutobiographyCategory::Childhood,
            "Education" => AutobiographyCategory::Education,
            "Career" => AutobiographyCategory::Career,
            "Acquaintance" => AutobiographyCategory::Acquaintance,
            "Friendship" => AutobiographyCategory::Friendship,
            "Conflict" => AutobiographyCategory::Conflict,
            "Achievement" => AutobiographyCategory::Achievement,
            "Loss" => AutobiographyCategory::Loss,
            "GoalChange" => AutobiographyCategory::GoalChange,
            "GoalChanged" => AutobiographyCategory::GoalChange,
            "PersonalGrowth" => AutobiographyCategory::PersonalGrowth,
            _ => AutobiographyCategory::WorldEvent,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutobiographyEntry {
    pub id: Uuid,
    pub world_time: String,
    pub category: AutobiographyCategory,
    pub title: String,
    pub description: String,
    pub related_npc_id: Option<Uuid>,
    /// 0.0..=1.0
    pub significance: f32,
    #[serde(default)]
    pub persisted: bool,
}

/// Chronological, event-driven life story of an NPC.
/// New entries are added strictly from real simulated life events (never fabricated retroactively).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcAutobiography {
    #[serde(default)]
    pub entries: Vec<AutobiographyEntry>,
}

impl NpcAutobiography {
    /// Records a life milestone if an identical (category, title, related_npc_id) milestone
    /// does not already exist, preventing duplicate autobiography clutter.
    /// Returns true if a new entry was added.
    pub fn record_milestone(
        &mut self,
        world_time: impl Into<String>,
        category: AutobiographyCategory,
        title: impl Into<String>,
        description: impl Into<String>,
        related_npc_id: Option<Uuid>,
        significance: f32,
    ) -> bool {
        let title_str = title.into();
        let dup = self.entries.iter().any(|e| {
            e.category == category && e.related_npc_id == related_npc_id && e.title == title_str
        });
        if dup {
            return false;
        }

        let sig = if significance.is_finite() {
            significance.clamp(0.0, 1.0)
        } else {
            0.5
        };

        self.entries.push(AutobiographyEntry {
            id: Uuid::new_v4(),
            world_time: world_time.into(),
            category,
            title: title_str,
            description: description.into(),
            related_npc_id,
            significance: sig,
            persisted: false,
        });

        if self.entries.len() > AUTOBIOGRAPHY_CAPACITY {
            // Keep foundational milestones (Birth, Childhood, Education, Career) and highest significance
            let evict_idx = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    e.persisted
                        && !matches!(
                            e.category,
                            AutobiographyCategory::Birth
                                | AutobiographyCategory::Childhood
                                | AutobiographyCategory::Education
                                | AutobiographyCategory::Career
                        )
                })
                .min_by(|a, b| {
                    a.1.significance
                        .partial_cmp(&b.1.significance)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i);
            if let Some(idx) = evict_idx {
                self.entries.remove(idx);
            }
        }

        true
    }

    pub fn pending(&self) -> Vec<&AutobiographyEntry> {
        self.entries.iter().filter(|e| !e.persisted).collect()
    }

    pub fn mark_persisted_ids(&mut self, committed_ids: &[Uuid]) {
        if committed_ids.is_empty() {
            return;
        }
        let id_set: HashSet<Uuid> = committed_ids.iter().copied().collect();
        for e in &mut self.entries {
            if id_set.contains(&e.id) {
                e.persisted = true;
            }
        }
    }

    pub fn mark_all_persisted(&mut self) {
        for e in &mut self.entries {
            e.persisted = true;
        }
    }
}
