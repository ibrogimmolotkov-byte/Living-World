use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::identity::NpcIdentity;
use crate::domain::needs::NpcNeeds;
use crate::domain::npc::NpcActivity;
use crate::domain::personality::{EmotionalState, Personality};
use crate::domain::player::GridCoord;
use crate::domain::relationships::{RelationshipBook, RelationshipKind};

fn finite_clamp(v: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        min
    }
}

/// Canonical Shiganshina profession categories for Stage 2.3.1 Autonomous Daily Life.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ProfessionKind {
    Baker,
    Blacksmith,
    Apothecary,
    TavernKeeper,
    Merchant,
    GarrisonGuard,
    TownClerk,
    Physician,
    Schoolteacher,
    Carpenter,
    Boatman,
    Courier,
    LanternLighter,
    #[default]
    Laborer,
}

impl ProfessionKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            ProfessionKind::Baker => "Baker",
            ProfessionKind::Blacksmith => "Blacksmith",
            ProfessionKind::Apothecary => "Apothecary",
            ProfessionKind::TavernKeeper => "TavernKeeper",
            ProfessionKind::Merchant => "Merchant",
            ProfessionKind::GarrisonGuard => "GarrisonGuard",
            ProfessionKind::TownClerk => "TownClerk",
            ProfessionKind::Physician => "Physician",
            ProfessionKind::Schoolteacher => "Schoolteacher",
            ProfessionKind::Carpenter => "Carpenter",
            ProfessionKind::Boatman => "Boatman",
            ProfessionKind::Courier => "Courier",
            ProfessionKind::LanternLighter => "LanternLighter",
            ProfessionKind::Laborer => "Laborer",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Baker" => ProfessionKind::Baker,
            "Blacksmith" => ProfessionKind::Blacksmith,
            "Apothecary" => ProfessionKind::Apothecary,
            "TavernKeeper" => ProfessionKind::TavernKeeper,
            "Merchant" => ProfessionKind::Merchant,
            "GarrisonGuard" => ProfessionKind::GarrisonGuard,
            "TownClerk" => ProfessionKind::TownClerk,
            "Physician" => ProfessionKind::Physician,
            "Schoolteacher" => ProfessionKind::Schoolteacher,
            "Carpenter" => ProfessionKind::Carpenter,
            "Boatman" => ProfessionKind::Boatman,
            "Courier" => ProfessionKind::Courier,
            "LanternLighter" => ProfessionKind::LanternLighter,
            _ => ProfessionKind::Laborer,
        }
    }

    pub fn from_role_str(role: &str) -> Self {
        let lower = role.to_ascii_lowercase();
        if lower.contains("bak") {
            ProfessionKind::Baker
        } else if lower.contains("smith") {
            ProfessionKind::Blacksmith
        } else if lower.contains("apothecary") || lower.contains("herbal") {
            ProfessionKind::Apothecary
        } else if lower.contains("tavern") || lower.contains("inn") {
            ProfessionKind::TavernKeeper
        } else if lower.contains("merchant")
            || lower.contains("vendor")
            || lower.contains("florist")
            || lower.contains("trader")
        {
            ProfessionKind::Merchant
        } else if lower.contains("guard")
            || lower.contains("quartermaster")
            || lower.contains("watch")
            || lower.contains("garrison")
        {
            ProfessionKind::GarrisonGuard
        } else if lower.contains("clerk") {
            ProfessionKind::TownClerk
        } else if lower.contains("physician") || lower.contains("doctor") {
            ProfessionKind::Physician
        } else if lower.contains("teacher") || lower.contains("scholar") {
            ProfessionKind::Schoolteacher
        } else if lower.contains("carpenter") || lower.contains("wood") {
            ProfessionKind::Carpenter
        } else if lower.contains("boat") || lower.contains("canal") {
            ProfessionKind::Boatman
        } else if lower.contains("courier") || lower.contains("messenger") {
            ProfessionKind::Courier
        } else if lower.contains("lantern") {
            ProfessionKind::LanternLighter
        } else {
            ProfessionKind::Laborer
        }
    }

    pub fn title_ru(&self) -> &'static str {
        match self {
            ProfessionKind::Baker => "Пекарь",
            ProfessionKind::Blacksmith => "Кузнец",
            ProfessionKind::Apothecary => "Аптекарь",
            ProfessionKind::TavernKeeper => "Трактирщик",
            ProfessionKind::Merchant => "Торговец",
            ProfessionKind::GarrisonGuard => "Солдат Гарнизона",
            ProfessionKind::TownClerk => "Городской писарь",
            ProfessionKind::Physician => "Врач",
            ProfessionKind::Schoolteacher => "Учитель",
            ProfessionKind::Carpenter => "Плотник",
            ProfessionKind::Boatman => "Лодочник канала",
            ProfessionKind::Courier => "Курьер",
            ProfessionKind::LanternLighter => "Фонарщик",
            ProfessionKind::Laborer => "Работник района",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ShiftCadence {
    EarlyMorning,
    #[default]
    DayShift,
    EveningShift,
    SplitShift,
}

impl ShiftCadence {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            ShiftCadence::EarlyMorning => "EarlyMorning",
            ShiftCadence::DayShift => "DayShift",
            ShiftCadence::EveningShift => "EveningShift",
            ShiftCadence::SplitShift => "SplitShift",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "EarlyMorning" => ShiftCadence::EarlyMorning,
            "EveningShift" => ShiftCadence::EveningShift,
            "SplitShift" => ShiftCadence::SplitShift,
            _ => ShiftCadence::DayShift,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkShift {
    pub start_hour: u8,
    pub end_hour: u8,
    pub break_start_hour: u8,
    pub break_duration_minutes: u16,
    pub cadence: ShiftCadence,
    pub label: String,
}

impl WorkShift {
    pub fn new(start_hour: u8, end_hour: u8) -> Self {
        let start = start_hour % 24;
        let end = end_hour % 24;
        let duration = Self::compute_duration_hours(start, end);
        let break_start = (start + (duration / 2).max(1)) % 24;
        let cadence = if start >= 15 || end <= 4 {
            ShiftCadence::EveningShift
        } else if start <= 6 {
            ShiftCadence::EarlyMorning
        } else {
            ShiftCadence::DayShift
        };
        let cadence_ru = match cadence {
            ShiftCadence::EarlyMorning => "Ранняя смена",
            ShiftCadence::DayShift => "Дневная смена",
            ShiftCadence::EveningShift => "Вечерняя смена",
            ShiftCadence::SplitShift => "Сменный график",
        };
        Self {
            start_hour: start,
            end_hour: end,
            break_start_hour: break_start,
            break_duration_minutes: 45,
            cadence,
            label: format!("{cadence_ru} ({start:02}:00–{end:02}:00)"),
        }
    }

    fn compute_duration_hours(start: u8, end: u8) -> u8 {
        if start == end {
            0
        } else if start < end {
            end - start
        } else {
            (24 - start) + end
        }
    }

    pub fn duration_hours(&self) -> u8 {
        Self::compute_duration_hours(self.start_hour % 24, self.end_hour % 24)
    }

    pub fn is_active_at(&self, hour: u8) -> bool {
        let h = hour % 24;
        let start = self.start_hour % 24;
        let end = self.end_hour % 24;
        if start == end {
            return false;
        }
        if start < end {
            h >= start && h < end
        } else {
            h >= start || h < end
        }
    }

    pub fn is_break_at(&self, hour: u8) -> bool {
        self.is_active_at(hour) && (hour % 24) == (self.break_start_hour % 24)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkplaceProfile {
    pub name: String,
    pub district: String,
    pub location: GridCoord,
    pub station_role: String,
    pub capacity: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SkillMasteryTier {
    #[default]
    Novice,
    Apprentice,
    Journeyman,
    Artisan,
    Master,
}

impl SkillMasteryTier {
    pub fn from_level(level: f32) -> Self {
        if level >= 85.0 {
            SkillMasteryTier::Master
        } else if level >= 65.0 {
            SkillMasteryTier::Artisan
        } else if level >= 40.0 {
            SkillMasteryTier::Journeyman
        } else if level >= 20.0 {
            SkillMasteryTier::Apprentice
        } else {
            SkillMasteryTier::Novice
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            SkillMasteryTier::Novice => "Novice",
            SkillMasteryTier::Apprentice => "Apprentice",
            SkillMasteryTier::Journeyman => "Journeyman",
            SkillMasteryTier::Artisan => "Artisan",
            SkillMasteryTier::Master => "Master",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Apprentice" => SkillMasteryTier::Apprentice,
            "Journeyman" => SkillMasteryTier::Journeyman,
            "Artisan" => SkillMasteryTier::Artisan,
            "Master" => SkillMasteryTier::Master,
            _ => SkillMasteryTier::Novice,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillProgress {
    pub skill_key: String,
    pub display_name: String,
    pub level: f32,
    pub xp: f32,
    pub mastery_tier: SkillMasteryTier,
}

impl SkillProgress {
    pub fn new(skill_key: impl Into<String>, display_name: impl Into<String>, level: f32) -> Self {
        let clamped_level = level.clamp(0.0, 100.0);
        Self {
            skill_key: skill_key.into(),
            display_name: display_name.into(),
            level: clamped_level,
            xp: 0.0,
            mastery_tier: SkillMasteryTier::from_level(clamped_level),
        }
    }

    /// Adds bounded XP, rolling over each 100.0 XP into +1.0 skill level (capped at 100.0).
    pub fn gain_xp(&mut self, amount: f32) -> bool {
        if !amount.is_finite() || amount <= 0.0 || self.level >= 100.0 {
            return false;
        }
        let total = finite_clamp(self.xp, 0.0, 99.99) + amount.clamp(0.0, 500.0);
        let gained_levels = (total / 100.0).floor();
        self.xp = total - gained_levels * 100.0;
        self.level = (self.level + gained_levels).clamp(0.0, 100.0);
        if self.level >= 100.0 {
            self.xp = 0.0;
        }
        self.mastery_tier = SkillMasteryTier::from_level(self.level);
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkDuty {
    pub id: Uuid,
    pub duty_key: String,
    pub title: String,
    pub target_hour: u8,
    pub duration_minutes: u16,
    pub progress_minutes: f32,
    pub completed_today: bool,
    pub energy_cost: f32,
    pub skill_key: String,
    pub skill_xp_reward: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkStepOutcome {
    pub changed: bool,
    pub completed_duty_title: Option<String>,
    pub shift_completed: bool,
}

/// Compact read-only summary exposed on `NpcState` (backward-compatible via `#[serde(default)]`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkProfileSummary {
    pub profession: ProfessionKind,
    pub role_title: String,
    pub workplace_name: String,
    pub workplace_district: String,
    pub shift_label: String,
    pub shift_start_hour: u8,
    pub shift_end_hour: u8,
    pub work_fatigue: f32,
    pub duties_completed_today: u16,
    pub duties_total_today: u16,
    pub shifts_completed_total: u32,
    pub active_duty_title: Option<String>,
    pub primary_skill_name: String,
    pub primary_skill_level: f32,
    pub primary_skill_tier: SkillMasteryTier,
}

/// Full authoritative per-NPC daily work & profession state (Stage 2.3.1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DailyWorkProfile {
    pub profession: ProfessionKind,
    pub role_title: String,
    pub workplace: WorkplaceProfile,
    pub shift: WorkShift,
    pub skills: Vec<SkillProgress>,
    pub duties: Vec<WorkDuty>,
    pub work_fatigue: f32,
    pub shifts_completed_total: u32,
    pub duties_completed_today: u16,
    pub last_work_date: String,
    pub active_duty_title: Option<String>,
}

impl DailyWorkProfile {
    pub fn is_uninitialized(&self) -> bool {
        self.role_title.is_empty() && self.duties.is_empty()
    }

    pub fn clamp_all(&mut self) {
        self.work_fatigue = finite_clamp(self.work_fatigue, 0.0, 100.0);
        for skill in &mut self.skills {
            skill.level = finite_clamp(skill.level, 0.0, 100.0);
            skill.xp = finite_clamp(skill.xp, 0.0, 99.99);
            skill.mastery_tier = SkillMasteryTier::from_level(skill.level);
        }
        for duty in &mut self.duties {
            let max_m = duty.duration_minutes.max(1) as f32;
            duty.progress_minutes = finite_clamp(duty.progress_minutes, 0.0, max_m);
        }
        self.duties_completed_today =
            self.duties.iter().filter(|d| d.completed_today).count() as u16;
    }

    /// Resets daily duty completion flags when the authoritative world calendar rolls to a new date.
    pub fn reset_for_new_day(&mut self, date_str: &str) -> bool {
        if date_str.is_empty() || self.last_work_date == date_str {
            return false;
        }
        self.last_work_date = date_str.to_string();
        for duty in &mut self.duties {
            duty.completed_today = false;
            duty.progress_minutes = 0.0;
        }
        self.duties_completed_today = 0;
        self.active_duty_title = None;
        self.work_fatigue = (self.work_fatigue * 0.45).clamp(0.0, 100.0);
        true
    }

    /// Advances active work duties & professional skill XP while the NPC is working on shift.
    pub fn advance_work_progress(
        &mut self,
        date_str: &str,
        current_hour: u8,
        elapsed_game_minutes: f32,
        diligence: f32,
    ) -> WorkStepOutcome {
        let mut outcome = WorkStepOutcome::default();
        if self.reset_for_new_day(date_str) {
            outcome.changed = true;
        }
        if !elapsed_game_minutes.is_finite()
            || elapsed_game_minutes <= 0.0
            || self.duties.is_empty()
        {
            return outcome;
        }
        if !self.shift.is_active_at(current_hour) {
            if self.active_duty_title.is_some() {
                self.active_duty_title = None;
                outcome.changed = true;
            }
            return outcome;
        }

        // Select the earliest due incomplete duty, falling back to first incomplete duty on shift.
        let selected_idx = self
            .duties
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.completed_today)
            .min_by_key(|(_, d)| {
                let is_due = d.target_hour <= current_hour;
                (!is_due, d.target_hour)
            })
            .map(|(i, _)| i);

        let Some(idx) = selected_idx else {
            if self.active_duty_title.is_some() {
                self.active_duty_title = None;
                outcome.changed = true;
            }
            return outcome;
        };

        let efficiency = (0.75 + finite_clamp(diligence, 0.0, 1.0) * 0.50).clamp(0.75, 1.25);
        let delta_minutes = elapsed_game_minutes.clamp(0.0, 240.0) * efficiency;
        let prev_progress = self.duties[idx].progress_minutes;
        let required = self.duties[idx].duration_minutes.max(1) as f32;
        self.duties[idx].progress_minutes = (prev_progress + delta_minutes).min(required);

        let duty_title = self.duties[idx].title.clone();
        if self.active_duty_title.as_deref() != Some(duty_title.as_str()) {
            self.active_duty_title = Some(duty_title.clone());
            outcome.changed = true;
        }

        let fatigue_rate =
            (self.duties[idx].energy_cost.clamp(1.0, 30.0) / required) * delta_minutes;
        let prev_fatigue = self.work_fatigue;
        self.work_fatigue = (self.work_fatigue + fatigue_rate).clamp(0.0, 100.0);
        if (self.work_fatigue - prev_fatigue).abs() >= 0.25
            || (self.duties[idx].progress_minutes - prev_progress).abs() >= 1.0
        {
            outcome.changed = true;
        }

        if self.duties[idx].progress_minutes >= required {
            self.duties[idx].completed_today = true;
            self.duties_completed_today =
                self.duties.iter().filter(|d| d.completed_today).count() as u16;
            let reward_skill = self.duties[idx].skill_key.clone();
            let reward_xp = self.duties[idx].skill_xp_reward;
            if let Some(skill) = self.skills.iter_mut().find(|s| s.skill_key == reward_skill) {
                skill.gain_xp(reward_xp);
            } else if let Some(first_skill) = self.skills.first_mut() {
                first_skill.gain_xp(reward_xp);
            }
            outcome.completed_duty_title = Some(duty_title);
            outcome.changed = true;

            if self.duties.iter().all(|d| d.completed_today) {
                self.shifts_completed_total = self.shifts_completed_total.saturating_add(1);
                self.active_duty_title = None;
                outcome.shift_completed = true;
            } else {
                self.active_duty_title = self
                    .duties
                    .iter()
                    .find(|d| !d.completed_today)
                    .map(|d| d.title.clone());
            }
        }

        outcome
    }

    /// Gently recovers work fatigue during rest, sleep, or off-shift leisure.
    pub fn recover_fatigue(&mut self, elapsed_game_minutes: f32, is_sleeping: bool) -> bool {
        if !elapsed_game_minutes.is_finite()
            || elapsed_game_minutes <= 0.0
            || !self.work_fatigue.is_finite()
            || self.work_fatigue <= 0.0
        {
            self.work_fatigue = finite_clamp(self.work_fatigue, 0.0, 100.0);
            return false;
        }
        let rate_per_min = if is_sleeping { 0.22 } else { 0.08 };
        let prev = self.work_fatigue;
        self.work_fatigue =
            (self.work_fatigue - elapsed_game_minutes * rate_per_min).clamp(0.0, 100.0);
        (prev - self.work_fatigue) >= 0.5 || (prev > 0.0 && self.work_fatigue == 0.0)
    }

    pub fn to_summary_view(&self) -> WorkProfileSummary {
        let primary = self.skills.first();
        WorkProfileSummary {
            profession: self.profession,
            role_title: self.role_title.clone(),
            workplace_name: self.workplace.name.clone(),
            workplace_district: self.workplace.district.clone(),
            shift_label: self.shift.label.clone(),
            shift_start_hour: self.shift.start_hour,
            shift_end_hour: self.shift.end_hour,
            work_fatigue: (self.work_fatigue * 10.0).round() / 10.0,
            duties_completed_today: self.duties_completed_today,
            duties_total_today: self.duties.len() as u16,
            shifts_completed_total: self.shifts_completed_total,
            active_duty_title: self.active_duty_title.clone(),
            primary_skill_name: primary
                .map(|s| s.display_name.clone())
                .unwrap_or_else(|| self.profession.title_ru().to_string()),
            primary_skill_level: primary.map(|s| s.level).unwrap_or(15.0),
            primary_skill_tier: primary
                .map(|s| s.mastery_tier)
                .unwrap_or(SkillMasteryTier::Novice),
        }
    }
}

/// Deterministic UUID derivation for stable duty IDs across legacy save hydrations.
fn deterministic_duty_id(npc_id: Uuid, duty_key: &str) -> Uuid {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325 ^ (npc_id.as_u128() as u64);
    let mut h2: u64 = 0x9e37_79b9_7f4a_7c15 ^ ((npc_id.as_u128() >> 64) as u64);
    for b in duty_key.as_bytes() {
        h1 = (h1 ^ (*b as u64)).wrapping_mul(0x0100_0000_01b3);
        h2 = (h2.rotate_left(7) ^ (*b as u64)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    }
    Uuid::from_u128(((h1 as u128) << 64) | (h2 as u128))
}

fn district_for_tile(tile: GridCoord) -> &'static str {
    if tile.y <= 18 {
        "Северный проспект и Ворота"
    } else if tile.y >= 44 {
        "Южный берег канала"
    } else if (20..=40).contains(&tile.x) && (24..=42).contains(&tile.y) {
        "Рыночная площадь"
    } else if tile.x < 24 {
        "Западный ремесленный квартал"
    } else {
        "Восточный жилой квартал"
    }
}

fn build_skills_for_profession(
    profession: ProfessionKind,
    age: u8,
    diligence: f32,
) -> Vec<SkillProgress> {
    let experience_bonus = ((age.saturating_sub(18)) as f32 * 1.35).min(45.0);
    let diligence_bonus = diligence.clamp(0.0, 1.0) * 18.0;
    let primary_level = (20.0 + experience_bonus + diligence_bonus).clamp(15.0, 92.0);
    let secondary_level = (primary_level * 0.78).clamp(10.0, 84.0);

    let specs: &[(&str, &str, f32)] = match profession {
        ProfessionKind::Baker => &[
            ("baking", "Хлебопечение", primary_level),
            ("hearth_control", "Контроль каменной печи", secondary_level),
        ],
        ProfessionKind::Blacksmith => &[
            ("forging", "Кузнечное дело", primary_level),
            ("metallurgy", "Закалка стали", secondary_level),
        ],
        ProfessionKind::Apothecary => &[
            ("herbalism", "Травничество и настои", primary_level),
            ("alchemy_care", "Приготовление снадобий", secondary_level),
        ],
        ProfessionKind::TavernKeeper => &[
            ("hospitality", "Управление таверной", primary_level),
            ("brewing_service", "Снабжение и подача", secondary_level),
        ],
        ProfessionKind::Merchant => &[
            ("trading", "Торговля и оценка товаров", primary_level),
            ("bookkeeping", "Учёт выручки и запасов", secondary_level),
        ],
        ProfessionKind::GarrisonGuard => &[
            ("patrol_vigilance", "Караульная служба", primary_level),
            ("logistics_discipline", "Устав и снабжение", secondary_level),
        ],
        ProfessionKind::TownClerk => &[
            (
                "record_keeping",
                "Городское делопроизводство",
                primary_level,
            ),
            ("civic_law", "Реестры и патенты", secondary_level),
        ],
        ProfessionKind::Physician => &[
            ("medicine", "Врачебное дело", primary_level),
            ("diagnostics", "Диагностика и уход", secondary_level),
        ],
        ProfessionKind::Schoolteacher => &[
            ("pedagogy", "Преподавание и грамота", primary_level),
            ("history_lore", "История и арифметика", secondary_level),
        ],
        ProfessionKind::Carpenter => &[
            ("carpentry", "Плотницкое мастерство", primary_level),
            ("structural_repair", "Ремонт балок и лодок", secondary_level),
        ],
        ProfessionKind::Boatman => &[
            ("navigation", "Судоходство по каналу", primary_level),
            ("cargo_handling", "Погрузка и перевозка", secondary_level),
        ],
        ProfessionKind::Courier => &[
            ("dispatch_speed", "Скоростная доставка", primary_level),
            ("route_memory", "Знание переулков района", secondary_level),
        ],
        ProfessionKind::LanternLighter => &[
            ("lantern_maintenance", "Обслуживание фонарей", primary_level),
            ("night_watch", "Ночной обход кварталов", secondary_level),
        ],
        ProfessionKind::Laborer => &[
            ("general_craft", "Хозяйственные работы", primary_level),
            ("endurance", "Выносливость", secondary_level),
        ],
    };

    specs
        .iter()
        .map(|(k, name, lvl)| SkillProgress::new(*k, *name, *lvl))
        .collect()
}

fn build_duties_for_profession(
    npc_id: Uuid,
    profession: ProfessionKind,
    shift: &WorkShift,
) -> Vec<WorkDuty> {
    let start = shift.start_hour % 24;
    let dur = shift.duration_hours().max(3);
    let mid = (start + dur / 3) % 24;
    let late = (start + (dur * 2) / 3) % 24;

    let templates: [(&str, &str, u8, u16, f32, &str, f32); 3] = match profession {
        ProfessionKind::Baker => [
            (
                "prepare_hearth",
                "Растопить каменную печь и замесить тесто",
                start,
                45,
                9.0,
                "hearth_control",
                18.0,
            ),
            (
                "bake_morning_batch",
                "Выпечь партию ржаного хлеба и булок",
                mid,
                60,
                12.0,
                "baking",
                24.0,
            ),
            (
                "stock_counter",
                "Выложить свежую выпечку и сверить запасы муки",
                late,
                40,
                7.0,
                "baking",
                16.0,
            ),
        ],
        ProfessionKind::Blacksmith => [
            (
                "stoke_forge",
                "Раздуть горн и подготовить уголь",
                start,
                40,
                10.0,
                "metallurgy",
                18.0,
            ),
            (
                "forge_hardware",
                "Выковать подковы, скобы и инструмент",
                mid,
                70,
                15.0,
                "forging",
                26.0,
            ),
            (
                "temper_and_inspect",
                "Закалить изделия и проверить качество стали",
                late,
                45,
                9.0,
                "metallurgy",
                20.0,
            ),
        ],
        ProfessionKind::Apothecary => [
            (
                "sort_herbs",
                "Перебрать сушёные травы и склянки",
                start,
                40,
                6.0,
                "herbalism",
                18.0,
            ),
            (
                "brew_tinctures",
                "Приготовить травяные настойки и мази",
                mid,
                60,
                9.0,
                "alchemy_care",
                24.0,
            ),
            (
                "dispense_remedies",
                "Выдать снадобья жителям и пополнить каталог",
                late,
                45,
                7.0,
                "herbalism",
                16.0,
            ),
        ],
        ProfessionKind::TavernKeeper => [
            (
                "prepare_hall",
                "Подготовить зал, бочки и кухню таверны",
                start,
                45,
                8.0,
                "hospitality",
                18.0,
            ),
            (
                "serve_guests",
                "Обслуживать посетителей и поддерживать порядок",
                mid,
                70,
                11.0,
                "brewing_service",
                24.0,
            ),
            (
                "tally_cellar",
                "Сверить запасы погреба и дневную выручку",
                late,
                40,
                7.0,
                "hospitality",
                16.0,
            ),
        ],
        ProfessionKind::Merchant => [
            (
                "open_stall",
                "Разложить товар и открыть прилавок на площади",
                start,
                35,
                6.0,
                "trading",
                16.0,
            ),
            (
                "trade_customers",
                "Вести торговлю и переговоры с покупателями",
                mid,
                65,
                10.0,
                "trading",
                24.0,
            ),
            (
                "balance_ledger",
                "Подвести учёт выручки и проверить остатки",
                late,
                40,
                6.0,
                "bookkeeping",
                20.0,
            ),
        ],
        ProfessionKind::GarrisonGuard => [
            (
                "post_inspection",
                "Принять смену и проверить снаряжение поста",
                start,
                40,
                8.0,
                "logistics_discipline",
                18.0,
            ),
            (
                "district_patrol",
                "Провести патруль проспекта и досмотр у ворот",
                mid,
                70,
                13.0,
                "patrol_vigilance",
                26.0,
            ),
            (
                "file_watch_report",
                "Сдать рапорт дежурному офицеру Гарнизона",
                late,
                35,
                6.0,
                "logistics_discipline",
                18.0,
            ),
        ],
        ProfessionKind::TownClerk => [
            (
                "open_registers",
                "Подготовить городские реестры и печати",
                start,
                35,
                5.0,
                "record_keeping",
                16.0,
            ),
            (
                "process_patents",
                "Оформить торговые патенты и записи переписи",
                mid,
                65,
                9.0,
                "civic_law",
                24.0,
            ),
            (
                "archive_ledgers",
                "Систематизировать архив ратуши за день",
                late,
                40,
                6.0,
                "record_keeping",
                18.0,
            ),
        ],
        ProfessionKind::Physician => [
            (
                "prepare_clinic",
                "Подготовить инструменты и перевязочные материалы",
                start,
                35,
                6.0,
                "medicine",
                16.0,
            ),
            (
                "treat_patients",
                "Провести приём и осмотр жителей квартала",
                mid,
                70,
                11.0,
                "diagnostics",
                26.0,
            ),
            (
                "house_rounds",
                "Проведать ослабленных пациентов и обновить записи",
                late,
                45,
                8.0,
                "medicine",
                20.0,
            ),
        ],
        ProfessionKind::Schoolteacher => [
            (
                "prepare_lessons",
                "Подготовить доску, прописи и учебные тетради",
                start,
                35,
                5.0,
                "pedagogy",
                16.0,
            ),
            (
                "teach_classes",
                "Провести уроки грамоты, счёта и истории",
                mid,
                70,
                10.0,
                "pedagogy",
                26.0,
            ),
            (
                "review_notebooks",
                "Проверить работы учеников и план на завтра",
                late,
                40,
                6.0,
                "history_lore",
                18.0,
            ),
        ],
        ProfessionKind::Carpenter => [
            (
                "check_timber",
                "Отобрать брус и наточить рубанки",
                start,
                40,
                8.0,
                "carpentry",
                18.0,
            ),
            (
                "repair_frames",
                "Выполнить ремонт балок, ставней и лодок",
                mid,
                70,
                14.0,
                "structural_repair",
                26.0,
            ),
            (
                "tidy_workshop",
                "Убрать стружку и сложить готовые детали",
                late,
                35,
                6.0,
                "carpentry",
                16.0,
            ),
        ],
        ProfessionKind::Boatman => [
            (
                "inspect_barge",
                "Осмотреть лодку, вёсла и канаты у пристани",
                start,
                35,
                7.0,
                "navigation",
                16.0,
            ),
            (
                "ferry_cargo",
                "Перевезти мешки с мукой и дрова по каналу",
                mid,
                70,
                13.0,
                "cargo_handling",
                26.0,
            ),
            (
                "moor_vessel",
                "Пришвартовать судно и сдать накладные",
                late,
                35,
                6.0,
                "navigation",
                18.0,
            ),
        ],
        ProfessionKind::Courier => [
            (
                "collect_dispatches",
                "Забрать пакеты писем из ратуши и казарм",
                start,
                30,
                6.0,
                "route_memory",
                16.0,
            ),
            (
                "deliver_mail",
                "Разнести срочную почту по кварталам Сигансины",
                mid,
                65,
                13.0,
                "dispatch_speed",
                26.0,
            ),
            (
                "confirm_receipts",
                "Отметить вручённые депеши на почтовом посту",
                late,
                35,
                6.0,
                "route_memory",
                18.0,
            ),
        ],
        ProfessionKind::LanternLighter => [
            (
                "refill_oil",
                "Проверить фитили и заправить фонари маслом",
                start,
                40,
                7.0,
                "lantern_maintenance",
                18.0,
            ),
            (
                "light_avenues",
                "Зажечь уличные фонари вдоль проспектов и мостов",
                mid,
                65,
                11.0,
                "night_watch",
                26.0,
            ),
            (
                "inspect_lamps",
                "Проверить ровность пламени в вечернем квартале",
                late,
                40,
                7.0,
                "lantern_maintenance",
                18.0,
            ),
        ],
        ProfessionKind::Laborer => [
            (
                "morning_prep",
                "Подготовить инвентарь к рабочему дню",
                start,
                40,
                7.0,
                "general_craft",
                16.0,
            ),
            (
                "core_shift",
                "Выполнить основные поручения на рабочем месте",
                mid,
                65,
                12.0,
                "endurance",
                24.0,
            ),
            (
                "wrap_up_shift",
                "Навести порядок и завершить смену",
                late,
                35,
                6.0,
                "general_craft",
                16.0,
            ),
        ],
    };

    templates
        .into_iter()
        .map(
            |(
                duty_key,
                title,
                target_hour,
                duration_minutes,
                energy_cost,
                skill_key,
                skill_xp_reward,
            )| {
                WorkDuty {
                    id: deterministic_duty_id(npc_id, duty_key),
                    duty_key: duty_key.to_string(),
                    title: title.to_string(),
                    target_hour,
                    duration_minutes,
                    progress_minutes: 0.0,
                    completed_today: false,
                    energy_cost,
                    skill_key: skill_key.to_string(),
                    skill_xp_reward,
                }
            },
        )
        .collect()
}

/// Deterministically constructs a full Stage 2.3.1 `DailyWorkProfile` for any canonical,
/// procedurally generated, or legacy-hydrated NPC.
#[allow(clippy::too_many_arguments)]
pub fn build_work_profile_for_npc(
    npc_id: Uuid,
    role: &str,
    workplace_name: &str,
    work_tile: GridCoord,
    work_start: u8,
    work_end: u8,
    age: u8,
    diligence: f32,
) -> DailyWorkProfile {
    let profession = ProfessionKind::from_role_str(role);
    let shift = WorkShift::new(work_start, work_end);
    let skills = build_skills_for_profession(profession, age, diligence);
    let duties = build_duties_for_profession(npc_id, profession, &shift);
    let clean_workplace = if workplace_name.trim().is_empty() {
        format!("Рабочее место ({})", profession.title_ru())
    } else {
        workplace_name.to_string()
    };
    let capacity = match profession {
        ProfessionKind::GarrisonGuard | ProfessionKind::TavernKeeper => 6,
        ProfessionKind::Baker | ProfessionKind::Merchant => 4,
        _ => 3,
    };

    DailyWorkProfile {
        profession,
        role_title: role.to_string(),
        workplace: WorkplaceProfile {
            name: clean_workplace,
            district: district_for_tile(work_tile).to_string(),
            location: work_tile,
            station_role: profession.title_ru().to_string(),
            capacity,
        },
        shift,
        skills,
        duties,
        work_fatigue: 0.0,
        shifts_completed_total: 0,
        duties_completed_today: 0,
        last_work_date: "0844-04-01".to_string(),
        active_duty_title: None,
    }
}

// ============================================================================
// Stage 2.3.2 — Individual Autonomous Daily Planning (DailyPlan & PlannedBlock)
// ============================================================================

/// Semantic category of an autonomously planned block in an NPC's daily schedule.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlanBlockKind {
    #[default]
    MorningRoutine,
    WorkShift,
    WorkBreak,
    PersonalErrand,
    SocialMeeting,
    MeaningfulLeisure,
    EveningRest,
    NightSleep,
}

impl PlanBlockKind {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            PlanBlockKind::MorningRoutine => "MorningRoutine",
            PlanBlockKind::WorkShift => "WorkShift",
            PlanBlockKind::WorkBreak => "WorkBreak",
            PlanBlockKind::PersonalErrand => "PersonalErrand",
            PlanBlockKind::SocialMeeting => "SocialMeeting",
            PlanBlockKind::MeaningfulLeisure => "MeaningfulLeisure",
            PlanBlockKind::EveningRest => "EveningRest",
            PlanBlockKind::NightSleep => "NightSleep",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "WorkShift" => PlanBlockKind::WorkShift,
            "WorkBreak" => PlanBlockKind::WorkBreak,
            "PersonalErrand" => PlanBlockKind::PersonalErrand,
            "SocialMeeting" => PlanBlockKind::SocialMeeting,
            "MeaningfulLeisure" => PlanBlockKind::MeaningfulLeisure,
            "EveningRest" => PlanBlockKind::EveningRest,
            "NightSleep" => PlanBlockKind::NightSleep,
            _ => PlanBlockKind::MorningRoutine,
        }
    }

    pub fn default_activity(&self) -> NpcActivity {
        match self {
            PlanBlockKind::MorningRoutine => NpcActivity::Eating,
            PlanBlockKind::WorkShift => NpcActivity::Working,
            PlanBlockKind::WorkBreak => NpcActivity::Eating,
            PlanBlockKind::PersonalErrand => NpcActivity::Idle,
            PlanBlockKind::SocialMeeting => NpcActivity::Socializing,
            PlanBlockKind::MeaningfulLeisure => NpcActivity::Idle,
            PlanBlockKind::EveningRest => NpcActivity::Resting,
            PlanBlockKind::NightSleep => NpcActivity::Sleeping,
        }
    }
}

/// Execution lifecycle state for a single planned block within a day.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlanBlockStatus {
    #[default]
    Pending,
    Active,
    Completed,
    Skipped,
}

impl PlanBlockStatus {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            PlanBlockStatus::Pending => "Pending",
            PlanBlockStatus::Active => "Active",
            PlanBlockStatus::Completed => "Completed",
            PlanBlockStatus::Skipped => "Skipped",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Active" => PlanBlockStatus::Active,
            "Completed" => PlanBlockStatus::Completed,
            "Skipped" => PlanBlockStatus::Skipped,
            _ => PlanBlockStatus::Pending,
        }
    }
}

/// A single time-bounded, motivated block in an NPC's daily plan.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlannedBlock {
    pub id: Uuid,
    pub block_order: u8,
    pub kind: PlanBlockKind,
    pub title: String,
    pub start_hour: u8,
    pub end_hour: u8,
    pub target_tile: GridCoord,
    pub activity: NpcActivity,
    pub priority: f32,
    pub related_npc_id: Option<Uuid>,
    pub related_npc_name: Option<String>,
    pub reason: String,
    pub status: PlanBlockStatus,
}

impl PlannedBlock {
    pub fn is_active_at(&self, hour: u8) -> bool {
        let h = hour % 24;
        let start = self.start_hour % 24;
        let end = self.end_hour % 24;
        if start == end {
            return false;
        }
        if start < end {
            h >= start && h < end
        } else {
            h >= start || h < end
        }
    }
}

/// Compact read-only view exposed on `NpcState` (backward-compatible via `#[serde(default)]`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DailyPlanSummary {
    pub plan_date: String,
    pub focus_theme: String,
    pub total_blocks: u16,
    pub completed_blocks: u16,
    pub rebuilt_count: u32,
    pub active_block_kind: Option<PlanBlockKind>,
    pub active_block_title: Option<String>,
    pub next_block_title: Option<String>,
    pub next_block_hour: Option<u8>,
    #[serde(default)]
    pub adaptation_count: u16,
    #[serde(default)]
    pub last_adaptation_reason: Option<String>,
    #[serde(default)]
    pub preferred_leisure_style: LeisureStyle,
}

