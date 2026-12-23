use uuid::Uuid;

use crate::domain::daily_life::{
    build_daily_plan_for_npc, build_work_profile_for_npc, DailyPlanInputs,
};
use crate::domain::identity::{
    AutobiographyCategory, FamilyBackground, NpcAutobiography, NpcIdentity, SocialStanding,
};
use crate::domain::map::WorldMap;
use crate::domain::memory::{MemoryCategory, MemoryLayer, NpcMemory};
use crate::domain::needs::NpcNeeds;
use crate::domain::npc::{
    NpcActivity, NpcAgent, NpcDirtyFlags, NpcGender, NpcState, SimulationTier,
};
use crate::domain::personality::{
    DevelopmentAccumulator, EmotionalState, Personality, PsychologicalProfile,
};
use crate::domain::player::GridCoord;
use crate::domain::relationships::RelationshipBook;
use crate::domain::schedule::ScheduleSlot;

/// Lightweight, deterministic SplitMix64 PRNG for reproducible NPC generation.
#[derive(Debug, Clone)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % slice.len();
        &slice[idx]
    }
}

pub struct CanonicalDeepProfile {
    pub identity: NpcIdentity,
    /// (shyness, honesty, patience, ambition, empathy)
    pub extra_traits: (f32, f32, f32, f32, f32),
    pub psych: PsychologicalProfile,
    pub emotions: EmotionalState,
    pub initial_semantic: &'static str,
    pub initial_procedural: &'static str,
    pub initial_episodic: &'static str,
    pub initial_episodic_impact: f32,
}

/// Applies the canonical Stage 2.1 deep profile (identity, deep traits, psychological profile,
/// emotional baseline, initial multi-layer memories, and initial autobiography milestones)
/// to an existing Shiganshina resident while preserving Stage 1/2.0 names, roles, schedules,
/// and relationships.
pub fn apply_canonical_stage21_profile(agent: &mut NpcAgent, seed_memories_and_bio: bool) {
    let profile = canonical_profile_for_name(&agent.state.name, agent.state.age);

    // Enrich stable traits with Stage 2.1 dimensions (preserving existing 8 Stage 2.0 values)
    let (shyness, honesty, patience, ambition, empathy) = profile.extra_traits;
    agent.state.personality.shyness = shyness;
    agent.state.personality.honesty = honesty;
    agent.state.personality.patience = patience;
    agent.state.personality.ambition = ambition;
    agent.state.personality.empathy = empathy;

    if agent.state.identity.is_uninitialized() {
        agent.state.identity = profile.identity;
    }
    agent.state.psychological_profile = profile.psych;
    agent.state.emotional_state = profile.emotions;

    if seed_memories_and_bio {
        let birth_year = 844u16.saturating_sub(agent.state.age as u16);
        let youth_time = format!("{:04}-06-15T10:00:00", birth_year + 10);
        let career_time = format!("{:04}-09-01T08:00:00", birth_year + 17);

        if agent.memory.long_term.is_empty() {
            for res in [
                agent.memory.record_rich(
                    &youth_time,
                    MemoryLayer::Episodic,
                    MemoryCategory::HappyEvent,
                    profile.initial_episodic,
                    None,
                    0.78,
                    profile.initial_episodic_impact,
                    vec!["childhood".to_string(), "identity".to_string()],
                    Some(agent.state.identity.birthplace.clone()),
                ),
                agent.memory.record_rich(
                    &career_time,
                    MemoryLayer::Semantic,
                    MemoryCategory::Knowledge,
                    profile.initial_semantic,
                    None,
                    0.76,
                    0.15,
                    vec!["knowledge".to_string(), "shiganshina".to_string()],
                    Some(agent.state.workplace_name.clone()),
                ),
                agent.memory.record_rich(
                    &career_time,
                    MemoryLayer::Procedural,
                    MemoryCategory::HabitSkill,
                    profile.initial_procedural,
                    None,
                    0.74,
                    0.20,
                    vec!["skill".to_string(), "work".to_string()],
                    Some(agent.state.workplace_name.clone()),
                ),
            ] {
                if let Err(err) = res {
                    tracing::warn!(
                        npc_id = %agent.state.id,
                        error = %err,
                        "Initial NPC memory seed hit overflow backpressure"
                    );
                }
            }
        }

        if agent.autobiography.entries.is_empty() {
            agent.autobiography.record_milestone(
                format!("{}T06:00:00", agent.state.identity.birth_date),
                AutobiographyCategory::Birth,
                format!("Рождение в районе {}", agent.state.identity.birthplace),
                agent.state.identity.family_origin_summary.clone(),
                None,
                0.95,
            );
            if let Some(child_mem) = agent.state.identity.childhood_memories.first().cloned() {
                agent.autobiography.record_milestone(
                    &youth_time,
                    AutobiographyCategory::Childhood,
                    "Детство у Стены Мария",
                    child_mem,
                    None,
                    0.82,
                );
            }
            agent.autobiography.record_milestone(
                format!("{:04}-05-10T09:00:00", birth_year + 14),
                AutobiographyCategory::Education,
                "Обучение и становление",
                agent.state.identity.education.clone(),
                None,
                0.78,
            );
            agent.autobiography.record_milestone(
                &career_time,
                AutobiographyCategory::Career,
                format!("Начало пути: {}", agent.state.workplace_name),
                agent.state.identity.life_experience.clone(),
                None,
                0.85,
            );
        }
    }
}

