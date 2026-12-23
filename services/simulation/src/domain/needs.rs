use serde::{Deserialize, Serialize};

use crate::domain::npc::NpcActivity;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NeedKind {
    Hunger,
    Thirst,
    Sleep,
    Rest,
    Safety,
    Social,
    Belonging,
}

/// Seven dynamic physiological & social needs (0.0 = critical, 100.0 = fully satisfied).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcNeeds {
    /// Голод (100 = сыт, 0 = сильный голод)
    pub hunger: f32,
    /// Жажда (100 = нет жажды, 0 = сильная жажда)
    pub thirst: f32,
    /// Сон (100 = бодр, 0 = крайняя сонливость)
    pub sleep: f32,
    /// Отдых (100 = полон сил, 0 = истощён)
    pub rest: f32,
    /// Безопасность (100 = спокойно, 0 = тревога/угроза)
    pub safety: f32,
    /// Общение (100 = наобщался, 0 = одиночество)
    pub social: f32,
    /// Социальная принадлежность (100 = часть общины, 0 = отчуждение)
    pub belonging: f32,
}

impl Default for NpcNeeds {
    fn default() -> Self {
        Self {
            hunger: 82.0,
            thirst: 84.0,
            sleep: 88.0,
            rest: 85.0,
            safety: 90.0,
            social: 74.0,
            belonging: 78.0,
        }
    }
}

fn sanitize_need(val: f32) -> f32 {
    if val.is_finite() {
        val.clamp(0.0, 100.0)
    } else {
        50.0
    }
}

impl NpcNeeds {
    /// Clamps every need to [0.0, 100.0] and replaces any NaN/Infinity with a safe finite value.
    pub fn clamp_all(&mut self) {
        self.hunger = sanitize_need(self.hunger);
        self.thirst = sanitize_need(self.thirst);
        self.sleep = sanitize_need(self.sleep);
        self.rest = sanitize_need(self.rest);
        self.safety = sanitize_need(self.safety);
        self.social = sanitize_need(self.social);
        self.belonging = sanitize_need(self.belonging);
    }

    /// Advances all 7 needs based on elapsed in-game minutes and current NPC activity.
    pub fn update_for_elapsed(
        &mut self,
        game_minutes: f32,
        activity: NpcActivity,
        is_night: bool,
        at_home: bool,
    ) {
        self.clamp_all();
        if !game_minutes.is_finite() || game_minutes <= 0.0 {
            return;
        }
        let hours = game_minutes / 60.0;

        // Baseline physiological decay per in-game hour
        let hunger_decay = match activity {
            NpcActivity::Working => 6.8,
            NpcActivity::Walking => 5.6,
            NpcActivity::Sleeping | NpcActivity::Resting => 2.4,
            _ => 4.2,
        };
        let thirst_decay = match activity {
            NpcActivity::Working => 8.2,
            NpcActivity::Walking => 6.8,
            NpcActivity::Sleeping | NpcActivity::Resting => 2.8,
            _ => 5.0,
        };
        let sleep_decay = match activity {
            NpcActivity::Sleeping => -14.5, // restores sleep rapidly
            NpcActivity::Resting => -5.0,
            NpcActivity::Working => 5.4,
            _ => {
                if is_night {
                    6.8
                } else {
                    4.1
                }
            }
        };
        let rest_decay = match activity {
            NpcActivity::Sleeping => -16.0,
            NpcActivity::Resting => -14.0,
            NpcActivity::Eating => -6.5,
            NpcActivity::Working => 7.2,
            NpcActivity::Walking => 4.6,
            _ => 1.8,
        };
        let social_decay = match activity {
            NpcActivity::Socializing => -24.0, // talking restores social need
            NpcActivity::Sleeping => 0.8,
            _ => 3.6,
        };
        let belonging_decay = match activity {
            NpcActivity::Socializing => -10.5,
            NpcActivity::Working => -2.2, // contributing to Shiganshina strengthens belonging
            _ => 1.6,
        };

        self.hunger -= hunger_decay * hours;
        self.thirst -= thirst_decay * hours;
        self.sleep -= sleep_decay * hours;
        self.rest -= rest_decay * hours;
        self.social -= social_decay * hours;
        self.belonging -= belonging_decay * hours;

        // Eating restores hunger and thirst strongly
        if activity == NpcActivity::Eating {
            self.hunger += 46.0 * hours;
            self.thirst += 54.0 * hours;
        }

        // Safety recovers gradually at home or during calm daytime
        if at_home || activity == NpcActivity::Sleeping {
            self.safety += 12.0 * hours;
        } else if !is_night {
            self.safety += 3.5 * hours;
        } else {
            self.safety -= 1.8 * hours;
        }

        self.clamp_all();
    }

    /// Returns urgency in 0.0..=1.0 (higher = more urgent).
    pub fn urgency(&self, kind: NeedKind) -> f32 {
        let val = sanitize_need(match kind {
            NeedKind::Hunger => self.hunger,
            NeedKind::Thirst => self.thirst,
            NeedKind::Sleep => self.sleep,
            NeedKind::Rest => self.rest,
            NeedKind::Safety => self.safety,
            NeedKind::Social => self.social,
            NeedKind::Belonging => self.belonging,
        });
        ((100.0 - val) / 100.0).clamp(0.0, 1.0)
    }

    /// Returns the most urgent need along with its urgency score.
    pub fn most_urgent(&self) -> (NeedKind, f32) {
        let candidates = [
            (NeedKind::Safety, self.urgency(NeedKind::Safety) * 1.25),
            (NeedKind::Thirst, self.urgency(NeedKind::Thirst) * 1.12),
            (NeedKind::Hunger, self.urgency(NeedKind::Hunger) * 1.08),
            (NeedKind::Sleep, self.urgency(NeedKind::Sleep) * 1.05),
            (NeedKind::Rest, self.urgency(NeedKind::Rest) * 0.95),
            (NeedKind::Social, self.urgency(NeedKind::Social) * 0.85),
            (
                NeedKind::Belonging,
                self.urgency(NeedKind::Belonging) * 0.78,
            ),
        ];
        candidates
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or((NeedKind::Rest, 0.0))
    }

    /// Overall wellbeing mood index in -1.0..=1.0 derived from current needs.
    pub fn mood_index(&self) -> f32 {
        let avg = (sanitize_need(self.hunger) * 0.18
            + sanitize_need(self.thirst) * 0.16
            + sanitize_need(self.sleep) * 0.16
            + sanitize_need(self.rest) * 0.14
            + sanitize_need(self.safety) * 0.16
            + sanitize_need(self.social) * 0.10
            + sanitize_need(self.belonging) * 0.10)
            / 100.0;
        let mood = avg * 2.0 - 1.0;
        if mood.is_finite() {
            mood.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}