/// Full authoritative per-NPC daily plan rebuilt automatically on each new game day (Stage 2.3.2).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DailyPlan {
    pub plan_date: String,
    pub generation_seed: u64,
    pub focus_theme: String,
    pub blocks: Vec<PlannedBlock>,
    pub completed_blocks: u16,
    pub rebuilt_count: u32,
    #[serde(default)]
    pub adaptation_count: u16,
    #[serde(default)]
    pub last_adapted_hour: Option<u8>,
    #[serde(default)]
    pub last_adaptation_reason: Option<String>,
    #[serde(default)]
    pub adaptations: Vec<PlanAdaptationRecord>,
    #[serde(default)]
    pub preferred_leisure_style: LeisureStyle,
}

impl DailyPlan {
    pub fn is_uninitialized(&self) -> bool {
        self.plan_date.is_empty() && self.blocks.is_empty()
    }

    pub fn clamp_all(&mut self) {
        for block in &mut self.blocks {
            block.start_hour %= 24;
            block.end_hour %= 24;
            block.priority = finite_clamp(block.priority, 0.0, 1.0);
        }
        self.blocks.sort_by_key(|b| b.block_order);
        self.completed_blocks = self
            .blocks
            .iter()
            .filter(|b| b.status == PlanBlockStatus::Completed)
            .count() as u16;
        if let Some(h) = self.last_adapted_hour {
            self.last_adapted_hour = Some(h % 24);
        }
        if self.adaptations.len() > MAX_DAILY_PLAN_ADAPTATIONS as usize {
            let excess = self.adaptations.len() - MAX_DAILY_PLAN_ADAPTATIONS as usize;
            self.adaptations.drain(0..excess);
        }
        self.adaptation_count = self.adaptation_count.min(MAX_DAILY_PLAN_ADAPTATIONS);
    }