pub fn canonical_profile_for_name(name: &str, age: u8) -> CanonicalDeepProfile {
    let birth_year = 844u16.saturating_sub(age as u16);
    match name {
        "Lukas Meyer" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-03-14", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::ArtisanGuild,
                family_origin_summary: "Сын потомственного пекаря, выросший у каменной печи в северо-западном квартале.".into(),
                childhood_memories: vec![
                    "Отец учил его определять жар печи ладонью ещё в семь лет.".into(),
                    "В голодную зиму 814 года семья делилась хлебом с соседями.".into(),
                ],
                education: "Подмастерье в гильдии пекарей Сигансины".into(),
                life_experience: "Более двадцати лет кормит район и хранит семейную закваску.".into(),
                social_standing: SocialStanding::Artisan,
                habits: vec!["Встаёт до рассвета".into(), "Приветствует прохожих у пекарни".into()],
                preferences: vec!["Запах ржаной корки".into(), "Тёплая беседа за кружкой сидра".into()],
                beliefs: vec!["Честный труд и помощь соседям держат город крепче камня".into()],
                personal_goals: vec!["Передать ремесло достойному ученику".into()],
                life_ambitions: vec!["Сделать пекарню Мейеров лучшей во всём округе Стены Мария".into()],
            },
            extra_traits: (0.20, 0.90, 0.82, 0.56, 0.86),
            psych: PsychologicalProfile::new(0.76, 0.74, 0.82, 0.36, 0.52, 0.78, 0.58, 0.34),
            emotions: EmotionalState { joy: 0.48, sadness: 0.05, fear: 0.05, anger: 0.04, anxiety: 0.10, stress: 0.12, loneliness: 0.08, contentment: 0.72 },
            initial_semantic: "Знает всех поставщиков зерна с южных ферм и расписание караванов.",
            initial_procedural: "Мастерски замешивает ржаное тесто и контролирует тягу каменной печи.",
            initial_episodic: "Пережил суровую зиму детства, когда тёплый хлеб спас соседскую семью.",
            initial_episodic_impact: 0.65,
        },
        "Hannah Weber" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-06-21", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Poor,
                family_origin_summary: "Выросла в многодетной бедной семье подёнщиков у северной улицы.".into(),
                childhood_memories: vec![
                    "Считала каждую медную монету, чтобы купить муку к празднику.".into(),
                    "Лукас Мейер взял её в пекарню, когда ей исполнилось пятнадцать.".into(),
                ],
                education: "Приходская школа и обучение у пекаря Мейера".into(),
                life_experience: "Привыкла много работать с юности и беречь каждый грош.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Откладывает часть заработка".into(), "Улыбается постоянным покупателям".into()],
                preferences: vec!["Сладкая выпечка с корицей".into(), "Прогулки по рынку".into()],
                beliefs: vec!["Упорство и доброта помогут вырваться из нужды".into()],
                personal_goals: vec!["Накопить на собственную маленькую печь".into()],
                life_ambitions: vec!["Открыть первую кондитерскую лавку на площади Сигансины".into()],
            },
            extra_traits: (0.28, 0.84, 0.76, 0.78, 0.88),
            psych: PsychologicalProfile::new(0.62, 0.58, 0.66, 0.42, 0.68, 0.82, 0.48, 0.56),
            emotions: EmotionalState { joy: 0.52, sadness: 0.08, fear: 0.10, anger: 0.04, anxiety: 0.18, stress: 0.16, loneliness: 0.12, contentment: 0.60 },
            initial_semantic: "Знает вкусы почти каждого жителя северного и центрального кварталов.",
            initial_procedural: "Быстро формует сдобные булки и ведёт точный учёт дневной выручки.",
            initial_episodic: "Получила первую благодарность от Лукаса и поняла, что нашла своё призвание.",
            initial_episodic_impact: 0.72,
        },
        "Otto Keller" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-11-03", birth_year),
                birthplace: "Окраины Стены Мария".into(),
                family_background: FamilyBackground::Poor,
                family_origin_summary: "Сын сельского кузнеца, рано оставшийся без отца и пробившийся своим трудом.".into(),
                childhood_memories: vec![
                    "Тяжёлая работа у горна с двенадцати лет закалила его характер.".into(),
                    "Однажды торговец обманул его с оплатой за партию скоб.".into(),
                ],
                education: "Самоучка и бывший подмастерье кузнечного цеха".into(),
                life_experience: "Прошёл через нужду и недоверие, построив лучшую кузницу восточного квартала.".into(),
                social_standing: SocialStanding::Artisan,
                habits: vec!["Проверяет замки и засовы перед сном".into(), "Молча пьёт эль в таверне".into()],
                preferences: vec!["Тишина после работы".into(), "Крепкая сталь и честное слово".into()],
                beliefs: vec!["Надеяться можно только на собственные руки и осторожность".into()],
                personal_goals: vec!["Выковать новые усиленные петли для ворот Сигансины".into()],
                life_ambitions: vec!["Получить постоянный контракт на снабжение Гарнизона".into()],
            },
            extra_traits: (0.52, 0.86, 0.44, 0.60, 0.42),
            psych: PsychologicalProfile::new(0.78, 0.82, 0.72, 0.64, 0.44, 0.34, 0.88, 0.48),
            emotions: EmotionalState { joy: 0.24, sadness: 0.10, fear: 0.06, anger: 0.16, anxiety: 0.14, stress: 0.20, loneliness: 0.26, contentment: 0.56 },
            initial_semantic: "Разбирается в марках железа и знает слабые места городских затворов.",
            initial_procedural: "Закаливает клинки и подковы по цвету каления без измерительных приборов.",
            initial_episodic: "Пережил обман с оплатой в молодости, после чего стал осторожен с чужаками.",
            initial_episodic_impact: -0.62,
        },
        "Marta Braun" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-09-18", birth_year),
                birthplace: "Трост".into(),
                family_background: FamilyBackground::ArtisanGuild,
                family_origin_summary: "Дочь травницы и переплётчика, переехавшая в Сигансину ради своей аптеки.".into(),
                childhood_memories: vec![
                    "Собирала с матерью ромашку и шалфей на рассветных лугах.".into(),
                    "Помогала лечить раненых во время осенней лихорадки.".into(),
                ],
                education: "Аптекарское ученичество в районе Трост".into(),
                life_experience: "Годами спасает жителей от лихорадки и травм, тесно работает с доктором Циммерманом.".into(),
                social_standing: SocialStanding::Artisan,
                habits: vec!["Записывает рецепты настоек в тетрадь".into(), "Пьёт травяной отвар по вечерам".into()],
                preferences: vec!["Порядок на полках".into(), "Спокойные разговоры о науке".into()],
                beliefs: vec!["Знание и милосердие способны облегчить любую боль".into()],
                personal_goals: vec!["Создать запас зимних настоек для всего района".into()],
                life_ambitions: vec!["Написать полный травник земель Стены Мария".into()],
            },
            extra_traits: (0.34, 0.92, 0.88, 0.58, 0.94),
            psych: PsychologicalProfile::new(0.74, 0.72, 0.86, 0.40, 0.46, 0.66, 0.68, 0.36),
            emotions: EmotionalState { joy: 0.40, sadness: 0.08, fear: 0.06, anger: 0.03, anxiety: 0.12, stress: 0.14, loneliness: 0.14, contentment: 0.70 },
            initial_semantic: "Знает свойства десятков лекарственных растений и признаки лихорадки.",
            initial_procedural: "Точно дозирует настойки и готовит целебные мази.",
            initial_episodic: "Успешно выходила тяжело больного ребёнка, заслужив уважение всего квартала.",
            initial_episodic_impact: 0.78,
        },
        "Friedrich Wolf" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-01-29", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Prosperous,
                family_origin_summary: "Унаследовал таверну «Роза» от зажиточного дяди-виноторговца.".into(),
                childhood_memories: vec![
                    "С детства слушал байки путешественников и солдат в общем зале.".into(),
                    "Никогда не знал голода, но рано научился разбираться в людях.".into(),
                ],
                education: "Счётное дело и торговое ремесло".into(),
                life_experience: "Четверть века держит главный очаг новостей и отдыха в западном квартале.".into(),
                social_standing: SocialStanding::Merchant,
                habits: vec!["Расспрашивает гостей о новостях".into(), "Протирает стойку перед открытием".into()],
                preferences: vec!["Шумная компания".into(), "Хорошее вино и крепкие шутки".into()],
                beliefs: vec!["Людям нужно место, где можно забыть о страхе за стенами".into()],
                personal_goals: vec!["Расширить погреб таверны к осенней ярмарке".into()],
                life_ambitions: vec!["Стать самым влиятельным хозяином постоялого двора в округе".into()],
            },
            extra_traits: (0.10, 0.66, 0.64, 0.72, 0.68),
            psych: PsychologicalProfile::new(0.84, 0.86, 0.78, 0.58, 0.74, 0.84, 0.66, 0.30),
            emotions: EmotionalState { joy: 0.54, sadness: 0.04, fear: 0.05, anger: 0.08, anxiety: 0.08, stress: 0.14, loneliness: 0.05, contentment: 0.76 },
            initial_semantic: "Знает, кто кому должен, кто с кем дружит и какие слухи ходят по городу.",
            initial_procedural: "Мастерски улаживает пьяные споры и ведёт хозяйство таверны.",
            initial_episodic: "Устроил большой праздник в таверне в честь возвращения патруля.",
            initial_episodic_impact: 0.70,
        },
        "Clara Hoffmann" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-04-11", birth_year),
                birthplace: "Внутренние земли Стены Мария".into(),
                family_background: FamilyBackground::Prosperous,
                family_origin_summary: "Из обеспеченной купеческой семьи, привыкшей к порядку и статусу.".into(),
                childhood_memories: vec![
                    "Сопровождала отца на ярмарки тканей в крупных городах.".into(),
                    "Мать внушила ей, что репутация дороже любых монет.".into(),
                ],
                education: "Частные уроки грамоты, счёта и коммерции".into(),
                life_experience: "Управляет собственной лавкой тканей и ведёт дела с караванщиками.".into(),
                social_standing: SocialStanding::Merchant,
                habits: vec!["Следит за опрятностью одежды".into(), "Ведёт подробную книгу заказов".into()],
                preferences: vec!["Тонкая шерсть и шёлк".into(), "Вежливое общество".into()],
                beliefs: vec!["Порядок, статус и честная торговля ведут к процветанию".into()],
                personal_goals: vec!["Наладить прямые поставки тонкого сукна из центра".into()],
                life_ambitions: vec!["Войти в городской совет купцов Сигансины".into()],
            },
            extra_traits: (0.24, 0.78, 0.68, 0.84, 0.58),
            psych: PsychologicalProfile::new(0.80, 0.76, 0.70, 0.38, 0.84, 0.62, 0.70, 0.62),
            emotions: EmotionalState { joy: 0.42, sadness: 0.06, fear: 0.10, anger: 0.06, anxiety: 0.16, stress: 0.18, loneliness: 0.14, contentment: 0.64 },
            initial_semantic: "Знает рыночные цены на ткани, пошлины и маршруты торговых обозов.",
            initial_procedural: "Безошибочно оценивает качество нити на ощупь и ведёт переговоры.",
            initial_episodic: "Открыла собственную лавку на площади, доказав отцу свою самостоятельность.",
            initial_episodic_impact: 0.76,
        },
        "Heinrich Vogel" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-08-07", birth_year),
                birthplace: "Фермы южнее Сигансины".into(),
                family_background: FamilyBackground::Poor,
                family_origin_summary: "Вырос в бедной крестьянской семье, где неурожай означал голодную зиму.".into(),
                childhood_memories: vec![
                    "Вставал в четыре утра, чтобы помогать собирать яблоки до жары.".into(),
                    "Пережил засуху, когда семья чуть не потеряла землю.".into(),
                ],
                education: "Сельская школа и практический опыт торговли".into(),
                life_experience: "Перебрался на рынок Сигансины, чтобы обеспечить семье стабильный доход.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Торгуется до последней монеты".into(), "Громко зазывает покупателей".into()],
                preferences: vec!["Свежий урожай".into(), "Споры о погоде и ценах".into()],
                beliefs: vec!["Кто не бережёт копейку и не осторожен, быстро окажется на улице".into()],
                personal_goals: vec!["Расширить овощной прилавок и нанять помощника".into()],
                life_ambitions: vec!["Выкупить собственный склад у рыночной площади".into()],
            },
            extra_traits: (0.18, 0.68, 0.46, 0.68, 0.52),
            psych: PsychologicalProfile::new(0.68, 0.72, 0.62, 0.48, 0.60, 0.66, 0.72, 0.54),
            emotions: EmotionalState { joy: 0.36, sadness: 0.08, fear: 0.08, anger: 0.14, anxiety: 0.18, stress: 0.22, loneliness: 0.12, contentment: 0.54 },
            initial_semantic: "Знает сезонные цены на овощи и всех окрестных фермеров.",
            initial_procedural: "Быстро взвешивает товар и хранит урожай без порчи.",
            initial_episodic: "Пережил засушливый год в юности — с тех пор всегда делает запасы.",
            initial_episodic_impact: -0.55,
        },
        "Greta Schneider" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-05-19", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Дочь мелкого лавочника, выросшая среди ароматов пряностей и сушёных трав.".into(),
                childhood_memories: vec![
                    "Любила слушать истории караванщиков о далёких землях.".into(),
                    "Помогала соседским детям собирать ягоды у канала.".into(),
                ],
                education: "Приходская школа Сигансины".into(),
                life_experience: "Унаследовала лавку пряностей и превратила её в центр дружеских бесед.".into(),
                social_standing: SocialStanding::Merchant,
                habits: vec!["Угощает знакомых ароматным чаем".into(), "Собирает свежие новости района".into()],
                preferences: vec!["Тёплое общение".into(), "Редкие пряности и травы".into()],
                beliefs: vec!["Доброе слово и помощь соседям делают мир светлее".into()],
                personal_goals: vec!["Привезти редкий шафран из внутренних округов".into()],
                life_ambitions: vec!["Сделать свою лавку любимым местом встреч всей площади".into()],
            },
            extra_traits: (0.16, 0.82, 0.78, 0.62, 0.86),
            psych: PsychologicalProfile::new(0.72, 0.70, 0.76, 0.46, 0.62, 0.86, 0.54, 0.42),
            emotions: EmotionalState { joy: 0.54, sadness: 0.05, fear: 0.08, anger: 0.04, anxiety: 0.10, stress: 0.10, loneliness: 0.08, contentment: 0.72 },
            initial_semantic: "Знает вкусы и семейные новости почти всех торговцев площади.",
            initial_procedural: "Составляет пряные смеси и безошибочно определяет свежесть специй.",
            initial_episodic: "Подружилась с Кларой и Ханной в первый год работы на площади.",
            initial_episodic_impact: 0.70,
        },
        "Stefan Richter" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-10-12", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Military,
                family_origin_summary: "Сын ветерана Гарнизона, воспитанный в строгой военной дисциплине.".into(),
                childhood_memories: vec![
                    "Отец брал его на стену и учил сохранять хладнокровие.".into(),
                    "В шестнадцать лет твёрдо решил встать на защиту родного района.".into(),
                ],
                education: "Кадетский корпус и служба в Гарнизоне Стены Мария".into(),
                life_experience: "Несёт патрульную службу у ворот и на главном проспекте Сигансины.".into(),
                social_standing: SocialStanding::Garrison,
                habits: vec!["Осматривает переулки во время ходьбы".into(), "Соблюдает строгий режим сна".into()],
                preferences: vec!["Дисциплина и порядок".into(), "Честные товарищи по службе".into()],
                beliefs: vec!["Долг и смелость стражника — щит для мирных жителей".into()],
                personal_goals: vec!["Поддерживать боеготовность караула у ворот".into()],
                life_ambitions: vec!["Дослужиться до командира гарнизонного отряда Сигансины".into()],
            },
            extra_traits: (0.30, 0.88, 0.66, 0.74, 0.58),
            psych: PsychologicalProfile::new(0.82, 0.88, 0.84, 0.82, 0.64, 0.52, 0.78, 0.34),
            emotions: EmotionalState { joy: 0.28, sadness: 0.06, fear: 0.04, anger: 0.10, anxiety: 0.12, stress: 0.18, loneliness: 0.18, contentment: 0.60 },
            initial_semantic: "Знает протоколы тревоги у ворот и порядок эвакуации кварталов.",
            initial_procedural: "Владеет строевой подготовкой, патрулированием и оценкой угроз.",
            initial_episodic: "Успокоил панику у ворот во время ложной тревоги, заслужив доверие командира.",
            initial_episodic_impact: 0.68,
        },
        "Elsa Klein" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-02-24", birth_year),
                birthplace: "Каранэс".into(),
                family_background: FamilyBackground::Military,
                family_origin_summary: "Из семьи офицера снабжения, с юности привыкшей к строгому учёту и долгу.".into(),
                childhood_memories: vec![
                    "Помогала матери проверять накладные для гарнизонных складов.".into(),
                    "Видела, к чему приводит безалаберность в снабжении.".into(),
                ],
                education: "Военно-интендантское обучение при Гарнизоне".into(),
                life_experience: "Отвечает за резервы продовольствия и масла для всего гарнизона Сигансины.".into(),
                social_standing: SocialStanding::Garrison,
                habits: vec!["Перепроверяет списки дважды".into(), "Всегда приходит вовремя".into()],
                preferences: vec!["Точность в делах".into(), "Чёткие правила".into()],
                beliefs: vec!["Порядок и ответственность защищают людей не хуже оружия".into()],
                personal_goals: vec!["Увеличить неприкосновенный запас продовольствия в казармах".into()],
                life_ambitions: vec!["Возглавить службу снабжения всего южного округа".into()],
            },
            extra_traits: (0.32, 0.94, 0.72, 0.76, 0.60),
            psych: PsychologicalProfile::new(0.78, 0.80, 0.82, 0.56, 0.66, 0.48, 0.80, 0.40),
            emotions: EmotionalState { joy: 0.30, sadness: 0.06, fear: 0.06, anger: 0.08, anxiety: 0.14, stress: 0.20, loneliness: 0.18, contentment: 0.62 },
            initial_semantic: "Знает точные запасы провизии, фонарного масла и снаряжения на складах.",
            initial_procedural: "Ведёт безошибочный учёт и организует поставки в сжатые сроки.",
            initial_episodic: "Выявила недостачу на складе и навела идеальный порядок в снабжении.",
            initial_episodic_impact: 0.66,
        },
        "Jonas Hartmann" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-07-04", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Сын ремесленника, с детства мечтавший увидеть мир за Стеной Мария.".into(),
                childhood_memories: vec![
                    "Смотрел на возвращающийся Разведкорпус с крыши отцовского дома.".into(),
                    "Поклялся не прожить всю жизнь в страхе.".into(),
                ],
                education: "Приходская школа и гарнизонная подготовка".into(),
                life_experience: "Несёт вахту у главных ворот, общаясь с патрульными и путниками.".into(),
                social_standing: SocialStanding::Garrison,
                habits: vec!["Смотрит на горизонт поверх ворот".into(), "Расспрашивает путников о дорогах".into()],
                preferences: vec!["Истории о внешнем мире".into(), "Вечерние посиделки с друзьями".into()],
                beliefs: vec!["Смелость и любопытство важнее слепого страха".into()],
                personal_goals: vec!["Стать лучшим наблюдателем на воротах".into()],
                life_ambitions: vec!["Однажды перевестись в Разведкорпус и увидеть океан".into()],
            },
            extra_traits: (0.22, 0.80, 0.58, 0.82, 0.70),
            psych: PsychologicalProfile::new(0.72, 0.78, 0.70, 0.86, 0.70, 0.64, 0.74, 0.44),
            emotions: EmotionalState { joy: 0.44, sadness: 0.06, fear: 0.05, anger: 0.06, anxiety: 0.12, stress: 0.12, loneliness: 0.12, contentment: 0.58 },
            initial_semantic: "Знает расписание смен караула и приметы всех постоянных караванщиков.",
            initial_procedural: "Умеет быстро подавать сигналы с башни и замечать движение вдалеке.",
            initial_episodic: "Впервые увидел всадников Разведкорпуса у ворот — это определило его мечту.",
            initial_episodic_impact: 0.82,
        },
        "Mina Bauer" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-12-02", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Prosperous,
                family_origin_summary: "Дочь городского архивариуса, выросшая среди книг и официальных реестров.".into(),
                childhood_memories: vec![
                    "Проводила вечера в библиотеке ратуши, переписывая карты.".into(),
                    "Привыкла к тишине и уважительному обращению.".into(),
                ],
                education: "Окружная школа делопроизводства".into(),
                life_experience: "Ведёт все акты, патенты и перепись населения Сигансины.".into(),
                social_standing: SocialStanding::Notable,
                habits: vec!["Аккуратно подшивает бумаги".into(), "Гуляет по площади в обеденный перерыв".into()],
                preferences: vec!["Тишина, порядок и каллиграфия".into(), "Вежливые собеседники".into()],
                beliefs: vec!["Закон, порядок и честный учёт защищают каждого гражданина".into()],
                personal_goals: vec!["Завершить полную перепись домов южного канала".into()],
                life_ambitions: vec!["Стать главным секретарём администрации района".into()],
            },
            extra_traits: (0.42, 0.94, 0.86, 0.68, 0.74),
            psych: PsychologicalProfile::new(0.74, 0.68, 0.80, 0.26, 0.64, 0.58, 0.64, 0.58),
            emotions: EmotionalState { joy: 0.36, sadness: 0.06, fear: 0.12, anger: 0.04, anxiety: 0.16, stress: 0.16, loneliness: 0.16, contentment: 0.68 },
            initial_semantic: "Знает состав всех семей района, границы участков и городские законы.",
            initial_procedural: "Безупречно ведёт архив, оформляет патенты и сверяет реестры.",
            initial_episodic: "Восстановила утерянные земельные записи после сильного ливня в ратуше.",
            initial_episodic_impact: 0.70,
        },
        "Karl Zimmermann" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-04-27", birth_year),
                birthplace: "Стохесс".into(),
                family_background: FamilyBackground::Prosperous,
                family_origin_summary: "Выпускник медицинской школы из обеспеченной семьи, выбравший службу простым людям.".into(),
                childhood_memories: vec![
                    "Видел, как врач спас его младшую сестру от пневмонии.".into(),
                    "Решил уехать из богатых районов туда, где врачей не хватает.".into(),
                ],
                education: "Медицинская академия внутренних земель".into(),
                life_experience: "Главный врач Сигансины, пользующийся безусловным уважением всех слоёв общества.".into(),
                social_standing: SocialStanding::Notable,
                habits: vec!["Обходит пожилых жителей по вечерам".into(), "Читает медицинские заметки перед сном".into()],
                preferences: vec!["Чистота и покой".into(), "Содержательные беседы".into()],
                beliefs: vec!["Жизнь каждого человека бесценна, независимо от его достатка".into()],
                personal_goals: vec!["Обучить молодого помощника основам хирургии".into()],
                life_ambitions: vec!["Построить просторную лечебницу при Сигансине".into()],
            },
            extra_traits: (0.28, 0.96, 0.92, 0.64, 0.96),
            psych: PsychologicalProfile::new(0.84, 0.84, 0.90, 0.52, 0.48, 0.66, 0.76, 0.28),
            emotions: EmotionalState { joy: 0.40, sadness: 0.08, fear: 0.04, anger: 0.03, anxiety: 0.10, stress: 0.18, loneliness: 0.12, contentment: 0.72 },
            initial_semantic: "Знает историю болезней большинства жителей и методы борьбы с эпидемиями.",
            initial_procedural: "Проводит точную диагностику, накладывает швы и подбирает лечение.",
            initial_episodic: "Остановил вспышку лихорадки в южном квартале, работая двое суток без сна.",
            initial_episodic_impact: 0.84,
        },
        "Sofie Neumann" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-09-05", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Дочь переписчика книг, выросшая в скромном, но полном книг доме.".into(),
                childhood_memories: vec![
                    "Учила соседских ребят читать прямо на ступенях крыльца.".into(),
                    "Бережно хранила свой первый учебник географии.".into(),
                ],
                education: "Учительская семинария округа Мария".into(),
                life_experience: "Преподаёт детям Сигансины чтение, счёт и историю, вдохновляя их мечтать.".into(),
                social_standing: SocialStanding::Artisan,
                habits: vec!["Носит книгу с собой на прогулки".into(), "Подбадривает застенчивых жителей".into()],
                preferences: vec!["Чтение у фонтана".into(), "Любознательные вопросы".into()],
                beliefs: vec!["Образование и доброта открывают человеку дорогу к свободе".into()],
                personal_goals: vec!["Собрать небольшую библиотеку для учеников школы".into()],
                life_ambitions: vec!["Сделать грамотность доступной каждому ребёнку Сигансины".into()],
            },
            extra_traits: (0.26, 0.92, 0.94, 0.62, 0.94),
            psych: PsychologicalProfile::new(0.70, 0.66, 0.78, 0.36, 0.54, 0.78, 0.56, 0.48),
            emotions: EmotionalState { joy: 0.50, sadness: 0.06, fear: 0.08, anger: 0.03, anxiety: 0.12, stress: 0.12, loneliness: 0.10, contentment: 0.74 },
            initial_semantic: "Знает историю строительства стен, основы арифметики и все семьи с детьми.",
            initial_procedural: "Умеет объяснять сложное простыми словами и удерживать внимание класса.",
            initial_episodic: "Её первый выпуск учеников сдал экзамен без единой ошибки.",
            initial_episodic_impact: 0.80,
        },
        "Anton Kruger" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-01-16", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::ArtisanGuild,
                family_origin_summary: "Сын плотника, выросший у южного канала среди запаха сосновых стружек.".into(),
                childhood_memories: vec![
                    "Построил свою первую деревянную лодку вместе с отцом в четырнадцать лет.".into(),
                    "Предпочитал тишину мастерской шумным детским играм.".into(),
                ],
                education: "Ученик столярного и плотницкого дела".into(),
                life_experience: "Чинит дома, мосты и лодки Сигансины, предпочитая уединённую работу.".into(),
                social_standing: SocialStanding::Artisan,
                habits: vec!["Гуляет вечером вдоль канала".into(), "Точит стамески перед началом смены".into()],
                preferences: vec!["Тишина и покой у воды".into(), "Надёжная древесина".into()],
                beliefs: vec!["Хорошая работа говорит сама за себя, лишние слова ни к чему".into()],
                personal_goals: vec!["Укрепить деревянные опоры восточного моста".into()],
                life_ambitions: vec!["Построить собственную просторную судоверфь на канале".into()],
            },
            extra_traits: (0.58, 0.88, 0.84, 0.48, 0.66),
            psych: PsychologicalProfile::new(0.70, 0.72, 0.84, 0.46, 0.32, 0.38, 0.86, 0.36),
            emotions: EmotionalState { joy: 0.34, sadness: 0.08, fear: 0.06, anger: 0.06, anxiety: 0.10, stress: 0.12, loneliness: 0.20, contentment: 0.68 },
            initial_semantic: "Знает устройство всех деревянных мостов и крыш в районе Сигансина.",
            initial_procedural: "Подгоняет балки без зазоров и чинит протечки лодок за считанные часы.",
            initial_episodic: "Завершил ремонт моста до весеннего паводка, уберегши южный квартал.",
            initial_episodic_impact: 0.72,
        },
        "Lina Schulz" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-05-30", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Выросла в уютном домике у канала, где бабушка разводила цветы.".into(),
                childhood_memories: vec![
                    "Плела венки из полевых цветов и дарила их прохожим.".into(),
                    "Боялась грозы и всегда пряталась в доме во время непогоды.".into(),
                ],
                education: "Приходская школа и садоводство".into(),
                life_experience: "Украшает площадь букетами и приносит радость соседям.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Поливает клумбы на рассвете".into(), "Дарит цветок грустным прохожим".into()],
                preferences: vec!["Солнечные дни".into(), "Дружеские прогулки по площади".into()],
                beliefs: vec!["Красота и доброта помогают людям не терять надежду".into()],
                personal_goals: vec!["Вырастить редкие белые лилии к летнему празднику".into()],
                life_ambitions: vec!["Открыть оранжерею на берегу канала Сигансины".into()],
            },
            extra_traits: (0.24, 0.86, 0.82, 0.50, 0.92),
            psych: PsychologicalProfile::new(0.64, 0.58, 0.62, 0.24, 0.58, 0.88, 0.40, 0.62),
            emotions: EmotionalState { joy: 0.62, sadness: 0.05, fear: 0.12, anger: 0.03, anxiety: 0.14, stress: 0.08, loneliness: 0.08, contentment: 0.76 },
            initial_semantic: "Знает, какие цветы любят жители района и когда цветут луговые травы.",
            initial_procedural: "Составляет долговечные букеты и ухаживает за нежными саженцами.",
            initial_episodic: "Украсила всю площадь к весенней ярмарке и получила похвалу от жителей.",
            initial_episodic_impact: 0.78,
        },
        "Felix Wagner" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-08-22", birth_year),
                birthplace: "Южный канал Сигансины".into(),
                family_background: FamilyBackground::Poor,
                family_origin_summary: "Сын грузчика с пристани, с детства привыкший к тяжёлой работе на воде.".into(),
                childhood_memories: vec![
                    "Научился плавать раньше, чем читать.".into(),
                    "Помогал отцу разгружать баржи в дождь и холод.".into(),
                ],
                education: "Практическое речное дело".into(),
                life_experience: "Возит муку и дрова по каналу, знает каждый изгиб течения и всех завсегдатаев таверны.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Проверяет ветер по утрам".into(), "Заходит в таверну «Роза» после смены".into()],
                preferences: vec!["Открытая вода".into(), "Простая сытная еда и весёлая компания".into()],
                beliefs: vec!["Держись своих товарищей и не пасуй перед бурей".into()],
                personal_goals: vec!["Накопить на новую крепкую баржу".into()],
                life_ambitions: vec!["Собрать небольшую артель лодочников на канале".into()],
            },
            extra_traits: (0.20, 0.74, 0.58, 0.58, 0.66),
            psych: PsychologicalProfile::new(0.72, 0.76, 0.74, 0.70, 0.52, 0.72, 0.72, 0.38),
            emotions: EmotionalState { joy: 0.42, sadness: 0.06, fear: 0.06, anger: 0.10, anxiety: 0.12, stress: 0.16, loneliness: 0.12, contentment: 0.62 },
            initial_semantic: "Знает глубину канала, расписание поставок муки и погоду на день вперёд.",
            initial_procedural: "Уверенно управляет гружёной баржой даже при сильном встречном ветре.",
            initial_episodic: "Вытащил соскользнувшего мальчишку из канала, заслужив прозвище «надёжный Феликс».",
            initial_episodic_impact: 0.74,
        },
        "Nora Becker" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-03-08", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Выросла в семье почтового служащего у восточного моста.".into(),
                childhood_memories: vec![
                    "Обожала бегать наперегонки по переулкам Сигансины.".into(),
                    "Всегда первой узнавала о прибытии гонцов из центра.".into(),
                ],
                education: "Приходская школа Сигансины".into(),
                life_experience: "Самый быстрый курьер района, связывающий ратушу, казармы и торговцев.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Ходит быстрым шагом".into(), "Запоминает каждую новую вывеску".into()],
                preferences: vec!["Движение и свежие новости".into(), "Свобода дорог".into()],
                beliefs: vec!["Смелость и быстрота спасают в трудную минуту".into()],
                personal_goals: vec!["Доставлять срочные депеши быстрее конных гонцов в городе".into()],
                life_ambitions: vec!["Стать главным курьером между Сигансиной и Тростом".into()],
            },
            extra_traits: (0.14, 0.78, 0.52, 0.80, 0.72),
            psych: PsychologicalProfile::new(0.76, 0.80, 0.72, 0.80, 0.72, 0.74, 0.78, 0.40),
            emotions: EmotionalState { joy: 0.54, sadness: 0.04, fear: 0.06, anger: 0.06, anxiety: 0.10, stress: 0.12, loneliness: 0.08, contentment: 0.66 },
            initial_semantic: "Знает кратчайшие тропы через каждый двор и переулок Сигансины.",
            initial_procedural: "Быстро ориентируется в городе и безошибочно доставляет срочную почту.",
            initial_episodic: "Доставила срочное письмо врача в ливень, успев вовремя помочь больному.",
            initial_episodic_impact: 0.76,
        },
        "Emil Frank" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-11-19", birth_year),
                birthplace: "Сигансина".into(),
                family_background: FamilyBackground::Modest,
                family_origin_summary: "Старожил юго-восточного квартала, переживший полвека мирной и тревожной жизни у стены.".into(),
                childhood_memories: vec![
                    "Помнит, как впервые зажгли медные фонари на новом проспекте.".into(),
                    "Потерял старшего брата во время далёкой экспедиции за стеной.".into(),
                ],
                education: "Городская школа и служба фонарщиком".into(),
                life_experience: "Каждый вечер зажигает свет на улицах и мостах, наблюдая за жизнью города.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Чистит стекло фонаря перед закатом".into(), "Останавливается на мосту послушать воду".into()],
                preferences: vec!["Сумерки и тихий свет фонарей".into(), "Неспешные размышления".into()],
                beliefs: vec!["Даже маленький огонёк в темноте бережёт покой целого квартала".into()],
                personal_goals: vec!["Не пропустить ни одного фонаря на вечернем обходе".into()],
                life_ambitions: vec!["Передать карту вечерних маршрутов надёжному преемнику".into()],
            },
            extra_traits: (0.54, 0.90, 0.92, 0.34, 0.80),
            psych: PsychologicalProfile::new(0.72, 0.70, 0.88, 0.44, 0.30, 0.46, 0.82, 0.30),
            emotions: EmotionalState { joy: 0.32, sadness: 0.14, fear: 0.06, anger: 0.03, anxiety: 0.10, stress: 0.10, loneliness: 0.24, contentment: 0.68 },
            initial_semantic: "Знает ночные привычки района и расположение каждого фонарного столба.",
            initial_procedural: "Быстро заправляет фитили и обходит район по выверенному маршруту.",
            initial_episodic: "Потерял старшего брата много лет назад, поэтому особенно ценит тишину и свет.",
            initial_episodic_impact: -0.68,
        },
        "Tessa Albrecht" => CanonicalDeepProfile {
            identity: NpcIdentity {
                birth_date: format!("{:04}-06-09", birth_year),
                birthplace: "Южные луга у канала".into(),
                family_background: FamilyBackground::Poor,
                family_origin_summary: "Выросла на самой окраине в бедной семье сборщиков трав и лесных ягод.".into(),
                childhood_memories: vec![
                    "Проводила целые дни на лугах, изучая растения по запаху.".into(),
                    "Сверстники дразнили её за замкнутость, но Марта Браун поверила в её дар.".into(),
                ],
                education: "Народное травничество и наставления аптекаря Браун".into(),
                life_experience: "Собирает редкие травы и снабжает аптеку Сигансины, избегая лишней суеты.".into(),
                social_standing: SocialStanding::WorkingClass,
                habits: vec!["Сушит пучки полыни под крышей".into(), "Избегает шумных толп".into()],
                preferences: vec!["Уединение на природе".into(), "Искренние тихие разговоры".into()],
                beliefs: vec!["Природа честнее людей, но настоящая дружба стоит доверия".into()],
                personal_goals: vec!["Найти новые заросли целебного зверобоя у южной окраины".into()],
                life_ambitions: vec!["Стать полноправным партнёром в аптеке Сигансины".into()],
            },
            extra_traits: (0.62, 0.90, 0.86, 0.52, 0.86),
            psych: PsychologicalProfile::new(0.62, 0.60, 0.76, 0.46, 0.36, 0.48, 0.80, 0.56),
            emotions: EmotionalState { joy: 0.38, sadness: 0.10, fear: 0.08, anger: 0.04, anxiety: 0.14, stress: 0.12, loneliness: 0.22, contentment: 0.66 },
            initial_semantic: "Знает места произрастания всех целебных трав в окрестностях Сигансины.",
            initial_procedural: "Собирает и сушит травы так, чтобы они сохраняли целебную силу всю зиму.",
            initial_episodic: "Марта Браун впервые оценила её сборы и помогла поверить в себя.",
            initial_episodic_impact: 0.74,
        },
        _ => {
            let mut rng = SeededRng::new(name.bytes().fold(0x517cc1b727220a95u64, |acc, b| {
                acc.wrapping_mul(31).wrapping_add(b as u64)
            }));
            generate_profile_from_rng(&mut rng, age)
        }
    }
}