    /// Returns the planned block covering `hour` (preferring non-skipped, non-completed blocks).
    pub fn active_block_at(&self, hour: u8) -> Option<&PlannedBlock> {
        let h = hour % 24;
        self.blocks
            .iter()
            .find(|b| {
                b.is_active_at(h)
                    && !matches!(
                        b.status,
                        PlanBlockStatus::Completed | PlanBlockStatus::Skipped
                    )
            })
            .or_else(|| self.blocks.iter().find(|b| b.is_active_at(h)))
    }

    /// Advances block lifecycle states cleanly as in-game hours progress.
    /// Returns `true` if any block status or completed count changed.
    pub fn sync_progress_for_hour(
        &mut self,
        current_hour: u8,
        current_activity: NpcActivity,
    ) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let h = current_hour % 24;
        let mut changed = false;

        let active_idx = self.blocks.iter().position(|b| b.is_active_at(h));

        for (idx, block) in self.blocks.iter_mut().enumerate() {
            if Some(idx) == active_idx {
                if block.status == PlanBlockStatus::Pending {
                    let aligned = current_activity == block.activity
                        || current_activity == NpcActivity::Walking;
                    if aligned {
                        block.status = PlanBlockStatus::Active;
                        changed = true;
                    }
                }
            } else if block.status == PlanBlockStatus::Active {
                // Previous active window finished -> mark Completed
                block.status = PlanBlockStatus::Completed;
                changed = true;
            } else if let Some(cur_idx) = active_idx {
                if idx < cur_idx && block.status == PlanBlockStatus::Pending {
                    // Earlier block window passed without being activated -> mark Skipped
                    block.status = PlanBlockStatus::Skipped;
                    changed = true;
                }
            }
        }

        let new_completed = self
            .blocks
            .iter()
            .filter(|b| b.status == PlanBlockStatus::Completed)
            .count() as u16;
        if new_completed != self.completed_blocks {
            self.completed_blocks = new_completed;
            changed = true;
        }
        changed
    }

    pub fn to_summary_view(&self, current_hour: Option<u8>) -> DailyPlanSummary {
        let active = current_hour
            .and_then(|h| self.active_block_at(h))
            .or_else(|| {
                self.blocks
                    .iter()
                    .find(|b| b.status == PlanBlockStatus::Active)
            })
            .or_else(|| self.blocks.first());

        let next = active.and_then(|cur| {
            self.blocks
                .iter()
                .find(|b| b.block_order > cur.block_order && b.status == PlanBlockStatus::Pending)
        });

        DailyPlanSummary {
            plan_date: self.plan_date.clone(),
            focus_theme: self.focus_theme.clone(),
            total_blocks: self.blocks.len() as u16,
            completed_blocks: self.completed_blocks,
            rebuilt_count: self.rebuilt_count,
            active_block_kind: active.map(|b| b.kind),
            active_block_title: active.map(|b| b.title.clone()),
            next_block_title: next.map(|b| b.title.clone()),
            next_block_hour: next.map(|b| b.start_hour),
            adaptation_count: self.adaptation_count,
            last_adaptation_reason: self.last_adaptation_reason.clone(),
            preferred_leisure_style: self.preferred_leisure_style,
        }
    }
}

/// Read-only inputs required to deterministically build an NPC's individual `DailyPlan`.
pub struct DailyPlanInputs<'a> {
    pub npc_id: Uuid,
    pub plan_date: &'a str,
    pub work_profile: &'a DailyWorkProfile,
    pub personality: &'a Personality,
    pub identity: &'a NpcIdentity,
    pub needs: &'a NpcNeeds,
    pub relationships: &'a RelationshipBook,
    pub home_tile: GridCoord,
    pub work_tile: GridCoord,
    pub leisure_tile: GridCoord,
    pub food_tile: GridCoord,
    pub previous_rebuilt_count: u32,
}