fn generate_profile_from_rng(rng: &mut SeededRng, age: u8) -> CanonicalDeepProfile {
    let birth_year = 844u16.saturating_sub(age as u16);
    let month = (rng.next_u64() % 12) + 1;
    let day = (rng.next_u64() % 28) + 1;

    let backgrounds = [
        (
            FamilyBackground::Poor,
            SocialStanding::WorkingClass,
            "Вырос в бедной рабочей семье у окраин Сигансины.",
            "Рано узнал цену каждому медному грошу и бережёт запасы.",
            "Осторожность и труд спасают в трудные годы.",
        ),
        (
            FamilyBackground::Modest,
            SocialStanding::WorkingClass,
            "Скромная семья жителей района у подножия Стены Мария.",
            "Помогал родителям по хозяйству с ранних лет.",
            "Помощь соседям и честность держат общину вместе.",
        ),
        (
            FamilyBackground::ArtisanGuild,
            SocialStanding::Artisan,
            "Семья потомственных ремесленников западного квартала.",
            "С детства осваивал инструменты в семейной мастерской.",
            "Мастерство и терпение приносят уважение.",
        ),
        (
            FamilyBackground::Prosperous,
            SocialStanding::Merchant,
            "Обеспеченная торговая семья с хорошими связями в округе.",
            "Сопровождал родителей на ярмарках и учился вести дела.",
            "Репутация и амбиции открывают двери к успеху.",
        ),
        (
            FamilyBackground::Military,
            SocialStanding::Garrison,
            "Семья служилых людей, связанных с Гарнизоном Стены Мария.",
            "Воспитывался в дисциплине и уважении к воинскому долгу.",
            "Долг и смелость важнее личного комфорта.",
        ),
    ];
    let (bg, standing, origin, child, belief) = *rng.choose(&backgrounds);

    let birthplaces = [
        "Сигансина",
        "Окраины Стены Мария",
        "Трост",
        "Южные фермы",
        "Каранэс",
    ];
    let habits_pool = [
        "Просыпается на рассвете",
        "Делает записи в блокнот",
        "Вечером прогуливается у канала",
        "Приветствует соседей на площади",
        "Проверяет запасы перед сном",
    ];
    let prefs_pool = [
        "Свежий хлеб и тёплый чай",
        "Спокойная работа без суеты",
        "Шумные разговоры в таверне",
        "Чтение у фонтана",
        "Порядок и пунктуальность",
    ];
    let goals_pool = [
        "Укрепить своё положение в районе",
        "Найти надёжных друзей среди соседей",
        "Накопить на собственную лавку",
        "Добиться уважения мастеров Сигансины",
    ];

    let shyness = rng.range_f32(0.12, 0.85);
    let honesty = rng.range_f32(0.40, 0.95);
    let patience = rng.range_f32(0.25, 0.92);
    let ambition = rng.range_f32(0.20, 0.92);
    let empathy = rng.range_f32(0.30, 0.94);

    let psych = PsychologicalProfile::new(
        rng.range_f32(0.35, 0.90),
        rng.range_f32(0.30, 0.90),
        rng.range_f32(0.35, 0.92),
        rng.range_f32(0.18, 0.88),
        rng.range_f32(0.25, 0.88),
        rng.range_f32(0.30, 0.90),
        rng.range_f32(0.30, 0.90),
        rng.range_f32(0.22, 0.80),
    );

    CanonicalDeepProfile {
        identity: NpcIdentity {
            birth_date: format!("{:04}-{:02}-{:02}", birth_year, month, day),
            birthplace: (*rng.choose(&birthplaces)).to_string(),
            family_background: bg,
            family_origin_summary: origin.to_string(),
            childhood_memories: vec![child.to_string()],
            education: "Приходская школа и ремесленное ученичество".to_string(),
            life_experience: "Самостоятельная жизнь и работа в районе Сигансина.".to_string(),
            social_standing: standing,
            habits: vec![(*rng.choose(&habits_pool)).to_string()],
            preferences: vec![(*rng.choose(&prefs_pool)).to_string()],
            beliefs: vec![belief.to_string()],
            personal_goals: vec![(*rng.choose(&goals_pool)).to_string()],
            life_ambitions: vec![
                "Построить достойную и безопасную жизнь за Стеной Мария".to_string()
            ],
        },
        extra_traits: (shyness, honesty, patience, ambition, empathy),
        psych,
        emotions: EmotionalState::default(),
        initial_semantic: "Хорошо ориентируется в кварталах и правилах жизни Сигансины.",
        initial_procedural: "Уверенно владеет навыками своего повседневного ремесла.",
        initial_episodic: "Пережил памятное событие юности, укрепившее его взгляды на жизнь.",
        initial_episodic_impact: if bg == FamilyBackground::Poor {
            -0.35
        } else {
            0.45
        },
    }
}