fn deterministic_plan_seed(npc_id: Uuid, plan_date: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (npc_id.as_u128() as u64);
    h ^= (npc_id.as_u128() >> 64) as u64;
    for b in plan_date.as_bytes() {
        h = (h ^ (*b as u64)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn deterministic_block_id(
    npc_id: Uuid,
    plan_date: &str,
    block_order: u8,
    kind: PlanBlockKind,
) -> Uuid {
    let key = format!("{plan_date}:{block_order}:{}", kind.as_db_str());
    deterministic_duty_id(npc_id, &key)
}

fn hours_between(start: u8, end: u8) -> u8 {
    let s = start % 24;
    let e = end % 24;
    if s == e {
        0
    } else if s < e {
        e - s
    } else {
        (24 - s) + e
    }
}

fn pick_preferred_social_contact(
    relationships: &RelationshipBook,
) -> Option<(Uuid, String, &'static str)> {
    relationships
        .entries
        .iter()
        .filter(|r| {
            r.kind != RelationshipKind::Rival
                && r.affinity >= 15
                && r.metrics.hostility < 30.0
                && r.metrics.fear < 35.0
        })
        .max_by(|a, b| {
            let sa = a.affinity as f32 + a.metrics.friendship * 0.6 + a.trust as f32 * 0.4;
            let sb = b.affinity as f32 + b.metrics.friendship * 0.6 + b.trust as f32 * 0.4;
            sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|r| {
            let relation_label = match r.kind {
                RelationshipKind::Family => "родственником",
                RelationshipKind::Friend => "близким другом",
                RelationshipKind::Colleague => "коллегой",
                RelationshipKind::Neighbor => "соседом",
                _ => "знакомым",
            };
            (r.target_npc_id, r.target_name.clone(), relation_label)
        })
}

fn tailored_errand_title(profession: ProfessionKind, identity: &NpcIdentity, seed: u64) -> String {
    if let Some(goal) = identity.personal_goals.first() {
        let trimmed = goal.trim();
        if !trimmed.is_empty() && seed.is_multiple_of(2) {
            return format!("Личное поручение: {trimmed}");
        }
    }
    match profession {
        ProfessionKind::Baker | ProfessionKind::Merchant => {
            "Закупить свежие припасы и сверить расчёты на рынке".to_string()
        }
        ProfessionKind::Blacksmith | ProfessionKind::Carpenter => {
            "Проверить инструмент и подобрать материалы в ремесленном квартале".to_string()
        }
        ProfessionKind::Apothecary | ProfessionKind::Physician => {
            "Пополнить запас трав и навестить нуждающихся соседей".to_string()
        }
        ProfessionKind::GarrisonGuard | ProfessionKind::LanternLighter => {
            "Проверить снаряжение и обойти закреплённый квартал".to_string()
        }
        ProfessionKind::TownClerk | ProfessionKind::Schoolteacher => {
            "Привести в порядок бумаги и зайти в ратушу по делам".to_string()
        }
        _ => "Решить хозяйственные дела и заглянуть на торговую площадь".to_string(),
    }
}

fn tailored_leisure_title(
    profession: ProfessionKind,
    personality: &Personality,
    identity: &NpcIdentity,
) -> String {
    if let Some(pref) = identity.preferences.first() {
        let trimmed = pref.trim();
        if !trimmed.is_empty() {
            return format!("Досуг: {trimmed}");
        }
    }
    if personality.curiosity >= 0.72 {
        "Неспешная прогулка по проспектам и наблюдение за городом".to_string()
    } else if personality.sociability >= 0.72 {
        "Вечерний отдых и беседа в таверне «Роза»".to_string()
    } else {
        match profession {
            ProfessionKind::Boatman | ProfessionKind::Carpenter => {
                "Тихая прогулка вдоль южного берега канала".to_string()
            }
            ProfessionKind::Schoolteacher | ProfessionKind::TownClerk => {
                "Чтение книг и заметки о жизни Сигансины".to_string()
            }
            _ => "Спокойный досуг и прогулка по любимому кварталу".to_string(),
        }
    }
}

/// Deterministically builds an individualized, coherent 24-hour `DailyPlan` for an NPC
/// combining profession & shift, personality & habits, needs & fatigue, and social ties.
pub fn build_daily_plan_for_npc(inputs: DailyPlanInputs<'_>) -> DailyPlan {
    let plan_date = if inputs.plan_date.trim().is_empty() {
        "0844-04-01"
    } else {
        inputs.plan_date.trim()
    };
    let seed = deterministic_plan_seed(inputs.npc_id, plan_date);
    let wp = inputs.work_profile;
    let p = inputs.personality;
    let n = inputs.needs;

    let shift_start = wp.shift.start_hour % 24;
    let shift_end = wp.shift.end_hour % 24;
    let shift_dur = wp.shift.duration_hours();
    let fatigued =
        finite_clamp(wp.work_fatigue, 0.0, 100.0) >= 42.0 || n.rest < 55.0 || n.sleep < 50.0;
    let needs_social = n.social < 68.0 || n.belonging < 68.0 || p.sociability >= 0.65;
    let diligent = p.diligence >= 0.72 || p.responsibility >= 0.75;
    let preferred_contact = pick_preferred_social_contact(inputs.relationships);

    let focus_theme = if fatigued {
        "Восстановление сил и бережный ритм дня".to_string()
    } else if preferred_contact.is_some() && needs_social && p.sociability >= 0.60 {
        "Деловой день и тёплые встречи с близкими".to_string()
    } else if diligent {
        format!("Сосредоточенная смена ({})", wp.workplace.name)
    } else {
        "Размеренный день, поручения и отдых".to_string()
    };

    let morning_dur: u8 = if fatigued || p.diligence < 0.50 { 2 } else { 1 };
    let morning_start = (shift_start + 24 - morning_dur) % 24;

    let mut blocks: Vec<PlannedBlock> = Vec::with_capacity(8);
    let mut order: u8 = 0;

    let mut push_block = |kind: PlanBlockKind,
                          title: String,
                          start_hour: u8,
                          end_hour: u8,
                          target_tile: GridCoord,
                          activity: NpcActivity,
                          priority: f32,
                          related_npc_id: Option<Uuid>,
                          related_npc_name: Option<String>,
                          reason: String| {
        if start_hour % 24 == end_hour % 24 {
            return;
        }
        let id = deterministic_block_id(inputs.npc_id, plan_date, order, kind);
        blocks.push(PlannedBlock {
            id,
            block_order: order,
            kind,
            title,
            start_hour: start_hour % 24,
            end_hour: end_hour % 24,
            target_tile,
            activity,
            priority: finite_clamp(priority, 0.0, 1.0),
            related_npc_id,
            related_npc_name,
            reason,
            status: PlanBlockStatus::Pending,
        });
        order = order.saturating_add(1);
    };

    // 1. Morning routine before shift
    let morning_reason = if n.hunger < 65.0 || n.thirst < 65.0 {
        "Утренний завтрак и сборы перед сменой".to_string()
    } else if let Some(habit) = inputs.identity.habits.first() {
        format!("Утренний ритм ({habit})")
    } else {
        "Подготовка к рабочему дню".to_string()
    };
    let morning_target = if n.hunger < 60.0 && inputs.food_tile.x > 0 && inputs.food_tile.y > 0 {
        inputs.food_tile
    } else {
        inputs.home_tile
    };
    push_block(
        PlanBlockKind::MorningRoutine,
        format!(
            "Утренние дела и завтрак перед сменой ({})",
            wp.workplace.name
        ),
        morning_start,
        shift_start,
        morning_target,
        NpcActivity::Eating,
        if n.hunger < 55.0 { 0.85 } else { 0.65 },
        None,
        None,
        morning_reason,
    );

    // 2. Work shift (split around WorkBreak when shift >= 4 hours)
    if shift_dur >= 4 {
        let break_h = wp.shift.break_start_hour % 24;
        let break_end = (break_h + 1) % 24;
        let break_inside =
            wp.shift.is_active_at(break_h) && break_h != shift_start && break_end != shift_start;

        if break_inside {
            push_block(
                PlanBlockKind::WorkShift,
                format!("Первая часть смены: {}", wp.workplace.name),
                shift_start,
                break_h,
                inputs.work_tile,
                NpcActivity::Working,
                finite_clamp(0.74 + p.diligence * 0.20, 0.5, 0.96),
                None,
                None,
                format!("Профессия: {}", wp.profession.title_ru()),
            );

            let break_target = if inputs.food_tile.x > 0 && inputs.food_tile.y > 0 {
                inputs.food_tile
            } else {
                inputs.leisure_tile
            };
            push_block(
                PlanBlockKind::WorkBreak,
                "Обеденный перерыв и восстановление сил".to_string(),
                break_h,
                break_end,
                break_target,
                NpcActivity::Eating,
                if fatigued || n.hunger < 65.0 {
                    0.82
                } else {
                    0.64
                },
                None,
                None,
                "Плановый перерыв в середине смены".to_string(),
            );

            if break_end != shift_end {
                push_block(
                    PlanBlockKind::WorkShift,
                    format!("Вторая часть смены: {}", wp.workplace.name),
                    break_end,
                    shift_end,
                    inputs.work_tile,
                    NpcActivity::Working,
                    finite_clamp(0.72 + p.responsibility * 0.20, 0.5, 0.95),
                    None,
                    None,
                    format!(
                        "Завершение дневных обязанностей ({})",
                        wp.profession.title_ru()
                    ),
                );
            }
        } else {
            push_block(
                PlanBlockKind::WorkShift,
                format!("Рабочая смена: {}", wp.workplace.name),
                shift_start,
                shift_end,
                inputs.work_tile,
                NpcActivity::Working,
                finite_clamp(0.75 + p.diligence * 0.20, 0.5, 0.96),
                None,
                None,
                format!("Профессия: {}", wp.profession.title_ru()),
            );
        }
    } else if shift_dur > 0 {
        push_block(
            PlanBlockKind::WorkShift,
            format!("Рабочая смена: {}", wp.workplace.name),
            shift_start,
            shift_end,
            inputs.work_tile,
            NpcActivity::Working,
            0.78,
            None,
            None,
            format!("Профессия: {}", wp.profession.title_ru()),
        );
    }

    // 3. Post-shift free window before sleep
    // Reserve 7–8 hours for sleep right before `morning_start`
    let sleep_hours: u8 = if fatigued { 8 } else { 7 };
    let free_total = hours_between(shift_end, morning_start);
    let actual_sleep = sleep_hours.min(free_total.saturating_sub(1)).max(1);
    let sleep_start = (morning_start + 24 - actual_sleep) % 24;
    let free_window = hours_between(shift_end, sleep_start);

    let mut cursor = shift_end;
    let mut remaining = free_window;

    // 3a. Personal errand (1h) if enough time and not severely fatigued
    if remaining >= 3 && (diligent || !fatigued) {
        let next_h = (cursor + 1) % 24;
        push_block(
            PlanBlockKind::PersonalErrand,
            tailored_errand_title(wp.profession, inputs.identity, seed),
            cursor,
            next_h,
            inputs.leisure_tile,
            NpcActivity::Idle,
            finite_clamp(0.55 + p.responsibility * 0.22, 0.4, 0.85),
            None,
            None,
            "Самостоятельное хозяйственное поручение после смены".to_string(),
        );
        cursor = next_h;
        remaining = remaining.saturating_sub(1);
    }

    // 3b. Social meeting (1–2h) if positive relationship exists or social need calls for it
    if remaining >= 2 && (preferred_contact.is_some() || needs_social) {
        let dur: u8 = if remaining >= 4 && p.sociability >= 0.72 && !fatigued {
            2
        } else {
            1
        };
        let next_h = (cursor + dur) % 24;
        let (rel_id, rel_name, title, reason) =
            if let Some((cid, cname, clabel)) = preferred_contact {
                (
                    Some(cid),
                    Some(cname.clone()),
                    format!("Встреча с {cname}"),
                    format!("Поддержать связь с {clabel} ({cname})"),
                )
            } else {
                (
                    None,
                    None,
                    "Общение с соседями на площади Сигансины".to_string(),
                    "Потребность в живом общении и новостях района".to_string(),
                )
            };
        push_block(
            PlanBlockKind::SocialMeeting,
            title,
            cursor,
            next_h,
            inputs.leisure_tile,
            NpcActivity::Socializing,
            finite_clamp(
                0.58 + p.sociability * 0.28 + if n.social < 55.0 { 0.14 } else { 0.0 },
                0.4,
                0.92,
            ),
            rel_id,
            rel_name,
            reason,
        );
        cursor = next_h;
        remaining = remaining.saturating_sub(dur);
    }

    // 3c. Meaningful leisure (1–2h)
    if remaining >= 2 {
        let rest_reserve: u8 = if fatigued { 2 } else { 1 };
        let leisure_dur = remaining.saturating_sub(rest_reserve).clamp(1, 2);
        let next_h = (cursor + leisure_dur) % 24;
        push_block(
            PlanBlockKind::MeaningfulLeisure,
            tailored_leisure_title(wp.profession, p, inputs.identity),
            cursor,
            next_h,
            inputs.leisure_tile,
            NpcActivity::Idle,
            finite_clamp(0.52 + p.curiosity * 0.22, 0.35, 0.80),
            None,
            None,
            "Осмысленный досуг по склонностям и привычкам".to_string(),
        );
        cursor = next_h;
        remaining = remaining.saturating_sub(leisure_dur);
    }

    // 3d. Evening rest at home for any remaining pre-sleep hours
    if remaining >= 1 {
        push_block(
            PlanBlockKind::EveningRest,
            "Вечерний отдых и восстановление дома".to_string(),
            cursor,
            sleep_start,
            inputs.home_tile,
            NpcActivity::Resting,
            if fatigued { 0.84 } else { 0.66 },
            None,
            None,
            if fatigued {
                "Повышенная рабочая усталость — требуется спокойный отдых".to_string()
            } else {
                "Спокойное завершение дня дома".to_string()
            },
        );
    }

    // 4. Night sleep covering sleep_start .. morning_start
    push_block(
        PlanBlockKind::NightSleep,
        "Ночной сон и восстановление сил".to_string(),
        sleep_start,
        morning_start,
        inputs.home_tile,
        NpcActivity::Sleeping,
        if n.sleep < 45.0 { 0.94 } else { 0.82 },
        None,
        None,
        "Режим сна перед следующим днём".to_string(),
    );

    let preferred_leisure_style = LeisureStyle::for_npc(p, wp.work_fatigue);
    let mut plan = DailyPlan {
        plan_date: plan_date.to_string(),
        generation_seed: seed,
        focus_theme,
        blocks,
        completed_blocks: 0,
        rebuilt_count: inputs.previous_rebuilt_count,
        adaptation_count: 0,
        last_adapted_hour: None,
        last_adaptation_reason: None,
        adaptations: Vec::new(),
        preferred_leisure_style,
    };
    plan.clamp_all();
    plan
}

// ============================================================================
// Stage 2.3.3 — Dynamic Plan Adaptation & Meaningful Rest
// ============================================================================

/// Maximum dynamic plan adaptations per NPC per game day (prevents thrashing & unbounded growth).
pub const MAX_DAILY_PLAN_ADAPTATIONS: u16 = 6;

/// Preferred off-shift rest & leisure style determined by personality and fatigue.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum LeisureStyle {
    SocialTavern,
    ScenicWalk,
    #[default]
    QuietSolitude,
}

impl LeisureStyle {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            LeisureStyle::SocialTavern => "SocialTavern",
            LeisureStyle::ScenicWalk => "ScenicWalk",
            LeisureStyle::QuietSolitude => "QuietSolitude",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "SocialTavern" => LeisureStyle::SocialTavern,
            "ScenicWalk" => LeisureStyle::ScenicWalk,
            _ => LeisureStyle::QuietSolitude,
        }
    }

    pub fn for_npc(personality: &Personality, work_fatigue: f32) -> Self {
        let safe_fatigue = finite_clamp(work_fatigue, 0.0, 100.0);
        if safe_fatigue >= 58.0 || personality.shyness >= 0.55 {
            LeisureStyle::QuietSolitude
        } else if personality.sociability >= 0.68 && personality.shyness < 0.50 {
            LeisureStyle::SocialTavern
        } else if personality.curiosity >= 0.65 {
            LeisureStyle::ScenicWalk
        } else {
            LeisureStyle::QuietSolitude
        }
    }
}

/// Differentiated physiological & emotional recovery delta from meaningful rest/leisure.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MeaningfulRestEffect {
    pub fatigue_recovery_multiplier: f32,
    pub rest_need_delta: f32,
    pub social_need_delta: f32,
    pub belonging_need_delta: f32,
    pub stress_delta: f32,
    pub loneliness_delta: f32,
    pub joy_delta: f32,
    pub contentment_delta: f32,
}

/// Computes differentiated recovery for off-shift rest, social tavern leisure, or scenic walks.
/// All outputs are finite and strictly bounded to prevent runaway stats or NaN propagation.
pub fn compute_meaningful_rest_effect(
    style: LeisureStyle,
    activity: NpcActivity,
    at_home: bool,
    elapsed_game_minutes: f32,
) -> MeaningfulRestEffect {
    if !elapsed_game_minutes.is_finite() || elapsed_game_minutes <= 0.0 {
        return MeaningfulRestEffect {
            fatigue_recovery_multiplier: 1.0,
            ..MeaningfulRestEffect::default()
        };
    }
    let hours = finite_clamp(elapsed_game_minutes / 60.0, 0.0, 4.0);
    match style {
        LeisureStyle::QuietSolitude => {
            let home_bonus = if at_home { 1.25 } else { 1.0 };
            let mult = match activity {
                NpcActivity::Sleeping | NpcActivity::Resting => 1.30 * home_bonus,
                NpcActivity::Idle => 1.05 * home_bonus,
                _ => 1.0,
            };
            MeaningfulRestEffect {
                fatigue_recovery_multiplier: finite_clamp(mult, 0.8, 1.65),
                rest_need_delta: finite_clamp(2.4 * hours * home_bonus, 0.0, 14.0),
                social_need_delta: 0.0,
                belonging_need_delta: 0.0,
                stress_delta: -finite_clamp(0.10 * hours * home_bonus, 0.0, 0.45),
                loneliness_delta: 0.0,
                joy_delta: finite_clamp(0.03 * hours, 0.0, 0.15),
                contentment_delta: finite_clamp(0.07 * hours * home_bonus, 0.0, 0.30),
            }
        }
        LeisureStyle::SocialTavern => {
            let social_active = matches!(
                activity,
                NpcActivity::Socializing | NpcActivity::Eating | NpcActivity::Idle
            );
            let mult = if social_active { 0.95 } else { 1.0 };
            MeaningfulRestEffect {
                fatigue_recovery_multiplier: mult,
                rest_need_delta: finite_clamp(1.2 * hours, 0.0, 8.0),
                social_need_delta: if social_active {
                    finite_clamp(4.5 * hours, 0.0, 20.0)
                } else {
                    0.0
                },
                belonging_need_delta: if social_active {
                    finite_clamp(3.2 * hours, 0.0, 16.0)
                } else {
                    0.0
                },
                stress_delta: -finite_clamp(0.06 * hours, 0.0, 0.30),
                loneliness_delta: if social_active {
                    -finite_clamp(0.14 * hours, 0.0, 0.50)
                } else {
                    0.0
                },
                joy_delta: if social_active {
                    finite_clamp(0.09 * hours, 0.0, 0.35)
                } else {
                    0.0
                },
                contentment_delta: finite_clamp(0.05 * hours, 0.0, 0.25),
            }
        }
        LeisureStyle::ScenicWalk => {
            let walking_or_idle = matches!(
                activity,
                NpcActivity::Idle | NpcActivity::Walking | NpcActivity::Resting
            );
            MeaningfulRestEffect {
                fatigue_recovery_multiplier: if walking_or_idle { 1.12 } else { 1.0 },
                rest_need_delta: finite_clamp(1.8 * hours, 0.0, 10.0),
                social_need_delta: finite_clamp(0.8 * hours, 0.0, 5.0),
                belonging_need_delta: finite_clamp(0.6 * hours, 0.0, 4.0),
                stress_delta: -finite_clamp(0.09 * hours, 0.0, 0.40),
                loneliness_delta: -finite_clamp(0.04 * hours, 0.0, 0.20),
                joy_delta: finite_clamp(0.06 * hours, 0.0, 0.25),
                contentment_delta: finite_clamp(0.09 * hours, 0.0, 0.35),
            }
        }
    }
}

/// Cause that triggered a dynamic mid-day adjustment of an NPC's `DailyPlan`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PlanAdaptationTrigger {
    SevereFatigue,
    EmotionalDistress,
    GateAlarm,
    SuddenRain,
    MarketBell,
    SocialSupport,
}

impl PlanAdaptationTrigger {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            PlanAdaptationTrigger::SevereFatigue => "SevereFatigue",
            PlanAdaptationTrigger::EmotionalDistress => "EmotionalDistress",
            PlanAdaptationTrigger::GateAlarm => "GateAlarm",
            PlanAdaptationTrigger::SuddenRain => "SuddenRain",
            PlanAdaptationTrigger::MarketBell => "MarketBell",
            PlanAdaptationTrigger::SocialSupport => "SocialSupport",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "SevereFatigue" => PlanAdaptationTrigger::SevereFatigue,
            "EmotionalDistress" => PlanAdaptationTrigger::EmotionalDistress,
            "GateAlarm" => PlanAdaptationTrigger::GateAlarm,
            "SuddenRain" => PlanAdaptationTrigger::SuddenRain,
            "MarketBell" => PlanAdaptationTrigger::MarketBell,
            _ => PlanAdaptationTrigger::SocialSupport,
        }
    }
}

/// Audit record of a single mid-day adaptation applied to an NPC's `DailyPlan`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanAdaptationRecord {
    pub id: Uuid,
    pub trigger: PlanAdaptationTrigger,
    pub hour: u8,
    pub summary: String,
    pub affected_block_order: Option<u8>,
}

/// Event signal forwarded from the world simulation into `DailyPlan::adapt_to_context`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanEventSignal {
    Calm,
    GateAlarm,
    SuddenRain,
    MarketBell,
}

/// Inputs for bounded mid-day dynamic plan adaptation (Stage 2.3.3).
pub struct PlanAdaptationInputs<'a> {
    pub npc_id: Uuid,
    pub current_hour: u8,
    pub event: PlanEventSignal,
    pub work_fatigue: f32,
    pub needs: &'a NpcNeeds,
    pub personality: &'a Personality,
    pub emotions: &'a EmotionalState,
    pub relationships: &'a RelationshipBook,
    pub home_tile: GridCoord,
    pub leisure_tile: GridCoord,
    pub food_tile: GridCoord,
}