/// Deterministic seeded generator for creating distinct new NPCs beyond the 20 canonical residents
/// (used for future expansion and reproducible 100 / 500 / 1000 NPC scaling tests).
pub fn generate_seeded_npc(seed: u64, index: usize, map: &WorldMap) -> NpcAgent {
    let mut rng = SeededRng::new(seed ^ ((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));

    const MALE_FIRST: &[&str] = &[
        "Johann", "Dieter", "Martin", "Klara", "Werner", "Bruno", "Tobias", "Gustav", "Paul",
        "Leon",
    ];
    const FEMALE_FIRST: &[&str] = &[
        "Anna", "Freya", "Ingrid", "Helga", "Lotte", "Klara", "Berta", "Eva", "Paula", "Miriam",
    ];
    const LAST_NAMES: &[&str] = &[
        "Berger", "Voss", "Krause", "Lehmann", "Kuhn", "Brandt", "Seidel", "Pohl", "Busch",
        "Winter", "Graf", "Lorenz",
    ];
    const ROLES: &[(&str, &str)] = &[
        ("Merchant", "Лавка на площади"),
        ("Carpenter", "Столярный двор"),
        ("Mason", "Каменотёсная мастерская"),
        ("Garrison Guard", "Пост у стены"),
        ("Weaver", "Ткацкая мастерская"),
        ("Fisherman", "Пристань канала"),
        ("Baker", "Хлебная лавка"),
        ("Herbalist", "Травяной двор"),
    ];

    let gender = if rng.next_u64().is_multiple_of(2) {
        NpcGender::Male
    } else {
        NpcGender::Female
    };
    let first = match gender {
        NpcGender::Male => *rng.choose(MALE_FIRST),
        NpcGender::Female => *rng.choose(FEMALE_FIRST),
    };
    let last = *rng.choose(LAST_NAMES);
    let full_name = format!("{first} {last}");
    let age = (19 + (rng.next_u64() % 40)) as u8;
    let (role, workplace) = *rng.choose(ROLES);

    let profile = generate_profile_from_rng(&mut rng, age);
    let (shyness, honesty, patience, ambition, empathy) = profile.extra_traits;
    let personality = Personality::new_deep(
        rng.range_f32(0.15, 0.95),
        rng.range_f32(0.15, 0.95),
        rng.range_f32(0.20, 0.95),
        rng.range_f32(0.05, 0.70),
        rng.range_f32(0.30, 0.96),
        rng.range_f32(0.20, 0.95),
        rng.range_f32(0.15, 0.90),
        rng.range_f32(0.35, 0.96),
        shyness,
        honesty,
        patience,
        ambition,
        empathy,
    );

    let w = map.width.max(16);
    let h = map.height.max(16);
    let home = map.nearest_walkable(GridCoord {
        x: 6 + (rng.next_u64() as u32 % (w - 12)),
        y: 6 + (rng.next_u64() as u32 % (h - 12)),
    });
    let work = map.nearest_walkable(GridCoord {
        x: 10 + (rng.next_u64() as u32 % (w - 20)),
        y: 10 + (rng.next_u64() as u32 % (h - 20)),
    });
    let leisure = map.nearest_walkable(GridCoord { x: w / 2, y: h / 2 });
    let food = map.nearest_walkable(GridCoord {
        x: (w / 2).saturating_sub(4),
        y: h / 2,
    });

    let schedule = vec![
        ScheduleSlot {
            start_hour: 7,
            end_hour: 16,
            target: work,
            activity: NpcActivity::Working,
            label: format!("Работа: {workplace}"),
        },
        ScheduleSlot {
            start_hour: 16,
            end_hour: 21,
            target: leisure,
            activity: NpcActivity::Idle,
            label: "Свободное время и прогулка".to_string(),
        },
        ScheduleSlot {
            start_hour: 21,
            end_hour: 7,
            target: home,
            activity: NpcActivity::Resting,
            label: "Отдых дома".to_string(),
        },
    ];

    let mut memory = NpcMemory::default();
    for res in [
        memory.record_rich(
            "0840-05-01T09:00:00",
            MemoryLayer::Semantic,
            MemoryCategory::Knowledge,
            profile.initial_semantic,
            None,
            0.74,
            0.15,
            vec!["knowledge".into(), "shiganshina".into()],
            Some(workplace.into()),
        ),
        memory.record_rich(
            "0841-09-01T08:00:00",
            MemoryLayer::Procedural,
            MemoryCategory::HabitSkill,
            profile.initial_procedural,
            None,
            0.72,
            0.20,
            vec!["skill".into(), "work".into()],
            Some(workplace.into()),
        ),
    ] {
        if let Err(err) = res {
            tracing::warn!(error = %err, "Procedural NPC memory seed hit overflow backpressure");
        }
    }

    let mut autobiography = NpcAutobiography::default();
    autobiography.record_milestone(
        format!("{}T06:00:00", profile.identity.birth_date),
        AutobiographyCategory::Birth,
        format!("Рождение ({})", profile.identity.birthplace),
        profile.identity.family_origin_summary.clone(),
        None,
        0.95,
    );

    let npc_id = Uuid::from_u128(
        ((seed as u128) << 64) ^ ((index as u128).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
    );
    let work_profile = build_work_profile_for_npc(
        npc_id,
        role,
        workplace,
        work,
        7,
        16,
        age,
        personality.diligence,
    );
    let needs = NpcNeeds::default();
    let relationship_book = RelationshipBook::default();
    let daily_plan = build_daily_plan_for_npc(DailyPlanInputs {
        npc_id,
        plan_date: "0844-04-01",
        work_profile: &work_profile,
        personality: &personality,
        identity: &profile.identity,
        needs: &needs,
        relationships: &relationship_book,
        home_tile: home,
        work_tile: work,
        leisure_tile: leisure,
        food_tile: food,
        previous_rebuilt_count: 0,
    });
    let mut agent = NpcAgent {
        state: NpcState {
            id: npc_id,
            name: full_name,
            role: role.to_string(),
            position_x: home.x as f32,
            position_y: home.y as f32,
            current_activity: NpcActivity::Idle,
            destination_x: None,
            destination_y: None,
            appearance_seed: (index as u32) + 100,
            first_name: first.to_string(),
            last_name: last.to_string(),
            age,
            gender,
            biography: profile.identity.family_origin_summary.clone(),
            appearance_summary: format!("Житель Сигансины ({role}), скромная одежда XIX века"),
            home_name: format!("Дом семьи {last}"),
            workplace_name: workplace.to_string(),
            personality,
            needs: needs.clone(),
            current_goal: "Начать рабочий день в Сигансине".to_string(),
            mood: 0.3,
            recent_memories: Vec::new(),
            relationships: Vec::new(),
            schedule: schedule.clone(),
            identity: profile.identity,
            psychological_profile: profile.psych,
            emotional_state: profile.emotions,
            personality_history: Vec::new(),
            autobiography: Vec::new(),
            semantic_memories: Vec::new(),
            procedural_memories: Vec::new(),
            reputation: crate::domain::social::NpcReputationProfile::default(),
            known_information: Vec::new(),
            recent_interactions: Vec::new(),
            social_groups: Vec::new(),
            work_summary: None,
            daily_plan_summary: None,
        },
        home_tile: home,
        work_tile: work,
        leisure_tile: leisure,
        food_tile: food,
        schedule,
        memory,
        relationship_book,
        autobiography,
        personality_history: Vec::new(),
        knowledge: crate::domain::social::NpcKnowledgeBase::default(),
        personal_opinions: Vec::new(),
        reputation: crate::domain::social::NpcReputationProfile::default(),
        recent_interactions: Vec::new(),
        work_profile,
        daily_plan,
        development_accumulator: DevelopmentAccumulator::default(),
        path: Vec::new(),
        wait_timer_seconds: 0.0,
        decision_cooldown_seconds: 0.0,
        social_cooldown_seconds: 0.0,
        last_consolidation_hour: None,
        last_event_memory_tag: None,
        target_activity: None,
        sim_tier: SimulationTier::Active,
        accumulated_game_minutes: 0.0,
        dirty: NpcDirtyFlags {
            position_or_activity: true,
            profile_or_needs: true,
            memories: true,
            relationships: false,
            personality_history: false,
            autobiography: true,
            social_info: false,
            reputation: true,
            work_profile: true,
            daily_plan: true,
        },
        mutation_generation: 0,
        last_broadcast_needs: needs,
    };
    agent.sync_public_views();
    agent
}