impl DailyPlan {
    /// Dynamically adapts remaining blocks of the active daily plan in response to
    /// fatigue, emotional distress/conflicts, world events, or social support needs.
    /// Strictly bounded by `MAX_DAILY_PLAN_ADAPTATIONS` and per-hour trigger cooldowns
    /// so plans never flicker or thrash across ticks.
    pub fn adapt_to_context(
        &mut self,
        inputs: PlanAdaptationInputs<'_>,
    ) -> Option<PlanAdaptationRecord> {
        if self.blocks.is_empty() || self.adaptation_count >= MAX_DAILY_PLAN_ADAPTATIONS {
            return None;
        }
        let h = inputs.current_hour % 24;
        let safe_fatigue = finite_clamp(inputs.work_fatigue, 0.0, 100.0);
        let safe_stress = finite_clamp(inputs.emotions.stress, 0.0, 1.0);
        let safe_fear = finite_clamp(inputs.emotions.fear, 0.0, 1.0);
        let safe_loneliness = finite_clamp(inputs.emotions.loneliness, 0.0, 1.0);

        // Refresh preferred leisure style smoothly from current fatigue & personality
        self.preferred_leisure_style = LeisureStyle::for_npc(inputs.personality, safe_fatigue);

        // Check if any upcoming SocialMeeting targets a now-hostile/rival contact
        let hostile_meeting_idx = self.blocks.iter().position(|b| {
            b.kind == PlanBlockKind::SocialMeeting
                && matches!(b.status, PlanBlockStatus::Pending | PlanBlockStatus::Active)
                && b.related_npc_id.is_some_and(|tid| {
                    inputs.relationships.get(tid).is_some_and(|r| {
                        r.kind == RelationshipKind::Rival
                            || r.affinity <= -15
                            || r.metrics.hostility >= 35.0
                            || r.metrics.fear >= 40.0
                    })
                })
        });

        let trigger = if inputs.event == PlanEventSignal::GateAlarm {
            PlanAdaptationTrigger::GateAlarm
        } else if safe_fatigue >= 70.0 || inputs.needs.rest < 30.0 || inputs.needs.sleep < 28.0 {
            PlanAdaptationTrigger::SevereFatigue
        } else if hostile_meeting_idx.is_some() || safe_stress >= 0.60 || safe_fear >= 0.55 {
            PlanAdaptationTrigger::EmotionalDistress
        } else if inputs.event == PlanEventSignal::SuddenRain {
            PlanAdaptationTrigger::SuddenRain
        } else if inputs.event == PlanEventSignal::MarketBell && safe_fatigue < 60.0 {
            PlanAdaptationTrigger::MarketBell
        } else if (inputs.needs.belonging < 45.0 || safe_loneliness >= 0.55)
            && pick_preferred_social_contact(inputs.relationships).is_some()
        {
            PlanAdaptationTrigger::SocialSupport
        } else {
            return None;
        };

        // Cooldown guard: never repeat the same trigger within the same in-game hour,
        // nor duplicate an identical trigger already applied on the same day unless an event changed.
        if self.last_adapted_hour == Some(h)
            && self
                .adaptations
                .last()
                .is_some_and(|last| last.trigger == trigger)
        {
            return None;
        }
        if matches!(
            trigger,
            PlanAdaptationTrigger::SevereFatigue
                | PlanAdaptationTrigger::SuddenRain
                | PlanAdaptationTrigger::MarketBell
                | PlanAdaptationTrigger::SocialSupport
        ) && self.adaptations.iter().any(|a| a.trigger == trigger)
        {
            return None;
        }

        let cur_idx = self.blocks.iter().position(|b| b.is_active_at(h));
        let find_optional_idx =
            |blocks: &[PlannedBlock], allow_work_break: bool| -> Option<usize> {
                let start_from = cur_idx.unwrap_or(0);
                blocks
                    .iter()
                    .enumerate()
                    .skip(start_from)
                    .find(|(_, b)| {
                        matches!(b.status, PlanBlockStatus::Pending | PlanBlockStatus::Active)
                            && (matches!(
                                b.kind,
                                PlanBlockKind::PersonalErrand
                                    | PlanBlockKind::MeaningfulLeisure
                                    | PlanBlockKind::SocialMeeting
                            ) || (allow_work_break && b.kind == PlanBlockKind::WorkBreak))
                    })
                    .map(|(i, _)| i)
            };

        let (affected_idx, summary) = match trigger {
            PlanAdaptationTrigger::GateAlarm => {
                let idx = find_optional_idx(&self.blocks, true)?;
                let b = &mut self.blocks[idx];
                if inputs.personality.bravery >= 0.65 {
                    b.kind = PlanBlockKind::PersonalErrand;
                    b.title = "Помочь жителям и проверить обстановку у ворот".to_string();
                    b.target_tile = inputs.leisure_tile;
                    b.activity = NpcActivity::Idle;
                    b.priority = 0.92;
                    b.related_npc_id = None;
                    b.related_npc_name = None;
                    b.reason = "Адаптация плана: тревога у ворот (храбрый отклик)".to_string();
                    (
                        idx,
                        "План перестроен из-за тревоги у ворот: помощь жителям".to_string(),
                    )
                } else {
                    b.kind = PlanBlockKind::EveningRest;
                    b.title = "Укрыться дома во время тревоги у ворот".to_string();
                    b.target_tile = inputs.home_tile;
                    b.activity = NpcActivity::Resting;
                    b.priority = 0.95;
                    b.related_npc_id = None;
                    b.related_npc_name = None;
                    b.reason = "Адаптация плана: укрытие дома при тревоге у ворот".to_string();
                    (
                        idx,
                        "План перестроен из-за тревоги у ворот: укрытие дома".to_string(),
                    )
                }
            }
            PlanAdaptationTrigger::SevereFatigue => {
                let idx = find_optional_idx(&self.blocks, false)?;
                let b = &mut self.blocks[idx];
                b.kind = PlanBlockKind::EveningRest;
                b.title = "Ранний восстановительный отдых дома после усталости".to_string();
                b.target_tile = inputs.home_tile;
                b.activity = NpcActivity::Resting;
                b.priority = 0.90;
                b.related_npc_id = None;
                b.related_npc_name = None;
                b.reason = "Адаптация плана: высокая усталость требует отдыха".to_string();
                self.focus_theme = "Восстановление сил после тяжёлой нагрузки".to_string();
                (
                    idx,
                    "Необязательные дела заменены на ранний отдых из-за усталости".to_string(),
                )
            }
            PlanAdaptationTrigger::EmotionalDistress => {
                let idx = hostile_meeting_idx.or_else(|| find_optional_idx(&self.blocks, false))?;
                let b = &mut self.blocks[idx];
                let cancelled_name = b.related_npc_name.clone();
                b.kind = PlanBlockKind::EveningRest;
                b.title = if let Some(ref cname) = cancelled_name {
                    format!("Отмена встречи с {cname} и спокойный отдых дома")
                } else {
                    "Спокойный отдых дома для снятия напряжения".to_string()
                };
                b.target_tile = inputs.home_tile;
                b.activity = NpcActivity::Resting;
                b.priority = 0.88;
                b.related_npc_id = None;
                b.related_npc_name = None;
                b.reason = "Адаптация плана: стресс или конфликт с собеседником".to_string();
                let msg = if let Some(cname) = cancelled_name {
                    format!("Встреча с {cname} отменена после конфликта, выбран спокойный отдых")
                } else {
                    "План скорректирован на спокойный отдых из-за стресса".to_string()
                };
                (idx, msg)
            }
            PlanAdaptationTrigger::SuddenRain => {
                let start_from = cur_idx.unwrap_or(0);
                let idx = self
                    .blocks
                    .iter()
                    .enumerate()
                    .skip(start_from)
                    .find(|(_, b)| {
                        matches!(b.status, PlanBlockStatus::Pending | PlanBlockStatus::Active)
                            && matches!(
                                b.kind,
                                PlanBlockKind::MeaningfulLeisure | PlanBlockKind::PersonalErrand
                            )
                    })
                    .map(|(i, _)| i)?;
                let b = &mut self.blocks[idx];
                if self.preferred_leisure_style == LeisureStyle::SocialTavern
                    && inputs.food_tile.x > 0
                    && inputs.food_tile.y > 0
                {
                    b.kind = PlanBlockKind::SocialMeeting;
                    b.title = "Переждать ливень в тепле таверны «Роза»".to_string();
                    b.target_tile = inputs.food_tile;
                    b.activity = NpcActivity::Socializing;
                    b.priority = 0.78;
                    b.reason =
                        "Адаптация плана: перенос прогулки в таверну из-за ливня".to_string();
                    (
                        idx,
                        "Уличный блок перенесён в таверну «Роза» из-за внезапного ливня"
                            .to_string(),
                    )
                } else {
                    b.kind = PlanBlockKind::EveningRest;
                    b.title = "Переждать ливень дома за спокойным отдыхом".to_string();
                    b.target_tile = inputs.home_tile;
                    b.activity = NpcActivity::Resting;
                    b.priority = 0.80;
                    b.reason = "Адаптация плана: укрытие дома от внезапного ливня".to_string();
                    (
                        idx,
                        "Уличный блок перенесён домой из-за внезапного ливня".to_string(),
                    )
                }
            }
            PlanAdaptationTrigger::MarketBell => {
                let start_from = cur_idx.unwrap_or(0);
                let idx = self
                    .blocks
                    .iter()
                    .enumerate()
                    .skip(start_from)
                    .find(|(_, b)| {
                        matches!(b.status, PlanBlockStatus::Pending | PlanBlockStatus::Active)
                            && matches!(
                                b.kind,
                                PlanBlockKind::MeaningfulLeisure | PlanBlockKind::PersonalErrand
                            )
                    })
                    .map(|(i, _)| i)?;
                let b = &mut self.blocks[idx];
                b.kind = PlanBlockKind::SocialMeeting;
                b.title = "Выйти на рыночную площадь по звону ярмарочного колокола".to_string();
                b.target_tile = inputs.leisure_tile;
                b.activity = NpcActivity::Socializing;
                b.priority = 0.80;
                b.reason = "Адаптация плана: ярмарочный колокол на площади".to_string();
                (
                    idx,
                    "План скорректирован ради посещения рыночной площади по звону колокола"
                        .to_string(),
                )
            }
            PlanAdaptationTrigger::SocialSupport => {
                let (cid, cname, clabel) = pick_preferred_social_contact(inputs.relationships)?;
                let start_from = cur_idx.unwrap_or(0);
                let idx = self
                    .blocks
                    .iter()
                    .enumerate()
                    .skip(start_from)
                    .find(|(_, b)| {
                        matches!(b.status, PlanBlockStatus::Pending | PlanBlockStatus::Active)
                            && b.kind == PlanBlockKind::PersonalErrand
                    })
                    .map(|(i, _)| i)?;
                let b = &mut self.blocks[idx];
                b.kind = PlanBlockKind::SocialMeeting;
                b.title = format!("Навестить близкого жителя ({cname}) для поддержки");
                b.target_tile = inputs.leisure_tile;
                b.activity = NpcActivity::Socializing;
                b.priority = 0.82;
                b.related_npc_id = Some(cid);
                b.related_npc_name = Some(cname.clone());
                b.reason = format!("Адаптация плана: поддержка и тёплая встреча с {clabel}");
                (
                    idx,
                    format!("Хозяйственное поручение заменено на встречу с {cname}"),
                )
            }
        };

        let affected_order = self.blocks[affected_idx].block_order;
        let next_idx = self.adaptation_count;
        let rec_id = deterministic_duty_id(
            inputs.npc_id,
            &format!(
                "adapt:{}:{}:{next_idx}",
                self.plan_date,
                trigger.as_db_str()
            ),
        );
        let record = PlanAdaptationRecord {
            id: rec_id,
            trigger,
            hour: h,
            summary: summary.clone(),
            affected_block_order: Some(affected_order),
        };
        self.adaptation_count = self.adaptation_count.saturating_add(1);
        self.last_adapted_hour = Some(h);
        self.last_adaptation_reason = Some(summary);
        self.adaptations.push(record.clone());
        self.clamp_all();
        Some(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_handles_day_and_overnight_windows_safely() {
        let day = WorkShift::new(6, 16);
        assert!(day.is_active_at(6));
        assert!(day.is_active_at(15));
        assert!(!day.is_active_at(16));
        assert_eq!(day.duration_hours(), 10);
        assert_eq!(day.cadence, ShiftCadence::EarlyMorning);

        let night = WorkShift::new(20, 4);
        assert!(night.is_active_at(22));
        assert!(night.is_active_at(2));
        assert!(!night.is_active_at(4));
        assert!(!night.is_active_at(12));
        assert_eq!(night.duration_hours(), 8);

        let zero = WorkShift::new(8, 8);
        assert!(!zero.is_active_at(8));
        assert_eq!(zero.duration_hours(), 0);
    }

    #[test]
    fn duty_progression_awards_skill_xp_completes_shift_and_resets_next_day() {
        let npc_id = Uuid::new_v4();
        let mut profile = build_work_profile_for_npc(
            npc_id,
            "Baker",
            "Пекарня Сигансины",
            GridCoord { x: 22, y: 26 },
            6,
            16,
            42,
            0.90,
        );
        assert_eq!(profile.profession, ProfessionKind::Baker);
        assert_eq!(profile.duties.len(), 3);
        assert_eq!(profile.skills.len(), 2);

        let initial_xp: f32 = profile.skills.iter().map(|s| s.level * 100.0 + s.xp).sum();

        // Advance through all 3 duties during active shift
        let o1 = profile.advance_work_progress("0844-04-01", 7, 50.0, 0.90);
        assert!(o1.changed);
        assert!(o1.completed_duty_title.is_some());
        assert_eq!(profile.duties_completed_today, 1);

        let o2 = profile.advance_work_progress("0844-04-01", 10, 70.0, 0.90);
        assert!(o2.completed_duty_title.is_some());
        assert_eq!(profile.duties_completed_today, 2);

        let o3 = profile.advance_work_progress("0844-04-01", 13, 60.0, 0.90);
        assert!(o3.completed_duty_title.is_some());
        assert!(o3.shift_completed);
        assert_eq!(profile.duties_completed_today, 3);
        assert_eq!(profile.shifts_completed_total, 1);
        assert!(profile.work_fatigue > 0.0);

        let after_xp: f32 = profile.skills.iter().map(|s| s.level * 100.0 + s.xp).sum();
        assert!(after_xp > initial_xp);

        // Next day resets daily duties while preserving lifetime shifts & skills
        let o4 = profile.advance_work_progress("0844-04-02", 6, 5.0, 0.90);
        assert!(o4.changed);
        assert_eq!(profile.last_work_date, "0844-04-02");
        assert_eq!(profile.duties_completed_today, 0);
        assert_eq!(profile.shifts_completed_total, 1);
    }

    #[test]
    fn fatigue_recovers_while_resting_and_sleeping() {
        let mut profile = build_work_profile_for_npc(
            Uuid::new_v4(),
            "Blacksmith",
            "Кузница Келлера",
            GridCoord { x: 40, y: 26 },
            7,
            18,
            48,
            0.94,
        );
        profile.work_fatigue = 40.0;
        assert!(profile.recover_fatigue(60.0, false));
        assert!(profile.work_fatigue < 40.0);
        assert!(profile.recover_fatigue(200.0, true));
        assert_eq!(profile.work_fatigue, 0.0);
    }

    #[test]
    fn nan_and_infinity_inputs_are_safely_rejected() {
        let mut profile = build_work_profile_for_npc(
            Uuid::new_v4(),
            "Baker",
            "Пекарня Сигансины",
            GridCoord { x: 22, y: 26 },
            6,
            16,
            42,
            0.90,
        );
        let o1 = profile.advance_work_progress("0844-04-01", 8, f32::NAN, f32::INFINITY);
        assert!(!o1.changed);
        assert!(profile.work_fatigue.is_finite());
        assert!(!profile.skills[0].gain_xp(f32::NAN));
        assert!(!profile.skills[0].gain_xp(f32::INFINITY));
        assert!(!profile.recover_fatigue(f32::NAN, true));
        profile.work_fatigue = f32::NAN;
        profile.clamp_all();
        assert_eq!(profile.work_fatigue, 0.0);
    }

    #[test]
    fn daily_plan_builds_coherent_tailored_blocks_with_social_ties() {
        let npc_id = Uuid::new_v4();
        let friend_id = Uuid::new_v4();
        let wp = build_work_profile_for_npc(
            npc_id,
            "Baker",
            "Пекарня Сигансины",
            GridCoord { x: 22, y: 26 },
            6,
            16,
            42,
            0.90,
        );
        let personality = Personality::new(0.82, 0.50, 0.85, 0.10, 0.88, 0.55, 0.74, 0.90);
        let identity = NpcIdentity {
            habits: vec!["Проверяет печь до рассвета".into()],
            preferences: vec!["Тёплые беседы на площади".into()],
            personal_goals: vec!["Подобрать лучшую муку у мельника".into()],
            ..NpcIdentity::default()
        };
        let needs = NpcNeeds::default();
        let mut rels = RelationshipBook::default();
        rels.record_interaction(friend_id, "Hannah Weber", 45, 50, "0844-04-01T06:00:00");

        let plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id,
            plan_date: "0844-04-01",
            work_profile: &wp,
            personality: &personality,
            identity: &identity,
            needs: &needs,
            relationships: &rels,
            home_tile: GridCoord { x: 8, y: 9 },
            work_tile: GridCoord { x: 22, y: 26 },
            leisure_tile: GridCoord { x: 30, y: 34 },
            food_tile: GridCoord { x: 22, y: 41 },
            previous_rebuilt_count: 0,
        });

        assert_eq!(plan.plan_date, "0844-04-01");
        assert!(plan.blocks.len() >= 6);
        assert!(plan
            .blocks
            .iter()
            .any(|b| b.kind == PlanBlockKind::MorningRoutine));
        assert!(plan
            .blocks
            .iter()
            .any(|b| b.kind == PlanBlockKind::WorkShift));
        assert!(plan
            .blocks
            .iter()
            .any(|b| b.kind == PlanBlockKind::WorkBreak));
        assert!(plan
            .blocks
            .iter()
            .any(|b| b.kind == PlanBlockKind::NightSleep));
        let social = plan
            .blocks
            .iter()
            .find(|b| b.kind == PlanBlockKind::SocialMeeting)
            .expect("sociable NPC with colleague should schedule a social meeting");
        assert_eq!(social.related_npc_id, Some(friend_id));
        assert_eq!(social.related_npc_name.as_deref(), Some("Hannah Weber"));

        // Every single hour 0..24 must be covered cleanly
        for h in 0..24u8 {
            assert!(
                plan.active_block_at(h).is_some(),
                "hour {h} should be covered by a planned block"
            );
        }
    }

    #[test]
    fn daily_plan_handles_evening_shift_and_fatigue_adaptation() {
        let npc_id = Uuid::new_v4();
        let mut wp = build_work_profile_for_npc(
            npc_id,
            "Lantern Lighter",
            "Фонарная служба Сигансины",
            GridCoord { x: 29, y: 25 },
            16,
            23,
            54,
            0.86,
        );
        wp.work_fatigue = 65.0;
        let personality = Personality::new(0.42, 0.64, 0.76, 0.10, 0.90, 0.66, 0.52, 0.86);
        let identity = NpcIdentity::default();
        let needs = NpcNeeds {
            rest: 40.0,
            ..NpcNeeds::default()
        };
        let rels = RelationshipBook::default();

        let mut plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id,
            plan_date: "0844-04-02",
            work_profile: &wp,
            personality: &personality,
            identity: &identity,
            needs: &needs,
            relationships: &rels,
            home_tile: GridCoord { x: 49, y: 55 },
            work_tile: GridCoord { x: 29, y: 25 },
            leisure_tile: GridCoord { x: 35, y: 47 },
            food_tile: GridCoord { x: 22, y: 41 },
            previous_rebuilt_count: 1,
        });

        assert_eq!(plan.rebuilt_count, 1);
        assert!(plan.focus_theme.contains("Восстановление"));
        for h in 0..24u8 {
            assert!(
                plan.active_block_at(h).is_some(),
                "evening shift hour {h} must be covered"
            );
        }

        // Progress through morning routine into work shift
        let first_h = plan.blocks[0].start_hour;
        let first_act = plan.blocks[0].activity;
        assert!(plan.sync_progress_for_hour(first_h, first_act));
        assert_eq!(plan.blocks[0].status, PlanBlockStatus::Active);

        let second_h = plan.blocks[1].start_hour;
        let second_act = plan.blocks[1].activity;
        assert!(plan.sync_progress_for_hour(second_h, second_act));
        assert_eq!(plan.blocks[0].status, PlanBlockStatus::Completed);
        assert_eq!(plan.completed_blocks, 1);
    }

    #[test]
    fn daily_plan_clamps_non_finite_priorities() {
        let mut plan = DailyPlan {
            plan_date: "0844-04-01".to_string(),
            generation_seed: 42,
            focus_theme: "Тест".to_string(),
            blocks: vec![PlannedBlock {
                id: Uuid::new_v4(),
                block_order: 0,
                kind: PlanBlockKind::WorkShift,
                title: "Смена".to_string(),
                start_hour: 26,
                end_hour: 36,
                target_tile: GridCoord { x: 10, y: 10 },
                activity: NpcActivity::Working,
                priority: f32::NAN,
                related_npc_id: None,
                related_npc_name: None,
                reason: "Тест".to_string(),
                status: PlanBlockStatus::Pending,
            }],
            completed_blocks: 99,
            rebuilt_count: 0,
            adaptation_count: 0,
            last_adapted_hour: None,
            last_adaptation_reason: None,
            adaptations: Vec::new(),
            preferred_leisure_style: LeisureStyle::QuietSolitude,
        };
        plan.clamp_all();
        assert_eq!(plan.blocks[0].start_hour, 2);
        assert_eq!(plan.blocks[0].end_hour, 12);
        assert_eq!(plan.blocks[0].priority, 0.0);
        assert_eq!(plan.completed_blocks, 0);
    }

    #[test]
    fn stage233_plan_adapts_to_severe_fatigue_and_respects_cooldown() {
        let npc_id = Uuid::new_v4();
        let wp = build_work_profile_for_npc(
            npc_id,
            "Blacksmith",
            "Кузница Келлера",
            GridCoord { x: 40, y: 26 },
            7,
            17,
            48,
            0.90,
        );
        let personality = Personality::new(0.45, 0.75, 0.60, 0.25, 0.88, 0.50, 0.50, 0.90);
        let identity = NpcIdentity::default();
        let needs = NpcNeeds {
            rest: 22.0,
            ..NpcNeeds::default()
        };
        let emotions = EmotionalState::default();
        let rels = RelationshipBook::default();

        let mut plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id,
            plan_date: "0844-04-01",
            work_profile: &wp,
            personality: &personality,
            identity: &identity,
            needs: &needs,
            relationships: &rels,
            home_tile: GridCoord { x: 52, y: 9 },
            work_tile: GridCoord { x: 40, y: 26 },
            leisure_tile: GridCoord { x: 22, y: 41 },
            food_tile: GridCoord { x: 22, y: 41 },
            previous_rebuilt_count: 0,
        });

        let rec = plan
            .adapt_to_context(PlanAdaptationInputs {
                npc_id,
                current_hour: 17,
                event: PlanEventSignal::Calm,
                work_fatigue: 78.0,
                needs: &needs,
                personality: &personality,
                emotions: &emotions,
                relationships: &rels,
                home_tile: GridCoord { x: 52, y: 9 },
                leisure_tile: GridCoord { x: 22, y: 41 },
                food_tile: GridCoord { x: 22, y: 41 },
            })
            .expect("severe fatigue must trigger plan adaptation");
        assert_eq!(rec.trigger, PlanAdaptationTrigger::SevereFatigue);
        assert_eq!(plan.adaptation_count, 1);

        // Repeating the same fatigue trigger must NOT thrash
        let second = plan.adapt_to_context(PlanAdaptationInputs {
            npc_id,
            current_hour: 17,
            event: PlanEventSignal::Calm,
            work_fatigue: 82.0,
            needs: &needs,
            personality: &personality,
            emotions: &emotions,
            relationships: &rels,
            home_tile: GridCoord { x: 52, y: 9 },
            leisure_tile: GridCoord { x: 22, y: 41 },
            food_tile: GridCoord { x: 22, y: 41 },
        });
        assert!(
            second.is_none(),
            "cooldown must prevent thrashing on same trigger"
        );
        assert_eq!(plan.adaptation_count, 1);
    }

    #[test]
    fn stage233_plan_adapts_to_conflict_and_world_events() {
        let npc_id = Uuid::new_v4();
        let rival_id = Uuid::new_v4();
        let wp = build_work_profile_for_npc(
            npc_id,
            "Baker",
            "Пекарня Сигансины",
            GridCoord { x: 22, y: 26 },
            6,
            16,
            42,
            0.88,
        );
        let personality = Personality::new(0.80, 0.40, 0.85, 0.10, 0.85, 0.60, 0.70, 0.88);
        let identity = NpcIdentity::default();
        let needs = NpcNeeds::default();
        let mut rels = RelationshipBook::default();
        rels.record_interaction(rival_id, "Otto Keller", 40, 45, "0844-04-01T06:00:00");

        let mut plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id,
            plan_date: "0844-04-01",
            work_profile: &wp,
            personality: &personality,
            identity: &identity,
            needs: &needs,
            relationships: &rels,
            home_tile: GridCoord { x: 8, y: 9 },
            work_tile: GridCoord { x: 22, y: 26 },
            leisure_tile: GridCoord { x: 30, y: 34 },
            food_tile: GridCoord { x: 22, y: 41 },
            previous_rebuilt_count: 0,
        });
        assert!(plan
            .blocks
            .iter()
            .any(|b| b.related_npc_id == Some(rival_id)));

        // Relationship turns hostile mid-day -> SocialMeeting with rival must be cancelled
        if let Some(entry) = rels
            .entries
            .iter_mut()
            .find(|r| r.target_npc_id == rival_id)
        {
            entry.kind = RelationshipKind::Rival;
            entry.affinity = -45;
            entry.metrics.hostility = 60.0;
        }
        let rec = plan
            .adapt_to_context(PlanAdaptationInputs {
                npc_id,
                current_hour: 16,
                event: PlanEventSignal::Calm,
                work_fatigue: 20.0,
                needs: &needs,
                personality: &personality,
                emotions: &EmotionalState::default(),
                relationships: &rels,
                home_tile: GridCoord { x: 8, y: 9 },
                leisure_tile: GridCoord { x: 30, y: 34 },
                food_tile: GridCoord { x: 22, y: 41 },
            })
            .expect("hostile contact must cancel scheduled meeting");
        assert_eq!(rec.trigger, PlanAdaptationTrigger::EmotionalDistress);
        assert!(plan
            .blocks
            .iter()
            .all(|b| b.related_npc_id != Some(rival_id)));

        // Gate alarm escalates even within the same hour for cautious NPC
        let alarm_rec = plan
            .adapt_to_context(PlanAdaptationInputs {
                npc_id,
                current_hour: 16,
                event: PlanEventSignal::GateAlarm,
                work_fatigue: 20.0,
                needs: &needs,
                personality: &personality,
                emotions: &EmotionalState::default(),
                relationships: &rels,
                home_tile: GridCoord { x: 8, y: 9 },
                leisure_tile: GridCoord { x: 30, y: 34 },
                food_tile: GridCoord { x: 22, y: 41 },
            })
            .expect("GateAlarm must adapt plan even after earlier distress adaptation");
        assert_eq!(alarm_rec.trigger, PlanAdaptationTrigger::GateAlarm);
        assert_eq!(plan.adaptation_count, 2);
    }

    #[test]
    fn stage233_meaningful_rest_differentiates_styles_and_rejects_nan() {
        let quiet = compute_meaningful_rest_effect(
            LeisureStyle::QuietSolitude,
            NpcActivity::Resting,
            true,
            60.0,
        );
        let social = compute_meaningful_rest_effect(
            LeisureStyle::SocialTavern,
            NpcActivity::Socializing,
            false,
            60.0,
        );
        let walk = compute_meaningful_rest_effect(
            LeisureStyle::ScenicWalk,
            NpcActivity::Idle,
            false,
            60.0,
        );

        assert!(quiet.fatigue_recovery_multiplier > social.fatigue_recovery_multiplier);
        assert!(social.social_need_delta > quiet.social_need_delta);
        assert!(social.loneliness_delta < quiet.loneliness_delta);
        assert!(walk.contentment_delta > 0.0 && walk.stress_delta < 0.0);

        let nan_eff = compute_meaningful_rest_effect(
            LeisureStyle::QuietSolitude,
            NpcActivity::Resting,
            true,
            f32::NAN,
        );
        assert_eq!(nan_eff.fatigue_recovery_multiplier, 1.0);
        assert_eq!(nan_eff.rest_need_delta, 0.0);
    }
}
