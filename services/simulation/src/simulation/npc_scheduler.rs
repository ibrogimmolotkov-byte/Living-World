use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::daily_life::{
    build_daily_plan_for_npc, build_work_profile_for_npc, compute_meaningful_rest_effect,
    DailyPlan, DailyPlanInputs, DailyWorkProfile, LeisureStyle, PlanAdaptationInputs,
    PlanEventSignal,
};
use crate::domain::identity::{AutobiographyCategory, NpcAutobiography, NpcIdentity};
use crate::domain::map::WorldMap;
use crate::domain::memory::{MemoryCategory, MemoryLayer, NpcMemory};
use crate::domain::needs::NpcNeeds;
use crate::domain::npc::{
    NpcActivity, NpcAgent, NpcDirtyFlags, NpcGender, NpcState, SimulationTier,
};
use crate::domain::npc_generator::apply_canonical_stage21_profile;
use crate::domain::personality::{
    DevelopmentAccumulator, EmotionalState, Personality, PsychologicalProfile,
};
use crate::domain::player::{GridCoord, Position};
use crate::domain::relationships::{RelationshipBook, RelationshipKind};
use crate::domain::schedule::{active_slot, ScheduleSlot};
use crate::simulation::decision_engine::{decide_next_action, DecisionContext, WorldEventKind};
use crate::simulation::movement::{find_path, step_along_path};

struct ResidentTemplate {
    name: &'static str,
    role: &'static str,
    age: u8,
    gender: NpcGender,
    home_name: &'static str,
    workplace_name: &'static str,
    appearance_summary: &'static str,
    biography: &'static str,
    /// (sociability, bravery, kindness, aggression, responsibility, curiosity, trustfulness, diligence)
    traits: (f32, f32, f32, f32, f32, f32, f32, f32),
    home: (u32, u32),
    work: (u32, u32),
    leisure: (u32, u32),
    work_start: u8,
    work_end: u8,
    rest_start: u8,
}

/// All 20 canonical Shiganshina District residents preserved with their exact Stage 1 names & roles,
/// enriched with Stage 2.0 biographies, ages, genders, workplaces, and 8-trait personalities.
const RESIDENT_TEMPLATES: [ResidentTemplate; 20] = [
    ResidentTemplate {
        name: "Lukas Meyer",
        role: "Baker",
        age: 42,
        gender: NpcGender::Male,
        home_name: "Северо-западный дом Мейеров",
        workplace_name: "Пекарня Сигансины",
        appearance_summary: "Коренастый пекарь с русыми усами в льняном фартуке, присыпанном мукой",
        biography: "Потомственный пекарь Сигансины. Встаёт до рассвета, чтобы к открытию ворот на площади пахло свежим ржаным хлебом.",
        traits: (0.72, 0.45, 0.85, 0.12, 0.90, 0.40, 0.74, 0.92),
        home: (8, 9),
        work: (22, 26),
        leisure: (30, 34),
        work_start: 6,
        work_end: 16,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Hannah Weber",
        role: "Bakery Assistant",
        age: 23,
        gender: NpcGender::Female,
        home_name: "Дом Веберов у северной улицы",
        workplace_name: "Пекарня Сигансины",
        appearance_summary: "Светлые волосы в косе, кремовая блуза и тёмно-коричневый рабочий фартук",
        biography: "Помогает Лукасу в пекарне и разносит горячие булки постоянным покупателям на рынке. Мечтает открыть собственную кондитерскую.",
        traits: (0.84, 0.42, 0.88, 0.08, 0.76, 0.65, 0.80, 0.78),
        home: (13, 9),
        work: (23, 26),
        leisure: (34, 34),
        work_start: 7,
        work_end: 17,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Otto Keller",
        role: "Blacksmith",
        age: 48,
        gender: NpcGender::Male,
        home_name: "Усадьба кузнеца на востоке",
        workplace_name: "Кузница Келлера",
        appearance_summary: "Широкоплечий мастер с короткой седеющей бородой и кожаным фартуком",
        biography: "Куёт подковы, петли для городских ворот и инструмент для мастеров Сигансины. Суров на вид, но уважает честный труд.",
        traits: (0.36, 0.82, 0.52, 0.48, 0.88, 0.35, 0.38, 0.94),
        home: (52, 9),
        work: (40, 26),
        leisure: (22, 41),
        work_start: 7,
        work_end: 18,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Marta Braun",
        role: "Apothecary",
        age: 39,
        gender: NpcGender::Female,
        home_name: "Восточный фахверковый дом Браун",
        workplace_name: "Аптека Сигансины",
        appearance_summary: "Тёмные волосы в аккуратном пучке, шерстяная шаль и сумка со склянками",
        biography: "Готовит травяные настойки и мази для жителей и солдат Гарнизона. Внимательна к мелочам и никогда не отказывает в помощи.",
        traits: (0.58, 0.55, 0.90, 0.06, 0.92, 0.76, 0.62, 0.86),
        home: (47, 9),
        work: (40, 41),
        leisure: (33, 30),
        work_start: 8,
        work_end: 18,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Friedrich Wolf",
        role: "Tavern Keeper",
        age: 51,
        gender: NpcGender::Male,
        home_name: "Дом у таверны «Роза»",
        workplace_name: "Таверна «Роза»",
        appearance_summary: "Крупный хозяин таверны с густыми усами, жилетом и засученными рукавами",
        biography: "Знает все слухи Сигансины и держит лучшую таверну у западного квартала. Вечерами его зал полон ремесленников и стражников.",
        traits: (0.92, 0.62, 0.68, 0.32, 0.72, 0.74, 0.56, 0.78),
        home: (8, 39),
        work: (22, 41),
        leisure: (29, 32),
        work_start: 10,
        work_end: 22,
        rest_start: 23,
    },
    ResidentTemplate {
        name: "Clara Hoffmann",
        role: "Cloth Merchant",
        age: 34,
        gender: NpcGender::Female,
        home_name: "Западный купеческий дом",
        workplace_name: "Лавка тканей на площади",
        appearance_summary: "Опрятное суконное платье с вышитым воротом и каштановые волосы",
        biography: "Торгует шерстью, льном и тканями, привезёнными из внутренних районов Стены Мария. Ценит порядок и хорошую репутацию.",
        traits: (0.78, 0.40, 0.64, 0.18, 0.80, 0.58, 0.48, 0.82),
        home: (13, 39),
        work: (28, 37),
        leisure: (35, 32),
        work_start: 8,
        work_end: 17,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Heinrich Vogel",
        role: "Produce Vendor",
        age: 45,
        gender: NpcGender::Male,
        home_name: "Дом Фогеля у западной улицы",
        workplace_name: "Овощной прилавок на рынке",
        appearance_summary: "Загорелое лицо, суконная кепка и жилет поверх полотняной рубахи",
        biography: "Привозит свежие овощи и яблоки с окрестных ферм к самому открытию рынка. Громко зазывает покупателей и любит поспорить о ценах.",
        traits: (0.80, 0.52, 0.58, 0.36, 0.74, 0.45, 0.44, 0.84),
        home: (8, 22),
        work: (28, 28),
        leisure: (23, 41),
        work_start: 6,
        work_end: 15,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Greta Schneider",
        role: "Spice Merchant",
        age: 29,
        gender: NpcGender::Female,
        home_name: "Дом Шнайдер у центральной улицы",
        workplace_name: "Лавка пряностей Сигансины",
        appearance_summary: "Тёплый шерстяной корсет, длинная юбка и плетёная корзина с травами",
        biography: "Содержит лавку специй и сушёных трав на рыночной площади. Приветлива с соседями и всегда первой узнаёт новости от караванщиков.",
        traits: (0.86, 0.48, 0.84, 0.10, 0.78, 0.72, 0.70, 0.80),
        home: (13, 22),
        work: (36, 28),
        leisure: (31, 35),
        work_start: 8,
        work_end: 17,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Stefan Richter",
        role: "Garrison Guard",
        age: 31,
        gender: NpcGender::Male,
        home_name: "Офицерская квартира у казарм",
        workplace_name: "Казармы Гарнизона",
        appearance_summary: "Короткая куртка Гарнизона с эмблемой роз, высокие сапоги и строгий взгляд",
        biography: "Дисциплинированный солдат Гарнизона. Следит за порядком на проспекте от ворот Стены Мария до рыночной площади.",
        traits: (0.48, 0.92, 0.56, 0.38, 0.94, 0.52, 0.40, 0.88),
        home: (19, 22),
        work: (21, 15),
        leisure: (32, 6),
        work_start: 6,
        work_end: 18,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Elsa Klein",
        role: "Garrison Quartermaster",
        age: 36,
        gender: NpcGender::Female,
        home_name: "Дом Кляйн в восточном квартале",
        workplace_name: "Склад снабжения Гарнизона",
        appearance_summary: "Аккуратная форма интенданта Гарнизона, планшет для учёта припасов",
        biography: "Отвечает за продовольствие, фонарное масло и снаряжение гарнизона Сигансины. Строго соблюдает распорядок и не терпит халатности.",
        traits: (0.52, 0.76, 0.62, 0.28, 0.96, 0.48, 0.42, 0.92),
        home: (41, 22),
        work: (24, 15),
        leisure: (30, 32),
        work_start: 7,
        work_end: 17,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Jonas Hartmann",
        role: "Gate Watchman",
        age: 27,
        gender: NpcGender::Male,
        home_name: "Восточный дом у крепостной дороги",
        workplace_name: "Внутренние ворота Стены Мария",
        appearance_summary: "Плащ дозорного, поясной фонарь и внимательный взгляд на ворота",
        biography: "Несёт вахту у главных ворот Сигансины. Восхищается Разведкорпусом и часто расспрашивает прохожих о мире за стенами.",
        traits: (0.64, 0.88, 0.66, 0.24, 0.84, 0.86, 0.58, 0.80),
        home: (51, 22),
        work: (32, 5),
        leisure: (24, 41),
        work_start: 6,
        work_end: 16,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Mina Bauer",
        role: "Town Clerk",
        age: 33,
        gender: NpcGender::Female,
        home_name: "Дом Бауэр у восточной площади",
        workplace_name: "Ратуша Сигансины",
        appearance_summary: "Строгое тёмно-синее платье, светлый воротник и папка с бумагами",
        biography: "Ведёт городские реестры, торговые патенты и перепись жителей Сигансины. Спокойна, вежлива и исключительно пунктуальна.",
        traits: (0.60, 0.38, 0.74, 0.10, 0.94, 0.68, 0.55, 0.90),
        home: (41, 39),
        work: (41, 15),
        leisure: (34, 31),
        work_start: 8,
        work_end: 17,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Karl Zimmermann",
        role: "Physician",
        age: 44,
        gender: NpcGender::Male,
        home_name: "Клиника Циммермана",
        workplace_name: "Лечебница Сигансины",
        appearance_summary: "Круглые очки, длинный тёмный сюртук и кожаный докторский саквояж",
        biography: "Уважаемый врач района. Принимает пациентов с утра до вечера и обходит пожилых жителей, следя за здоровьем квартала.",
        traits: (0.56, 0.72, 0.92, 0.05, 0.95, 0.82, 0.64, 0.90),
        home: (12, 27),
        work: (12, 28),
        leisure: (31, 30),
        work_start: 8,
        work_end: 18,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Sofie Neumann",
        role: "Schoolteacher",
        age: 26,
        gender: NpcGender::Female,
        home_name: "Дом Нойман на востоке",
        workplace_name: "Приходская школа Сигансины",
        appearance_summary: "Длинные русые волосы, светлая блуза и книга под мышкой",
        biography: "Учит детей Сигансины грамоте, арифметике и истории человечества за стенами. Терпелива, добра и любознательна.",
        traits: (0.76, 0.46, 0.94, 0.04, 0.88, 0.84, 0.78, 0.84),
        home: (51, 39),
        work: (51, 28),
        leisure: (35, 34),
        work_start: 8,
        work_end: 15,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Anton Kruger",
        role: "Carpenter",
        age: 38,
        gender: NpcGender::Male,
        home_name: "Южный дом плотника у канала",
        workplace_name: "Столярная мастерская",
        appearance_summary: "Крепкий ремесленник в жилете, с рубанком и опилками на плечах",
        biography: "Чинит балки фахверковых домов, ставни и лодки на канале. Предпочитает тихий труд и вечерние прогулки у воды.",
        traits: (0.44, 0.66, 0.70, 0.22, 0.84, 0.50, 0.54, 0.90),
        home: (9, 55),
        work: (39, 26),
        leisure: (32, 47),
        work_start: 7,
        work_end: 17,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Lina Schulz",
        role: "Florist",
        age: 22,
        gender: NpcGender::Female,
        home_name: "Южный домик с цветами",
        workplace_name: "Цветочный прилавок площади",
        appearance_summary: "Лёгкий платок, светлый передник и букет полевых цветов в руках",
        biography: "Выращивает цветы на берегу канала и украшает ими балконы и рыночную площадь. Жизнерадостна и легко заводит друзей.",
        traits: (0.88, 0.34, 0.92, 0.05, 0.70, 0.74, 0.84, 0.72),
        home: (15, 55),
        work: (36, 37),
        leisure: (32, 33),
        work_start: 7,
        work_end: 16,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Felix Wagner",
        role: "Canal Boatman",
        age: 35,
        gender: NpcGender::Male,
        home_name: "Дом лодочника у южного берега",
        workplace_name: "Пристань канала Сигансины",
        appearance_summary: "Обветренное лицо, шерстяная шапка и поношенный суконный жилет",
        biography: "Перевозит мешки с мукой и дрова по каналу Сигансины. Хорошо знает погоду и течение, а вечером любит посидеть в таверне.",
        traits: (0.68, 0.74, 0.64, 0.30, 0.76, 0.62, 0.52, 0.82),
        home: (23, 55),
        work: (31, 47),
        leisure: (24, 41),
        work_start: 6,
        work_end: 16,
        rest_start: 21,
    },
    ResidentTemplate {
        name: "Nora Becker",
        role: "Courier",
        age: 21,
        gender: NpcGender::Female,
        home_name: "Южный квартал у восточного моста",
        workplace_name: "Почтовый пост проспекта",
        appearance_summary: "Быстрая девушка в короткой куртке и с кожаной сумкой через плечо",
        biography: "Разносит письма между ратушей, казармами и торговцами. Любопытна, смела и знает каждый переулок Сигансины.",
        traits: (0.82, 0.78, 0.72, 0.16, 0.80, 0.92, 0.66, 0.84),
        home: (39, 55),
        work: (33, 20),
        leisure: (32, 35),
        work_start: 7,
        work_end: 17,
        rest_start: 22,
    },
    ResidentTemplate {
        name: "Emil Frank",
        role: "Lantern Lighter",
        age: 54,
        gender: NpcGender::Male,
        home_name: "Юго-восточный дом фонарщика",
        workplace_name: "Фонарная служба Сигансины",
        appearance_summary: "Седые виски, длинный плащ и медный фонарь на поясе",
        biography: "На закате обходит все проспекты и мосты Сигансины, зажигая уличные фонари. Спокойный и наблюдательный хранитель ночного города.",
        traits: (0.42, 0.64, 0.76, 0.10, 0.90, 0.66, 0.52, 0.86),
        home: (49, 55),
        work: (29, 25),
        leisure: (35, 47),
        work_start: 16,
        work_end: 23,
        rest_start: 1,
    },
    ResidentTemplate {
        name: "Tessa Albrecht",
        role: "Herbalist",
        age: 30,
        gender: NpcGender::Female,
        home_name: "Усадьба травницы на окраине",
        workplace_name: "Травяной двор у аптеки",
        appearance_summary: "Тёмно-зелёная накидка, заплетенные волосы и пучки сушёной полыни",
        biography: "Собирает лекарственные травы на лугах у южного канала и поставляет их Марте в аптеку. Ценит тишину, природу и честность.",
        traits: (0.46, 0.58, 0.86, 0.08, 0.82, 0.80, 0.56, 0.82),
        home: (55, 55),
        work: (42, 41),
        leisure: (28, 32),
        work_start: 8,
        work_end: 16,
        rest_start: 21,
    },
];

fn split_name(full: &str) -> (String, String) {
    let mut parts = full.splitn(2, ' ');
    let first = parts.next().unwrap_or(full).to_string();
    let last = parts.next().unwrap_or("").to_string();
    (first, last)
}

fn build_schedule_for_template(
    tpl: &ResidentTemplate,
    home: GridCoord,
    work: GridCoord,
    leisure: GridCoord,
) -> Vec<ScheduleSlot> {
    vec![
        ScheduleSlot {
            start_hour: tpl.work_start,
            end_hour: tpl.work_end,
            target: work,
            activity: NpcActivity::Working,
            label: format!("Работа: {}", tpl.workplace_name),
        },
        ScheduleSlot {
            start_hour: tpl.work_end,
            end_hour: tpl.rest_start,
            target: leisure,
            activity: NpcActivity::Idle,
            label: "Свободное время и прогулка".to_string(),
        },
        ScheduleSlot {
            start_hour: tpl.rest_start,
            end_hour: tpl.work_start,
            target: home,
            activity: NpcActivity::Resting,
            label: format!("Отдых и сон: {}", tpl.home_name),
        },
    ]
}

fn build_initial_needs(idx: usize) -> NpcNeeds {
    // Slightly varied starting needs so residents don't act identically in lockstep
    let offset = (idx % 5) as f32 * 3.5;
    NpcNeeds {
        hunger: 76.0 + (offset * 0.8),
        thirst: 78.0 + (offset * 0.7),
        sleep: 84.0 + (offset * 0.5),
        rest: 80.0 + (offset * 0.6),
        safety: 90.0,
        social: 66.0 + offset,
        belonging: 74.0 + (offset * 0.5),
    }
}

pub fn create_initial_npcs(map: &WorldMap) -> Vec<NpcAgent> {
    let mut agents = Vec::with_capacity(RESIDENT_TEMPLATES.len());
    let scale_x = |v: u32| ((v as f32 / 64.0) * map.width as f32).round() as u32;
    let scale_y = |v: u32| ((v as f32 / 64.0) * map.height as f32).round() as u32;
    let tavern_food = crate::domain::expanded_map::resident_anchor(
        map,
        GridCoord {
            x: scale_x(22).min(map.width - 2),
            y: scale_y(41).min(map.height - 2),
        },
    );

    for (idx, tpl) in RESIDENT_TEMPLATES.iter().enumerate() {
        let home = crate::domain::expanded_map::resident_anchor(
            map,
            GridCoord {
                x: scale_x(tpl.home.0).min(map.width - 2),
                y: scale_y(tpl.home.1).min(map.height - 2),
            },
        );
        let work = crate::domain::expanded_map::resident_anchor(
            map,
            GridCoord {
                x: scale_x(tpl.work.0).min(map.width - 2),
                y: scale_y(tpl.work.1).min(map.height - 2),
            },
        );
        let leisure = crate::domain::expanded_map::resident_anchor(
            map,
            GridCoord {
                x: scale_x(tpl.leisure.0).min(map.width - 2),
                y: scale_y(tpl.leisure.1).min(map.height - 2),
            },
        );

        let schedule = build_schedule_for_template(tpl, home, work, leisure);
        let spawn = if idx % 2 == 0 { home } else { leisure };
        let (first_name, last_name) = split_name(tpl.name);
        let personality = Personality::new(
            tpl.traits.0,
            tpl.traits.1,
            tpl.traits.2,
            tpl.traits.3,
            tpl.traits.4,
            tpl.traits.5,
            tpl.traits.6,
            tpl.traits.7,
        );
        let needs = build_initial_needs(idx);
        let mut memory = NpcMemory::default();
        if let Err(err) = memory.record(
            "0844-04-01T06:00:00",
            MemoryCategory::WorldEvent,
            format!(
                "Спокойное утро в районе Сигансина. Готовность к делам ({}).",
                tpl.workplace_name
            ),
            None,
            0.70,
            0.25,
        ) {
            tracing::warn!(error = %err, "Template NPC initial memory seed hit overflow backpressure");
        }

        let npc_id = Uuid::new_v4();
        let work_profile = build_work_profile_for_npc(
            npc_id,
            tpl.role,
            tpl.workplace_name,
            work,
            tpl.work_start,
            tpl.work_end,
            tpl.age,
            personality.diligence,
        );
        let mut agent = NpcAgent {
            state: NpcState {
                id: npc_id,
                name: tpl.name.to_string(),
                role: tpl.role.to_string(),
                position_x: spawn.x as f32,
                position_y: spawn.y as f32,
                current_activity: NpcActivity::Idle,
                destination_x: None,
                destination_y: None,
                appearance_seed: (idx as u32) + 1,
                first_name,
                last_name,
                age: tpl.age,
                gender: tpl.gender,
                biography: tpl.biography.to_string(),
                appearance_summary: tpl.appearance_summary.to_string(),
                home_name: tpl.home_name.to_string(),
                workplace_name: tpl.workplace_name.to_string(),
                personality,
                needs: needs.clone(),
                current_goal: "Начать день в Сигансине".to_string(),
                mood: 0.5,
                recent_memories: Vec::new(),
                relationships: Vec::new(),
                schedule: Vec::new(),
                identity: NpcIdentity::default(),
                psychological_profile: PsychologicalProfile::default(),
                emotional_state: EmotionalState::default(),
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
            food_tile: tavern_food,
            schedule,
            memory,
            relationship_book: RelationshipBook::default(),
            autobiography: NpcAutobiography::default(),
            personality_history: Vec::new(),
            knowledge: crate::domain::social::NpcKnowledgeBase::default(),
            personal_opinions: Vec::new(),
            reputation: crate::domain::social::NpcReputationProfile::default(),
            recent_interactions: Vec::new(),
            work_profile,
            daily_plan: DailyPlan::default(),
            development_accumulator: DevelopmentAccumulator::default(),
            path: Vec::new(),
            wait_timer_seconds: (idx % 5) as f32 * 0.4,
            decision_cooldown_seconds: 0.0,
            social_cooldown_seconds: 4.0 + (idx % 6) as f32 * 1.5,
            last_consolidation_hour: None,
            last_event_memory_tag: None,
            target_activity: None,
            sim_tier: SimulationTier::Active,
            accumulated_game_minutes: 0.0,
            last_broadcast_needs: needs.clone(),
            mutation_generation: 0,
            dirty: NpcDirtyFlags {
                position_or_activity: true,
                profile_or_needs: true,
                memories: true,
                relationships: true,
                personality_history: false,
                autobiography: true,
                social_info: false,
                reputation: true,
                work_profile: true,
                daily_plan: true,
            },
        };
        apply_canonical_stage21_profile(&mut agent, true);
        agent.sync_public_views();
        agents.push(agent);
    }

    // Seed natural starting Shiganshina community ties (colleagues & neighbors)
    seed_initial_relationships(&mut agents);
    // Stage 2.3.2: Build individualized Day 1 plans after social ties are seeded
    for agent in &mut agents {
        agent.daily_plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id: agent.state.id,
            plan_date: "0844-04-01",
            work_profile: &agent.work_profile,
            personality: &agent.state.personality,
            identity: &agent.state.identity,
            needs: &agent.state.needs,
            relationships: &agent.relationship_book,
            home_tile: agent.home_tile,
            work_tile: agent.work_tile,
            leisure_tile: agent.leisure_tile,
            food_tile: agent.food_tile,
            previous_rebuilt_count: 0,
        });
        agent.sync_public_views();
    }
    agents
}

fn seed_initial_relationships(agents: &mut [NpcAgent]) {
    let pairs: &[(&str, &str, RelationshipKind, i16, i16)] = &[
        (
            "Lukas Meyer",
            "Hannah Weber",
            RelationshipKind::Colleague,
            48,
            55,
        ),
        (
            "Stefan Richter",
            "Elsa Klein",
            RelationshipKind::Colleague,
            36,
            62,
        ),
        (
            "Stefan Richter",
            "Jonas Hartmann",
            RelationshipKind::Colleague,
            42,
            58,
        ),
        (
            "Marta Braun",
            "Tessa Albrecht",
            RelationshipKind::Friend,
            58,
            65,
        ),
        (
            "Marta Braun",
            "Karl Zimmermann",
            RelationshipKind::Colleague,
            46,
            70,
        ),
        (
            "Clara Hoffmann",
            "Greta Schneider",
            RelationshipKind::Friend,
            44,
            50,
        ),
        (
            "Friedrich Wolf",
            "Otto Keller",
            RelationshipKind::Friend,
            40,
            48,
        ),
        (
            "Felix Wagner",
            "Anton Kruger",
            RelationshipKind::Neighbor,
            34,
            42,
        ),
    ];

    for (a_name, b_name, kind, affinity, trust) in pairs {
        let a_idx = agents.iter().position(|n| n.state.name == *a_name);
        let b_idx = agents.iter().position(|n| n.state.name == *b_name);
        if let (Some(ai), Some(bi)) = (a_idx, b_idx) {
            let a_id = agents[ai].state.id;
            let b_id = agents[bi].state.id;
            let a_n = agents[ai].state.name.clone();
            let b_n = agents[bi].state.name.clone();

            if !agents[ai]
                .relationship_book
                .entries
                .iter()
                .any(|r| r.target_npc_id == b_id)
            {
                agents[ai].relationship_book.entries.push(
                    crate::domain::relationships::Relationship {
                        target_npc_id: b_id,
                        target_name: b_n,
                        affinity: *affinity,
                        trust: *trust,
                        familiarity: 55,
                        kind: *kind,
                        last_interaction_time: Some("0844-04-01T06:00:00".to_string()),
                        metrics: crate::domain::relationships::RelationshipMetrics::default(),
                        interaction_count: 1,
                        history: Vec::new(),
                    },
                );
            }
            if !agents[bi]
                .relationship_book
                .entries
                .iter()
                .any(|r| r.target_npc_id == a_id)
            {
                agents[bi].relationship_book.entries.push(
                    crate::domain::relationships::Relationship {
                        target_npc_id: a_id,
                        target_name: a_n,
                        affinity: *affinity,
                        trust: *trust,
                        familiarity: 55,
                        kind: *kind,
                        last_interaction_time: Some("0844-04-01T06:00:00".to_string()),
                        metrics: crate::domain::relationships::RelationshipMetrics::default(),
                        interaction_count: 1,
                        history: Vec::new(),
                    },
                );
            }
            agents[ai].sync_public_views();
            agents[bi].sync_public_views();
        }
    }
}

/// Rebuilds runtime agents from persisted PostgreSQL states (100% compatible with Stage 1 saves!).
/// Preserves every existing NPC UUID, name, position, activity, and any persisted Stage 2.0 profile,
/// needs, memories, and relationships; fills missing Stage 2.0 metadata deterministically for old saves.
pub fn hydrate_npcs_from_states(map: &WorldMap, states: Vec<NpcState>) -> Vec<NpcAgent> {
    hydrate_npcs_from_states_with_schedules(map, states, HashMap::new())
}

/// Rebuilds runtime agents from persisted PostgreSQL states AND persisted per-NPC schedules.
/// Preserves restored short-term and long-term memories faithfully without overwriting short-term
/// memories when long-term memory is empty, and falls back to canonical schedules for legacy saves.
pub fn hydrate_npcs_from_states_with_schedules(
    map: &WorldMap,
    states: Vec<NpcState>,
    persisted_schedules: HashMap<Uuid, Vec<ScheduleSlot>>,
) -> Vec<NpcAgent> {
    hydrate_npcs_from_states_with_daily_life(
        map,
        states,
        persisted_schedules,
        HashMap::new(),
        HashMap::new(),
    )
}

/// Rebuilds runtime agents from persisted PostgreSQL states, per-NPC schedules, AND Stage 2.3.1
/// work profiles. Deterministically backfills missing work profiles for legacy Stage 1..2.2 saves.
pub fn hydrate_npcs_from_states_with_daily_life(
    map: &WorldMap,
    states: Vec<NpcState>,
    mut persisted_schedules: HashMap<Uuid, Vec<ScheduleSlot>>,
    mut persisted_work_profiles: HashMap<Uuid, DailyWorkProfile>,
    mut persisted_daily_plans: HashMap<Uuid, DailyPlan>,
) -> Vec<NpcAgent> {
    let templates = create_initial_npcs(map);
    states
        .into_iter()
        .enumerate()
        .map(|(idx, mut state)| {
            let tpl = templates
                .iter()
                .find(|t| t.state.name == state.name)
                .unwrap_or(&templates[idx % templates.len()]);

            // Backfill Stage 2.0 metadata if loaded from a legacy Stage 1 save
            let is_legacy_stage1 = state.first_name.is_empty() || state.biography.is_empty();
            if state.first_name.is_empty() {
                state.first_name = tpl.state.first_name.clone();
                state.last_name = tpl.state.last_name.clone();
            }
            if state.biography.is_empty() {
                state.age = tpl.state.age;
                state.gender = tpl.state.gender;
                state.biography = tpl.state.biography.clone();
                state.appearance_summary = tpl.state.appearance_summary.clone();
                state.home_name = tpl.state.home_name.clone();
                state.workplace_name = tpl.state.workplace_name.clone();
                state.personality = tpl.state.personality.clone();
            }
            if state.current_goal.is_empty() {
                state.current_goal = tpl.state.current_goal.clone();
            }

            // Preserve all restored short-term and long-term memories faithfully.
            // Never replace memory with template defaults just because long_term is empty.
            let mut memory = NpcMemory::default();
            for mut m in state.recent_memories.clone() {
                if m.importance >= crate::domain::memory::LONG_TERM_IMPORTANCE_THRESHOLD {
                    memory.hydrate_persisted_long_term(m);
                } else {
                    m.persisted = false;
                    if !memory.short_term.iter().any(|existing| existing.id == m.id) {
                        memory.short_term.push_back(m);
                    }
                }
            }

            // Deduplicate relationships by target_npc_id while preserving direction & attributes
            let mut deduped_rels = Vec::with_capacity(state.relationships.len());
            for rel in state.relationships.clone() {
                if !deduped_rels.iter().any(
                    |existing: &crate::domain::relationships::Relationship| {
                        existing.target_npc_id == rel.target_npc_id
                    },
                ) {
                    deduped_rels.push(rel);
                }
            }
            let mut relationship_book = RelationshipBook {
                entries: deduped_rels,
            };

            // Restore individual persisted schedule if present and non-empty; else template fallback
            let schedule = persisted_schedules
                .remove(&state.id)
                .filter(|slots| !slots.is_empty())
                .unwrap_or_else(|| tpl.schedule.clone());

            // Stage 2.1 backward compatibility: backfill missing Stage 2.1 identity/psych/emotions
            // for legacy Stage 1 & Stage 2.0 saves while preserving all persisted memories & state.
            let is_legacy_stage20 = state.identity.is_uninitialized();
            if is_legacy_stage20 {
                state.identity = tpl.state.identity.clone();
                state.psychological_profile = tpl.state.psychological_profile.clone();
                state.emotional_state = tpl.state.emotional_state.clone();
            }

            let mut autobiography = NpcAutobiography {
                entries: state.autobiography.clone(),
            };
            if is_legacy_stage20 && autobiography.entries.is_empty() {
                autobiography = tpl.autobiography.clone();
            } else {
                for e in &mut autobiography.entries {
                    e.persisted = true;
                }
            }
            let mut personality_history = state.personality_history.clone();
            for r in &mut personality_history {
                r.persisted = true;
            }

            for rel in &mut relationship_book.entries {
                rel.ensure_metrics_initialized();
            }
            let knowledge = crate::domain::social::NpcKnowledgeBase {
                items: state.known_information.clone(),
            };
            let reputation = state.reputation.clone();
            let recent_interactions = state.recent_interactions.clone();
            let last_broadcast_needs = state.needs.clone();
            let (work_profile, is_legacy_stage22) = match persisted_work_profiles.remove(&state.id)
            {
                Some(mut wp) if !wp.is_uninitialized() => {
                    wp.clamp_all();
                    (wp, false)
                }
                _ => {
                    let (ws, we) = schedule
                        .iter()
                        .find(|s| s.activity == NpcActivity::Working)
                        .map(|s| (s.start_hour, s.end_hour))
                        .unwrap_or((
                            tpl.work_profile.shift.start_hour,
                            tpl.work_profile.shift.end_hour,
                        ));
                    let wp = build_work_profile_for_npc(
                        state.id,
                        &state.role,
                        &state.workplace_name,
                        tpl.work_tile,
                        ws,
                        we,
                        state.age,
                        state.personality.diligence,
                    );
                    (wp, true)
                }
            };
            let (daily_plan, is_legacy_stage231) = match persisted_daily_plans.remove(&state.id) {
                Some(mut dp) if !dp.is_uninitialized() => {
                    dp.clamp_all();
                    (dp, false)
                }
                _ => {
                    let plan_date = if work_profile.last_work_date.trim().is_empty() {
                        "0844-04-01"
                    } else {
                        work_profile.last_work_date.as_str()
                    };
                    let dp = build_daily_plan_for_npc(DailyPlanInputs {
                        npc_id: state.id,
                        plan_date,
                        work_profile: &work_profile,
                        personality: &state.personality,
                        identity: &state.identity,
                        needs: &state.needs,
                        relationships: &relationship_book,
                        home_tile: tpl.home_tile,
                        work_tile: tpl.work_tile,
                        leisure_tile: tpl.leisure_tile,
                        food_tile: tpl.food_tile,
                        previous_rebuilt_count: 0,
                    });
                    (dp, true)
                }
            };
            let mut agent = NpcAgent {
                state,
                home_tile: tpl.home_tile,
                work_tile: tpl.work_tile,
                leisure_tile: tpl.leisure_tile,
                food_tile: tpl.food_tile,
                schedule,
                memory,
                relationship_book,
                autobiography,
                personality_history,
                knowledge,
                personal_opinions: Vec::new(),
                reputation,
                recent_interactions,
                work_profile,
                daily_plan,
                development_accumulator: DevelopmentAccumulator::default(),
                path: Vec::new(),
                wait_timer_seconds: 0.0,
                decision_cooldown_seconds: 0.0,
                social_cooldown_seconds: 3.0,
                last_consolidation_hour: None,
                last_event_memory_tag: None,
                target_activity: None,
                sim_tier: SimulationTier::Active,
                accumulated_game_minutes: 0.0,
                last_broadcast_needs,
                mutation_generation: 0,
                dirty: NpcDirtyFlags {
                    position_or_activity: false,
                    profile_or_needs: is_legacy_stage1 || is_legacy_stage20,
                    memories: false,
                    relationships: false,
                    personality_history: false,
                    autobiography: false,
                    social_info: false,
                    reputation: false,
                    work_profile: is_legacy_stage22,
                    daily_plan: is_legacy_stage231,
                },
            };

            if let (Some(dx), Some(dy)) = (agent.state.destination_x, agent.state.destination_y) {
                let goal = map.nearest_walkable(GridCoord {
                    x: dx.round().max(0.0) as u32,
                    y: dy.round().max(0.0) as u32,
                });
                if let Some(path) = find_path(map, agent.current_tile(), goal) {
                    agent.path = path;
                } else {
                    agent.state.destination_x = None;
                    agent.state.destination_y = None;
                }
            }

            agent.sync_public_views();
            agent
        })
        .collect()
}

/// Updates a single NPC using Stage 2.0 Needs + Personality + Schedule + Utility Decision Engine.
/// Returns true if the NPC state changed meaningfully (position, activity, needs, or goal).
#[allow(clippy::too_many_arguments)]
pub fn update_npc_autonomous(
    agent: &mut NpcAgent,
    map: &WorldMap,
    current_hour: u8,
    world_time: &str,
    effective_delta_seconds: f32,
    elapsed_game_minutes: f32,
    tick_seed: u64,
    active_event: WorldEventKind,
    nearby_npc_pos: Option<GridCoord>,
    nearby_npc_id: Option<Uuid>,
) -> bool {
    let mut overflow_outbox = Vec::new();
    update_npc_autonomous_with_overflow(
        agent,
        map,
        current_hour,
        world_time,
        effective_delta_seconds,
        elapsed_game_minutes,
        tick_seed,
        active_event,
        nearby_npc_pos,
        nearby_npc_id,
        &mut overflow_outbox,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn update_npc_autonomous_with_overflow(
    agent: &mut NpcAgent,
    map: &WorldMap,
    current_hour: u8,
    world_time: &str,
    effective_delta_seconds: f32,
    elapsed_game_minutes: f32,
    tick_seed: u64,
    active_event: WorldEventKind,
    nearby_npc_pos: Option<GridCoord>,
    nearby_npc_id: Option<Uuid>,
    overflow_outbox: &mut Vec<(Uuid, crate::domain::memory::MemoryEntry)>,
) -> bool {
    let mut changed = false;
    let is_night = !(6..22).contains(&current_hour);
    let current_tile = agent.current_tile();
    let at_home = dist_manhattan(current_tile, agent.home_tile) <= 3;

    // 1. Update all 7 needs from authoritative server game time
    let prev_mood = agent.state.mood;
    agent.state.needs.update_for_elapsed(
        elapsed_game_minutes,
        agent.state.current_activity,
        is_night,
        at_home,
    );

    // Stage 2.3.1 & 2.3.2: Progress work duties/fatigue and maintain individual DailyPlan
    let work_date = world_time.get(0..10).unwrap_or("0844-04-01");
    if agent.daily_plan.is_uninitialized() || agent.daily_plan.plan_date != work_date {
        let next_rebuilt = if agent.daily_plan.is_uninitialized() {
            0
        } else {
            agent.daily_plan.rebuilt_count.saturating_add(1)
        };
        agent.daily_plan = build_daily_plan_for_npc(DailyPlanInputs {
            npc_id: agent.state.id,
            plan_date: work_date,
            work_profile: &agent.work_profile,
            personality: &agent.state.personality,
            identity: &agent.state.identity,
            needs: &agent.state.needs,
            relationships: &agent.relationship_book,
            home_tile: agent.home_tile,
            work_tile: agent.work_tile,
            leisure_tile: agent.leisure_tile,
            food_tile: agent.food_tile,
            previous_rebuilt_count: next_rebuilt,
        });
        agent.state.daily_plan_summary = Some(agent.daily_plan.to_summary_view(Some(current_hour)));
        agent.mark_daily_plan_dirty();
        changed = true;
    }
    // Stage 2.3.3: Bounded mid-day dynamic plan adaptation to fatigue, emotions, conflicts & events
    let event_signal = match active_event {
        WorldEventKind::Calm => PlanEventSignal::Calm,
        WorldEventKind::GateAlarm => PlanEventSignal::GateAlarm,
        WorldEventKind::SuddenRain => PlanEventSignal::SuddenRain,
        WorldEventKind::MarketBell => PlanEventSignal::MarketBell,
    };
    let previous_leisure_style = agent.daily_plan.preferred_leisure_style;
    if agent
        .daily_plan
        .adapt_to_context(PlanAdaptationInputs {
            npc_id: agent.state.id,
            current_hour,
            event: event_signal,
            work_fatigue: agent.work_profile.work_fatigue,
            needs: &agent.state.needs,
            personality: &agent.state.personality,
            emotions: &agent.state.emotional_state,
            relationships: &agent.relationship_book,
            home_tile: agent.home_tile,
            leisure_tile: agent.leisure_tile,
            food_tile: agent.food_tile,
        })
        .is_some()
        || agent.daily_plan.preferred_leisure_style != previous_leisure_style
    {
        agent.state.daily_plan_summary = Some(agent.daily_plan.to_summary_view(Some(current_hour)));
        agent.mark_daily_plan_dirty();
        changed = true;
    }
    if agent
        .daily_plan
        .sync_progress_for_hour(current_hour, agent.state.current_activity)
    {
        agent.state.daily_plan_summary = Some(agent.daily_plan.to_summary_view(Some(current_hour)));
        agent.mark_daily_plan_dirty();
        changed = true;
    }
    if agent.state.current_activity == NpcActivity::Working
        && dist_manhattan(current_tile, agent.work_tile) <= 4
    {
        let work_outcome = agent.work_profile.advance_work_progress(
            work_date,
            current_hour,
            elapsed_game_minutes,
            agent.state.personality.diligence,
        );
        if work_outcome.changed {
            agent.state.work_summary = Some(agent.work_profile.to_summary_view());
            agent.mark_work_profile_dirty();
            changed = true;
        }
    } else if matches!(
        agent.state.current_activity,
        NpcActivity::Resting | NpcActivity::Sleeping | NpcActivity::Idle
    ) {
        let is_sleeping = agent.state.current_activity == NpcActivity::Sleeping;
        let rest_effect = compute_meaningful_rest_effect(
            agent.daily_plan.preferred_leisure_style,
            agent.state.current_activity,
            at_home,
            elapsed_game_minutes,
        );
        let adjusted_minutes = elapsed_game_minutes * rest_effect.fatigue_recovery_multiplier;
        if agent
            .work_profile
            .recover_fatigue(adjusted_minutes, is_sleeping)
        {
            agent.state.work_summary = Some(agent.work_profile.to_summary_view());
            agent.mark_work_profile_dirty();
            changed = true;
        }
        if rest_effect.rest_need_delta != 0.0
            || rest_effect.social_need_delta != 0.0
            || rest_effect.belonging_need_delta != 0.0
        {
            agent.state.needs.rest =
                (agent.state.needs.rest + rest_effect.rest_need_delta).clamp(0.0, 100.0);
            agent.state.needs.social =
                (agent.state.needs.social + rest_effect.social_need_delta).clamp(0.0, 100.0);
            agent.state.needs.belonging =
                (agent.state.needs.belonging + rest_effect.belonging_need_delta).clamp(0.0, 100.0);
        }
        if rest_effect.stress_delta != 0.0
            || rest_effect.loneliness_delta != 0.0
            || rest_effect.joy_delta != 0.0
            || rest_effect.contentment_delta != 0.0
        {
            let stab = agent.state.psychological_profile.emotional_stability;
            agent.state.emotional_state.apply_impulse(
                rest_effect.joy_delta,
                0.0,
                0.0,
                0.0,
                0.0,
                rest_effect.stress_delta,
                rest_effect.loneliness_delta,
                rest_effect.contentment_delta,
                stab,
            );
        }
    } else if matches!(
        agent.state.current_activity,
        NpcActivity::Socializing | NpcActivity::Eating
    ) && agent.daily_plan.preferred_leisure_style == LeisureStyle::SocialTavern
    {
        let rest_effect = compute_meaningful_rest_effect(
            LeisureStyle::SocialTavern,
            agent.state.current_activity,
            at_home,
            elapsed_game_minutes,
        );
        agent.state.needs.rest =
            (agent.state.needs.rest + rest_effect.rest_need_delta).clamp(0.0, 100.0);
        agent.state.needs.social =
            (agent.state.needs.social + rest_effect.social_need_delta).clamp(0.0, 100.0);
        agent.state.needs.belonging =
            (agent.state.needs.belonging + rest_effect.belonging_need_delta).clamp(0.0, 100.0);
        let stab = agent.state.psychological_profile.emotional_stability;
        agent.state.emotional_state.apply_impulse(
            rest_effect.joy_delta,
            0.0,
            0.0,
            0.0,
            0.0,
            rest_effect.stress_delta,
            rest_effect.loneliness_delta,
            rest_effect.contentment_delta,
            stab,
        );
    }
    // Decay temporary emotional state toward calm baseline according to emotional_stability
    agent.state.emotional_state.decay_toward_baseline(
        elapsed_game_minutes,
        agent.state.psychological_profile.emotional_stability,
    );
    // Periodic memory consolidation & safe decay at most once per in-game hour (never every tick)
    if agent.last_consolidation_hour != Some(current_hour) {
        agent.memory.consolidate_and_decay(1.0);
        agent.last_consolidation_hour = Some(current_hour);
    }
    // React emotionally to active world events once per event transition
    if active_event != WorldEventKind::Calm {
        let ev_tag = format!("{:?}", active_event);
        if agent.last_event_memory_tag.as_deref() != Some(ev_tag.as_str()) {
            agent.last_event_memory_tag = Some(ev_tag);
            let stab = agent.state.psychological_profile.emotional_stability;
            match active_event {
                WorldEventKind::GateAlarm => {
                    let fear_hit = (0.38 - agent.state.personality.bravery * 0.24).max(0.08);
                    let anxiety_hit =
                        0.26 + agent.state.identity.safety_vigilance_bias().max(0.0) * 0.4;
                    agent.state.emotional_state.apply_impulse(
                        -0.14,
                        0.04,
                        fear_hit,
                        0.06,
                        anxiety_hit,
                        0.24,
                        0.0,
                        -0.18,
                        stab,
                    );
                    match agent.memory.record_rich(
                        world_time,
                        MemoryLayer::Emotional,
                        MemoryCategory::WorldEvent,
                        "Тревожный колокол у ворот Стены Мария всколыхнул район",
                        None,
                        0.78,
                        -fear_hit.max(0.35),
                        vec!["danger".into(), "gate_alarm".into(), "world_event".into()],
                        Some("Ворота Стены Мария".into()),
                    ) {
                        Ok(promoted) => {
                            if promoted {
                                agent.mark_memories_dirty();
                            }
                        }
                        Err(err) => {
                            tracing::warn!(
                                npc_id = %agent.state.id,
                                error = %err,
                                "GateAlarm memory hit overflow backpressure; queueing for retry"
                            );
                            agent.mark_memories_dirty();
                            overflow_outbox.push((agent.state.id, *err.entry));
                        }
                    }
                    if agent.state.personality.bravery >= 0.70 {
                        agent.development_accumulator.danger_courage_pressure += 0.40;
                    } else {
                        agent.development_accumulator.danger_fear_pressure += 0.35;
                    }
                    if agent.autobiography.record_milestone(
                        world_time,
                        AutobiographyCategory::WorldEvent,
                        "Тревога у ворот Стены Мария",
                        "Пережил внезапную тревогу у главных ворот Сигансины.",
                        None,
                        0.76,
                    ) {
                        agent.mark_autobiography_dirty();
                    }
                    agent.mark_profile_dirty();
                    changed = true;
                }
                WorldEventKind::MarketBell => {
                    agent
                        .state
                        .emotional_state
                        .apply_impulse(0.12, -0.04, 0.0, 0.0, -0.04, -0.04, -0.06, 0.10, stab);
                }
                WorldEventKind::SuddenRain => {
                    agent
                        .state
                        .emotional_state
                        .apply_impulse(-0.06, 0.06, 0.0, 0.0, 0.04, 0.06, 0.04, -0.05, stab);
                }
                WorldEventKind::Calm => {}
            }
        }
    } else if agent.last_event_memory_tag.is_some() {
        agent.last_event_memory_tag = None;
    }

    agent.state.mood = (agent.state.needs.mood_index() * 0.65
        + agent.state.emotional_state.net_valence() * 0.35)
        .clamp(-1.0, 1.0);
    let needs_delta = max_needs_delta(&agent.state.needs, &agent.last_broadcast_needs);
    if needs_delta >= 1.0 || (agent.state.mood - prev_mood).abs() > 0.015 {
        agent.mark_profile_dirty();
        agent.last_broadcast_needs = agent.state.needs.clone();
        changed = true;
    }

    if agent.wait_timer_seconds > 0.0 {
        agent.wait_timer_seconds = (agent.wait_timer_seconds - effective_delta_seconds).max(0.0);
    }
    if agent.decision_cooldown_seconds > 0.0 {
        agent.decision_cooldown_seconds =
            (agent.decision_cooldown_seconds - effective_delta_seconds).max(0.0);
    }
    if agent.social_cooldown_seconds > 0.0 {
        agent.social_cooldown_seconds =
            (agent.social_cooldown_seconds - effective_delta_seconds).max(0.0);
    }

    // 2. Move along active A* path if walking
    if !agent.path.is_empty() {
        let speed_tiles_per_sec = 2.45f32;
        let mut pos = Position {
            x: agent.state.position_x,
            y: agent.state.position_y,
        };
        let (moved, _dir) = step_along_path(
            &mut pos,
            &mut agent.path,
            speed_tiles_per_sec * effective_delta_seconds,
        );
        if moved {
            agent.state.position_x = pos.x;
            agent.state.position_y = pos.y;
            agent.state.current_activity = NpcActivity::Walking;
            agent.mark_position_dirty();
            changed = true;
        }
        if agent.path.is_empty() {
            agent.state.destination_x = None;
            agent.state.destination_y = None;
            let arrived_activity = agent.target_activity.take().unwrap_or_else(|| {
                active_slot(&agent.schedule, current_hour)
                    .map(|s| s.activity)
                    .unwrap_or(NpcActivity::Idle)
            });
            agent.state.current_activity = arrived_activity;
            agent.wait_timer_seconds = 3.5;
            agent.mark_position_dirty();
            changed = true;
        }
        return changed;
    }

    // Emergency interrupt if an urgent need drops critically low or a GateAlarm occurs
    let urgent_override = agent.state.needs.hunger < 25.0
        || agent.state.needs.thirst < 25.0
        || agent.state.needs.sleep < 20.0
        || agent.state.needs.safety < 35.0
        || active_event == WorldEventKind::GateAlarm;

    if agent.wait_timer_seconds > 0.0 && !urgent_override {
        return changed;
    }

    // 3. Ensure NPC is standing on a walkable tile (never permanently stuck)
    let mut tile = agent.current_tile();
    if !map.is_walkable(tile.x, tile.y) {
        let safe = map.nearest_walkable(tile);
        agent.state.position_x = safe.x as f32;
        agent.state.position_y = safe.y as f32;
        tile = safe;
        agent.mark_position_dirty();
        changed = true;
    }

    // 4. Autonomous Decision Engine (Utility AI: Needs + Personality + Schedule + World Events)
    let decision = decide_next_action(
        agent,
        map,
        &DecisionContext {
            current_hour,
            world_time: world_time.to_string(),
            active_event,
            nearby_npc_pos,
            nearby_npc_id,
        },
    );

    let mut target = if map.is_walkable(decision.target.x, decision.target.y) {
        decision.target
    } else {
        map.nearest_walkable(decision.target)
    };

    // Subtle organic local movement while working or strolling so NPCs feel alive
    if tile == target
        && matches!(
            decision.activity,
            NpcActivity::Idle | NpcActivity::Working | NpcActivity::Socializing
        )
    {
        let offset_hash = (tick_seed.wrapping_add(agent.state.appearance_seed as u64 * 31)) % 9;
        let dx = (offset_hash % 3) as i32 - 1;
        let dy = ((offset_hash / 3) % 3) as i32 - 1;
        if dx != 0 || dy != 0 {
            let candidate = GridCoord {
                x: (target.x as i32 + dx * 2).clamp(2, map.width as i32 - 3) as u32,
                y: (target.y as i32 + dy * 2).clamp(4, map.height as i32 - 3) as u32,
            };
            if map.is_walkable(candidate.x, candidate.y) {
                target = candidate;
            }
        }
    }

    if agent.state.current_goal != decision.goal_ru {
        agent.state.current_goal = decision.goal_ru.clone();
        agent.mark_profile_dirty();
        changed = true;
    }

    if tile != target {
        if let Some(path) = find_path(map, tile, target) {
            if !path.is_empty() {
                agent.state.destination_x = Some(target.x as f32);
                agent.state.destination_y = Some(target.y as f32);
                agent.state.current_activity = NpcActivity::Walking;
                agent.target_activity = Some(decision.activity);
                agent.path = path;
                agent.mark_position_dirty();
                return true;
            }
        }
    }

    if agent.state.current_activity != decision.activity {
        agent.state.current_activity = decision.activity;
        agent.mark_position_dirty();
        changed = true;
    }
    agent.wait_timer_seconds = 4.5;
    changed
}

/// Backward-compatible wrapper preserving Stage 1 signature for any external callers.
pub fn update_npc(
    agent: &mut NpcAgent,
    map: &WorldMap,
    current_hour: u8,
    effective_delta_seconds: f32,
    tick_seed: u64,
) -> bool {
    update_npc_autonomous(
        agent,
        map,
        current_hour,
        "0844-04-01T08:00:00",
        effective_delta_seconds,
        effective_delta_seconds,
        tick_seed,
        WorldEventKind::Calm,
        None,
        None,
    )
}

fn dist_manhattan(a: GridCoord, b: GridCoord) -> u32 {
    a.x.abs_diff(b.x) + a.y.abs_diff(b.y)
}

fn max_needs_delta(a: &NpcNeeds, b: &NpcNeeds) -> f32 {
    (a.hunger - b.hunger)
        .abs()
        .max((a.thirst - b.thirst).abs())
        .max((a.sleep - b.sleep).abs())
        .max((a.rest - b.rest).abs())
        .max((a.safety - b.safety).abs())
        .max((a.social - b.social).abs())
        .max((a.belonging - b.belonging).abs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::clock::SimulationClock;
    use crate::domain::player::PlayerState;
    use crate::domain::world_generation::{
        ChunkCoord, ProceduralObjectSpec, WorldGenerationEngine,
    };
    use crate::simulation::tick::execute_tick;
    use std::collections::HashSet;

    /// Stage 1 + Stage 2.0 full 24h autonomous cycle test across all 20 residents.
    #[test]
    fn all_20_npcs_complete_24h_autonomous_cycle_at_x10_without_getting_stuck() {
        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut clock = SimulationClock::from_iso("0844-04-01T00:00:00", 10, false, 1.0).unwrap();
        let mut player = PlayerState::new(world_id, "Наблюдатель".to_string(), 32.0, 35.0);
        let mut npcs = create_initial_npcs(&map);
        assert_eq!(npcs.len(), 20);

        let mut seen_activities: Vec<HashSet<&'static str>> = vec![HashSet::new(); npcs.len()];
        let mut moved_distance = vec![0.0f32; npcs.len()];
        let mut last_pos: Vec<(f32, f32)> = npcs
            .iter()
            .map(|n| (n.state.position_x, n.state.position_y))
            .collect();

        // 24 game hours at x10 = 144 real seconds = 1440 ticks of 0.1s
        for tick in 1..=1450u64 {
            execute_tick(&mut clock, &map, &mut player, &mut npcs, 0.1, tick);
            for (i, npc) in npcs.iter().enumerate() {
                seen_activities[i].insert(npc.state.current_activity.as_db_str());
                let dx = npc.state.position_x - last_pos[i].0;
                let dy = npc.state.position_y - last_pos[i].1;
                moved_distance[i] += (dx * dx + dy * dy).sqrt();
                last_pos[i] = (npc.state.position_x, npc.state.position_y);

                let tile = npc.current_tile();
                assert!(
                    map.is_walkable(tile.x, tile.y),
                    "NPC {} stepped onto non-walkable tile ({}, {})",
                    npc.state.name,
                    tile.x,
                    tile.y
                );
            }
        }

        assert_eq!(clock.to_view().current_date, "0844-04-02");

        for (i, npc) in npcs.iter().enumerate() {
            assert!(
                seen_activities[i].contains("Walking") && seen_activities[i].contains("Working"),
                "NPC {} missed core Walking/Working activities (saw: {:?})",
                npc.state.name,
                seen_activities[i]
            );
            assert!(
                seen_activities[i].contains("Resting") || seen_activities[i].contains("Sleeping"),
                "NPC {} never rested or slept in 24h (saw: {:?})",
                npc.state.name,
                seen_activities[i]
            );
            assert!(
                moved_distance[i] > 10.0,
                "NPC {} barely moved in 24h ({})",
                npc.state.name,
                moved_distance[i]
            );
        }
    }

    /// Test 1: Потребности NPC изменяются со временем.
    #[test]
    fn stage2_test1_needs_change_over_server_time() {
        let mut needs = NpcNeeds::default();
        let initial_hunger = needs.hunger;
        let initial_thirst = needs.thirst;
        let initial_sleep = needs.sleep;

        needs.update_for_elapsed(180.0, NpcActivity::Working, false, false);
        assert!(needs.hunger < initial_hunger - 15.0);
        assert!(needs.thirst < initial_thirst - 18.0);
        assert!(needs.sleep < initial_sleep - 10.0);

        let hungry_before_meal = needs.hunger;
        needs.update_for_elapsed(60.0, NpcActivity::Eating, false, false);
        assert!(needs.hunger > hungry_before_meal + 30.0);
    }

    /// Test 2: NPC выбирает действие с учётом потребностей.
    #[test]
    fn stage2_test2_npc_chooses_action_based_on_urgent_needs() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let mut npcs = create_initial_npcs(&map);
        let npc = &mut npcs[0]; // Lukas Meyer

        // Critically hungry during work hours -> overrides work schedule to Eat
        npc.state.needs.hunger = 12.0;
        npc.state.needs.thirst = 80.0;
        npc.state.needs.sleep = 85.0;
        let decision_eat = decide_next_action(
            npc,
            &map,
            &DecisionContext {
                current_hour: 10,
                world_time: "0844-04-01T10:00:00".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: None,
                nearby_npc_id: None,
            },
        );
        assert_eq!(decision_eat.activity, NpcActivity::Eating);

        // Critically sleepy -> overrides to Sleep at home
        npc.state.needs.hunger = 85.0;
        npc.state.needs.sleep = 10.0;
        let decision_sleep = decide_next_action(
            npc,
            &map,
            &DecisionContext {
                current_hour: 14,
                world_time: "0844-04-01T14:00:00".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: None,
                nearby_npc_id: None,
            },
        );
        assert_eq!(decision_sleep.activity, NpcActivity::Sleeping);
    }

    /// Test 3: Разные характеры влияют на решения в одинаковой ситуации.
    #[test]
    fn stage2_test3_different_personalities_make_different_decisions() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);

        // Clone identical baseline state for two NPCs in the exact same GateAlarm situation
        let mut brave_npc = npcs[8].clone(); // Stefan Richter (bravery 0.92)
        let mut cautious_npc = npcs[8].clone();
        brave_npc.state.needs = NpcNeeds::default();
        cautious_npc.state.needs = NpcNeeds::default();

        brave_npc.state.personality = Personality::new(0.5, 0.95, 0.6, 0.2, 0.8, 0.9, 0.5, 0.6);
        cautious_npc.state.personality = Personality::new(0.4, 0.08, 0.7, 0.1, 0.5, 0.15, 0.2, 0.4);

        let ctx = DecisionContext {
            current_hour: 19, // free time
            world_time: "0844-04-01T19:00:00".to_string(),
            active_event: WorldEventKind::GateAlarm,
            nearby_npc_pos: None,
            nearby_npc_id: None,
        };

        let brave_decision = decide_next_action(&brave_npc, &map, &ctx);
        let cautious_decision = decide_next_action(&cautious_npc, &map, &ctx);

        assert_ne!(
            brave_decision.activity, cautious_decision.activity,
            "Brave ({:?}) and cautious ({:?}) NPCs must react differently to the same alarm",
            brave_decision.activity, cautious_decision.activity
        );
        assert_eq!(cautious_decision.activity, NpcActivity::Resting);
        assert_eq!(brave_decision.activity, NpcActivity::Idle);
    }

    /// Test 4: Расписание работает правильно в разные часы суток.
    #[test]
    fn stage2_test4_daily_schedule_drives_work_leisure_and_night_rest() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);
        let baker = &npcs[0]; // work 6..16, leisure 16..21, rest 21..6

        assert_eq!(
            active_slot(&baker.schedule, 9).unwrap().activity,
            NpcActivity::Working
        );
        assert_eq!(
            active_slot(&baker.schedule, 18).unwrap().activity,
            NpcActivity::Idle
        );
        assert_eq!(
            active_slot(&baker.schedule, 23).unwrap().activity,
            NpcActivity::Resting
        );
        assert_eq!(
            active_slot(&baker.schedule, 3).unwrap().activity,
            NpcActivity::Resting
        );
    }

    /// Test 5: Память разделяет кратковременную и долговременную и сохраняет важные события.
    #[test]
    fn stage2_test5_memory_separates_short_term_and_promotes_important_events() {
        let mut mem = NpcMemory::default();

        // Low-importance routine event stays ONLY in short-term memory
        let promoted_minor = mem.record(
            "0844-04-01T08:10:00",
            MemoryCategory::Conversation,
            "Короткое приветствие на улице",
            None,
            0.30,
            0.10,
        );
        assert!(!promoted_minor.unwrap());
        assert_eq!(mem.short_term.len(), 1);
        assert_eq!(mem.long_term.len(), 0);

        // High-importance event is promoted to long-term memory for PostgreSQL persistence
        let promoted_major = mem.record(
            "0844-04-01T14:20:00",
            MemoryCategory::Help,
            "Помог Отто Келлеру донести ящик инструментов до кузницы",
            Some(Uuid::new_v4()),
            0.85,
            0.70,
        );
        assert!(promoted_major.unwrap());
        assert_eq!(mem.long_term.len(), 1);
        assert_eq!(mem.pending_long_term().len(), 1);
    }

    /// Test 7 & 8: Пауза останавливает время и симуляцию, а ускорение корректно масштабирует потребности.
    #[test]
    fn stage2_test7_and_8_pause_stops_simulation_and_speed_scales_needs() {
        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut player = PlayerState::new(world_id, "Тест".to_string(), 32.0, 35.0);

        // Paused clock must freeze time AND NPC needs/positions
        let mut paused_clock =
            SimulationClock::from_iso("0844-04-01T08:00:00", 0, true, 1.0).unwrap();
        let mut npcs_paused = create_initial_npcs(&map);
        let hunger_before = npcs_paused[0].state.needs.hunger;
        let out = execute_tick(
            &mut paused_clock,
            &map,
            &mut player,
            &mut npcs_paused,
            5.0,
            1,
        );
        assert!(!out.clock_changed);
        assert!(out.changed_npcs.is_empty());
        assert_eq!(npcs_paused[0].state.needs.hunger, hunger_before);

        // x10 speed decays needs ~10x faster than x1 over identical real seconds
        let mut clock_x1 = SimulationClock::from_iso("0844-04-01T08:00:00", 1, false, 1.0).unwrap();
        let mut clock_x10 =
            SimulationClock::from_iso("0844-04-01T08:00:00", 10, false, 1.0).unwrap();
        let mut npcs_x1 = create_initial_npcs(&map);
        let mut npcs_x10 = create_initial_npcs(&map);
        // Place both at work so both are Working
        npcs_x1[0].state.position_x = npcs_x1[0].work_tile.x as f32;
        npcs_x1[0].state.position_y = npcs_x1[0].work_tile.y as f32;
        npcs_x1[0].state.current_activity = NpcActivity::Working;
        npcs_x10[0].state.position_x = npcs_x10[0].work_tile.x as f32;
        npcs_x10[0].state.position_y = npcs_x10[0].work_tile.y as f32;
        npcs_x10[0].state.current_activity = NpcActivity::Working;

        let h0 = npcs_x1[0].state.needs.hunger;
        for t in 1..=20 {
            execute_tick(&mut clock_x1, &map, &mut player, &mut npcs_x1, 0.5, t);
            execute_tick(&mut clock_x10, &map, &mut player, &mut npcs_x10, 0.5, t);
        }
        let drop_x1 = h0 - npcs_x1[0].state.needs.hunger;
        let drop_x10 = h0 - npcs_x10[0].state.needs.hunger;
        assert!(
            drop_x10 > drop_x1 * 4.0,
            "x10 drop ({drop_x10}) should far exceed x1 drop ({drop_x1})"
        );
    }

    /// Test 10 (unit): Старые Stage 1 JSON-состояния NPC совместимы и обогащаются без потери ID.
    #[test]
    fn stage2_test10_stage1_legacy_npc_json_hydrates_cleanly_preserving_id() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let legacy_id = Uuid::new_v4();
        let legacy_json = serde_json::json!({
            "id": legacy_id,
            "name": "Lukas Meyer",
            "role": "Baker",
            "positionX": 14.0,
            "positionY": 16.0,
            "currentActivity": "Working",
            "destinationX": null,
            "destinationY": null,
            "appearanceSeed": 1
        });
        let parsed: NpcState =
            serde_json::from_value(legacy_json).expect("legacy Stage 1 JSON must deserialize");
        let hydrated = hydrate_npcs_from_states(&map, vec![parsed]);
        assert_eq!(hydrated.len(), 1);
        assert_eq!(hydrated[0].state.id, legacy_id);
        assert_eq!(hydrated[0].state.first_name, "Lukas");
        assert!(!hydrated[0].state.biography.is_empty());
        assert!(hydrated[0].state.personality.diligence > 0.8);
    }

    /// Extensible World Generation Engine deterministic seed & unload test.
    #[test]
    fn stage2_world_generation_engine_is_deterministic_and_tracks_deltas() {
        let mut gen_a = WorldGenerationEngine::new(84_501);
        let mut gen_b = WorldGenerationEngine::new(84_501);
        let c = ChunkCoord { cx: 1, cy: -2 };
        assert_eq!(gen_a.load_chunk(c).objects, gen_b.load_chunk(c).objects);

        gen_a.record_delta(
            c,
            ProceduralObjectSpec {
                local_id: "custom_bench".to_string(),
                kind: "bench".to_string(),
                local_x: 4,
                local_y: 5,
                condition: 1.0,
                style_variant: 0,
                tags: vec!["player_built".to_string()],
            },
        );
        let unloaded = gen_a.unload_distant_chunks(ChunkCoord { cx: 10, cy: 10 }, 2);
        assert_eq!(unloaded, 1);
        assert_eq!(gen_a.loaded_count(), 0);
    }

    /// Audit Test 3/4/5 (unit): hydrate_npcs_from_states preserves empty, short-term-only,
    /// long-term-only, and mixed memories accurately without overwriting with template memory.
    #[test]
    fn audit_memory_hydration_preserves_empty_short_term_long_term_and_mixed() {
        use crate::domain::memory::MemoryEntry;

        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let base_npcs = create_initial_npcs(&map);

        // Case A: Empty memory stays empty
        let mut s_empty = base_npcs[0].state.clone();
        s_empty.recent_memories.clear();
        let h_empty = hydrate_npcs_from_states(&map, vec![s_empty]);
        assert!(h_empty[0].memory.short_term.is_empty());
        assert!(h_empty[0].memory.long_term.is_empty());
        assert!(h_empty[0].state.recent_memories.is_empty());

        // Case B: Short-term-only memory is preserved (NOT overwritten by template!)
        let short_id = Uuid::new_v4();
        let mut s_short = base_npcs[1].state.clone();
        s_short.recent_memories = vec![MemoryEntry {
            id: short_id,
            world_time: "0844-04-01T09:15:00".to_string(),
            category: MemoryCategory::Conversation,
            summary: "Короткий разговор на рыночной площади".to_string(),
            other_npc_id: None,
            importance: 0.35,
            emotional_impact: 0.15,
            persisted: false,
            layer: crate::domain::memory::MemoryLayer::Episodic,
            tags: Vec::new(),
            location: None,
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        }];
        let h_short = hydrate_npcs_from_states(&map, vec![s_short]);
        assert_eq!(h_short[0].memory.short_term.len(), 1);
        assert_eq!(h_short[0].memory.short_term[0].id, short_id);
        assert!(h_short[0].memory.long_term.is_empty());
        assert_eq!(h_short[0].state.recent_memories.len(), 1);
        assert_eq!(h_short[0].state.recent_memories[0].id, short_id);

        // Case C: Long-term-only memory is preserved and marked persisted
        let long_id = Uuid::new_v4();
        let mut s_long = base_npcs[2].state.clone();
        s_long.recent_memories = vec![MemoryEntry {
            id: long_id,
            world_time: "0844-04-01T12:00:00".to_string(),
            category: MemoryCategory::WorldEvent,
            summary: "Колокол тревоги у Южных ворот".to_string(),
            other_npc_id: None,
            importance: 0.90,
            emotional_impact: -0.5,
            persisted: true,
            layer: crate::domain::memory::MemoryLayer::Episodic,
            tags: Vec::new(),
            location: None,
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        }];
        let h_long = hydrate_npcs_from_states(&map, vec![s_long]);
        assert!(h_long[0].memory.short_term.is_empty());
        assert_eq!(h_long[0].memory.long_term.len(), 1);
        assert_eq!(h_long[0].memory.long_term[0].id, long_id);
        assert!(h_long[0].memory.long_term[0].persisted);

        // Case D: Mixed short-term + long-term memory restores both without loss
        let mut s_mixed = base_npcs[3].state.clone();
        s_mixed.recent_memories = vec![
            MemoryEntry {
                id: short_id,
                world_time: "0844-04-01T09:15:00".to_string(),
                category: MemoryCategory::Conversation,
                summary: "Купил хлеб в пекарне".to_string(),
                other_npc_id: None,
                importance: 0.25,
                emotional_impact: 0.1,
                persisted: false,
                layer: crate::domain::memory::MemoryLayer::Episodic,
                tags: Vec::new(),
                location: None,
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            },
            MemoryEntry {
                id: long_id,
                world_time: "0844-04-01T14:30:00".to_string(),
                category: MemoryCategory::Help,
                summary: "Помог доктору Циммерману с лекарствами".to_string(),
                other_npc_id: Some(base_npcs[12].state.id),
                importance: 0.85,
                emotional_impact: 0.7,
                persisted: true,
                layer: crate::domain::memory::MemoryLayer::Episodic,
                tags: Vec::new(),
                location: None,
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            },
        ];
        let h_mixed = hydrate_npcs_from_states(&map, vec![s_mixed]);
        assert_eq!(h_mixed[0].memory.short_term.len(), 1);
        assert_eq!(h_mixed[0].memory.short_term[0].id, short_id);
        assert_eq!(h_mixed[0].memory.long_term.len(), 1);
        assert_eq!(h_mixed[0].memory.long_term[0].id, long_id);
        assert_eq!(h_mixed[0].state.recent_memories.len(), 2);
    }

    /// Final Audit Test 1: NaN / Infinity values in needs and clock deltas never corrupt state.
    #[test]
    fn final_audit_needs_and_clock_reject_nan_and_infinity() {
        let mut needs = NpcNeeds {
            hunger: f32::NAN,
            thirst: f32::INFINITY,
            sleep: f32::NEG_INFINITY,
            rest: 150.0,
            safety: -25.0,
            social: 50.0,
            belonging: f32::NAN,
        };
        needs.update_for_elapsed(f32::NAN, NpcActivity::Working, false, false);
        needs.update_for_elapsed(f32::INFINITY, NpcActivity::Eating, false, false);
        for v in [
            needs.hunger,
            needs.thirst,
            needs.sleep,
            needs.rest,
            needs.safety,
            needs.social,
            needs.belonging,
        ] {
            assert!(v.is_finite(), "need must remain finite, got {v}");
            assert!(
                (0.0..=100.0).contains(&v),
                "need must stay in 0..=100, got {v}"
            );
        }
        assert!(needs.mood_index().is_finite());

        let mut clock = SimulationClock::from_iso("0844-04-01T08:00:00", 1, false, 1.0).unwrap();
        let before = clock.iso_string();
        assert_eq!(clock.advance(f64::NAN), 0.0);
        assert_eq!(clock.advance(f64::INFINITY), 0.0);
        assert_eq!(clock.advance(-10.0), 0.0);
        assert_eq!(clock.iso_string(), before);
    }

    /// Final Audit Test 2: Past memories measurably influence future Utility AI decisions.
    #[test]
    fn final_audit_memories_influence_future_decisions() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);

        let mut positive_npc = npcs[1].clone();
        let mut negative_npc = npcs[1].clone();
        positive_npc.memory = NpcMemory::default();
        negative_npc.memory = NpcMemory::default();
        positive_npc.state.needs = NpcNeeds {
            hunger: 85.0,
            thirst: 85.0,
            sleep: 85.0,
            rest: 52.0,
            safety: 78.0,
            social: 52.0,
            belonging: 70.0,
        };
        negative_npc.state.needs = positive_npc.state.needs.clone();
        positive_npc.state.personality =
            Personality::new(0.65, 0.50, 0.70, 0.15, 0.65, 0.55, 0.65, 0.65);
        negative_npc.state.personality = positive_npc.state.personality.clone();

        for i in 0..4 {
            positive_npc
                .memory
                .record(
                    format!("0844-04-01T1{i}:00:00"),
                    MemoryCategory::Help,
                    "Тёплая помощь и дружеская беседа на площади",
                    None,
                    0.80,
                    0.90,
                )
                .unwrap();
            negative_npc
                .memory
                .record(
                    format!("0844-04-01T1{i}:00:00"),
                    MemoryCategory::Conflict,
                    "Резкий конфликт и тревога на площади",
                    None,
                    0.85,
                    -0.95,
                )
                .unwrap();
        }

        assert!(positive_npc.memory.recent_emotional_bias() > 0.5);
        assert!(negative_npc.memory.recent_emotional_bias() < -0.5);

        let ctx = DecisionContext {
            current_hour: 19, // free time
            world_time: "0844-04-01T19:00:00".to_string(),
            active_event: WorldEventKind::Calm,
            nearby_npc_pos: Some(GridCoord { x: 32, y: 34 }),
            nearby_npc_id: None,
        };

        let pos_dec = decide_next_action(&positive_npc, &map, &ctx);
        let neg_dec = decide_next_action(&negative_npc, &map, &ctx);

        assert_eq!(
            pos_dec.activity,
            NpcActivity::Socializing,
            "NPC with positive memories should socialize, got {:?}",
            pos_dec.activity
        );
        assert_eq!(
            neg_dec.activity,
            NpcActivity::Resting,
            "NPC with strong negative conflict memories should withdraw to rest, got {:?}",
            neg_dec.activity
        );
    }

    /// Final Audit Test 3: Existing relationships (Friend vs Rival) alter NPC decisions.
    #[test]
    fn final_audit_relationships_influence_npc_decisions() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);

        let friend_id = Uuid::new_v4();
        let rival_id = Uuid::new_v4();

        let mut npc = npcs[5].clone();
        npc.memory = NpcMemory::default();
        npc.state.needs = NpcNeeds {
            hunger: 85.0,
            thirst: 85.0,
            sleep: 85.0,
            rest: 60.0,
            safety: 85.0,
            social: 58.0,
            belonging: 72.0,
        };
        npc.state.personality = Personality::new(0.62, 0.55, 0.65, 0.20, 0.60, 0.55, 0.55, 0.60);
        npc.relationship_book.entries = vec![
            crate::domain::relationships::Relationship {
                target_npc_id: friend_id,
                target_name: "Marta Braun".to_string(),
                affinity: 75,
                trust: 80,
                familiarity: 85,
                kind: RelationshipKind::Friend,
                last_interaction_time: Some("0844-04-01T12:00:00".to_string()),
                metrics: crate::domain::relationships::RelationshipMetrics::default(),
                interaction_count: 1,
                history: Vec::new(),
            },
            crate::domain::relationships::Relationship {
                target_npc_id: rival_id,
                target_name: "Heinrich Vogel".to_string(),
                affinity: -65,
                trust: -55,
                familiarity: 60,
                kind: RelationshipKind::Rival,
                last_interaction_time: Some("0844-04-01T12:00:00".to_string()),
                metrics: crate::domain::relationships::RelationshipMetrics::default(),
                interaction_count: 1,
                history: Vec::new(),
            },
        ];

        let friend_dec = decide_next_action(
            &npc,
            &map,
            &DecisionContext {
                current_hour: 19,
                world_time: "0844-04-01T19:00:00".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: Some(GridCoord { x: 30, y: 32 }),
                nearby_npc_id: Some(friend_id),
            },
        );
        let rival_dec = decide_next_action(
            &npc,
            &map,
            &DecisionContext {
                current_hour: 19,
                world_time: "0844-04-01T19:00:00".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: Some(GridCoord { x: 30, y: 32 }),
                nearby_npc_id: Some(rival_id),
            },
        );

        assert_eq!(friend_dec.activity, NpcActivity::Socializing);
        assert!(
            friend_dec.goal_ru.contains("Marta Braun"),
            "expected personalized friend goal, got: {}",
            friend_dec.goal_ru
        );
        assert_ne!(
            rival_dec.activity,
            NpcActivity::Socializing,
            "NPC should not enthusiastically socialize with a hostile Rival"
        );
    }

    /// Final Audit Test 4: Short-term memories are retained in recent_highlights even when long_term >= 10.
    #[test]
    fn final_audit_short_term_memory_preserved_when_long_term_is_full() {
        let mut mem = NpcMemory::default();
        for i in 0..12 {
            mem.record(
                format!("0844-04-01T{:02}:00:00", 8 + i),
                MemoryCategory::WorldEvent,
                format!("Долговременное событие #{i}"),
                None,
                0.85,
                0.3,
            )
            .unwrap();
        }
        mem.record(
            "0844-04-01T21:15:00",
            MemoryCategory::Conversation,
            "Недавнее кратковременное воспоминание у пекарни",
            None,
            0.30,
            0.15,
        )
        .unwrap();
        let highlights = mem.recent_highlights(10);
        assert_eq!(highlights.len(), 10);
        assert!(
            highlights
                .iter()
                .any(|m| m.summary.contains("Недавнее кратковременное воспоминание")),
            "short-term memory must not be evicted by long-term memories in recent_highlights"
        );
    }

    /// Final Audit Test 5: Real scalability benchmark across 20, 100, 500, and 1000 NPCs.
    #[test]
    fn final_audit_performance_scaling_20_100_500_1000_npcs() {
        use std::time::Instant;

        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let base = create_initial_npcs(&map);

        for count in [20usize, 100, 500, 1000] {
            let mut npcs = Vec::with_capacity(count);
            for i in 0..count {
                let mut clone = base[i % base.len()].clone();
                clone.state.id = Uuid::new_v4();
                clone.state.name = format!("{} #{}", clone.state.name, i + 1);
                // Spread NPCs across the 64x64 district so Active/Nearby/Background tiers all activate
                let target = map.nearest_walkable(GridCoord {
                    x: (4 + (i as u32 * 7) % 56).min(map.width - 2),
                    y: (6 + (i as u32 * 11) % 52).min(map.height - 2),
                });
                clone.state.position_x = target.x as f32;
                clone.state.position_y = target.y as f32;
                clone.path.clear();
                npcs.push(clone);
            }

            let mut clock =
                SimulationClock::from_iso("0844-04-01T09:00:00", 2, false, 1.0).unwrap();
            let mut player = PlayerState::new(world_id, "Bench".to_string(), 6.0, 8.0);

            let ticks = 20u64;
            let start = Instant::now();
            for t in 1..=ticks {
                execute_tick(&mut clock, &map, &mut player, &mut npcs, 0.1, t);
            }
            let total_ms = start.elapsed().as_secs_f64() * 1000.0;
            let avg_ms = total_ms / ticks as f64;

            let mut active = 0usize;
            let mut nearby = 0usize;
            let mut background = 0usize;
            for n in &npcs {
                assert!(n.state.position_x.is_finite() && n.state.position_y.is_finite());
                assert!(n.state.needs.hunger.is_finite() && n.state.mood.is_finite());
                match n.sim_tier {
                    SimulationTier::Active => active += 1,
                    SimulationTier::Nearby => nearby += 1,
                    SimulationTier::Background => background += 1,
                }
            }

            eprintln!(
                "[PERF] npcs={count:>4} | avg_tick={avg_ms:.3}ms | total_20_ticks={total_ms:.2}ms | tiers(A/N/B)={active}/{nearby}/{background}"
            );
            assert!(active > 0, "must have Active NPCs near player");
            if count >= 100 {
                assert!(
                    nearby > 0 && background > 0,
                    "LOD tiers must engage at {count} NPCs (A={active}, N={nearby}, B={background})"
                );
            }
            // Generous CI threshold to prevent flaky debug-mode failures while catching O(N^2) regressions
            assert!(
                avg_ms < 250.0,
                "tick latency too high for {count} NPCs: {avg_ms:.2}ms"
            );
        }
    }

    /// Release Audit Test 1: Spatial grid handles encounters across 8x8 cell boundaries.
    #[test]
    fn release_audit_spatial_grid_handles_cell_boundary_crossing_encounters() {
        let world_id = Uuid::new_v4();
        let map = WorldMap::generate_shiganshina(world_id, 64, 64);
        let mut clock = SimulationClock::from_iso("0844-04-01T14:00:00", 1, false, 1.0).unwrap();
        let mut player = PlayerState::new(world_id, "Observer".to_string(), 8.0, 22.0);
        let mut npcs = create_initial_npcs(&map);
        npcs.truncate(2);

        // Place NPC 0 in cell (0, 2) at x=7.8 and NPC 1 in cell (1, 2) at x=8.4 (distance 0.6 <= 3.0)
        npcs[0].state.position_x = 7.8;
        npcs[0].state.position_y = 22.0;
        npcs[0].path.clear();
        npcs[0].wait_timer_seconds = 10.0;
        npcs[0].social_cooldown_seconds = 0.0;
        npcs[0].state.current_activity = NpcActivity::Idle;

        npcs[1].state.position_x = 8.4;
        npcs[1].state.position_y = 22.0;
        npcs[1].path.clear();
        npcs[1].wait_timer_seconds = 10.0;
        npcs[1].social_cooldown_seconds = 0.0;
        npcs[1].state.current_activity = NpcActivity::Idle;

        let rel_before = npcs[0].relationship_book.get(npcs[1].state.id).cloned();
        execute_tick(&mut clock, &map, &mut player, &mut npcs, 0.1, 5);
        let rel_after = npcs[0].relationship_book.get(npcs[1].state.id).cloned();

        assert!(
            rel_after.is_some() && rel_after != rel_before,
            "encounter across spatial cell boundary x=7.8 <-> x=8.4 must update relationships"
        );
    }

    /// Release Audit Test 2: Long-term capacity eviction prefers persisted entries and never drops unpersisted memories.
    #[test]
    fn release_audit_long_term_eviction_never_drops_unpersisted_memory() {
        let mut mem = NpcMemory::default();
        for i in 0..crate::domain::memory::LONG_TERM_CAPACITY {
            mem.record(
                format!("0844-04-01T08:{:02}:00", i % 60),
                MemoryCategory::WorldEvent,
                format!("Старое сохранённое событие #{i}"),
                None,
                0.95,
                0.2,
            )
            .unwrap();
        }
        mem.mark_all_persisted();

        // Now add a lower-importance (0.70) but UNPERSISTED memory
        mem.record(
            "0844-04-01T12:00:00",
            MemoryCategory::Help,
            "Новое несохранённое важное воспоминание",
            None,
            0.70,
            0.6,
        )
        .unwrap();
        assert!(mem.long_term.len() <= crate::domain::memory::LONG_TERM_CAPACITY * 2);
        assert!(
            mem.long_term
                .iter()
                .any(|m| !m.persisted && m.summary.contains("Новое несохранённое")),
            "unpersisted new memory must never be evicted before save"
        );
    }

    // =========================================================================
    // STAGE 2.1 DEEP NPC PERSONALITY, IDENTITY & HUMAN MEMORY TESTS (1..8, 12)
    // =========================================================================

    #[test]
    fn stage21_test1_different_personalities_make_different_decisions() {
        use crate::simulation::decision_engine::{decide_next_action, DecisionContext};

        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);

        let mut brave_curious = npcs[0].clone();
        let mut timid_cautious = npcs[0].clone();

        brave_curious.state.needs = NpcNeeds {
            hunger: 85.0,
            thirst: 85.0,
            sleep: 85.0,
            rest: 85.0,
            safety: 55.0,
            social: 70.0,
            belonging: 70.0,
        };
        timid_cautious.state.needs = brave_curious.state.needs.clone();

        brave_curious.state.personality = Personality::new_deep(
            0.70, 0.96, 0.70, 0.15, 0.80, 0.95, 0.65, 0.70, 0.10, 0.80, 0.70, 0.70, 0.70,
        );
        brave_curious.state.psychological_profile =
            PsychologicalProfile::derived_from_personality(&brave_curious.state.personality);
        brave_curious.state.emotional_state = EmotionalState::default();

        timid_cautious.state.personality = Personality::new_deep(
            0.25, 0.08, 0.65, 0.10, 0.60, 0.15, 0.20, 0.55, 0.90, 0.75, 0.60, 0.20, 0.65,
        );
        timid_cautious.state.psychological_profile =
            PsychologicalProfile::derived_from_personality(&timid_cautious.state.personality);
        timid_cautious.state.emotional_state = EmotionalState::default();

        let ctx = DecisionContext {
            current_hour: 12,
            active_event: WorldEventKind::GateAlarm,
            world_time: "0844-04-01T12:00:00".to_string(),
            nearby_npc_id: None,
            nearby_npc_pos: None,
        };
        let d_brave = decide_next_action(&brave_curious, &map, &ctx);
        let d_timid = decide_next_action(&timid_cautious, &map, &ctx);

        assert_ne!(
            d_brave.goal_ru, d_timid.goal_ru,
            "brave/curious vs timid/cautious NPC must react differently to GateAlarm"
        );
        assert_eq!(d_timid.activity, NpcActivity::Resting);
    }

    #[test]
    fn stage21_test2_biography_and_upbringing_influence_behavior() {
        use crate::domain::identity::{FamilyBackground, SocialStanding};
        use crate::simulation::decision_engine::{decide_next_action, DecisionContext};

        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);

        let mut poor_striver = npcs[0].clone();
        let mut prosperous_social = npcs[0].clone();

        let neutral_p = Personality::new_deep(
            0.55, 0.55, 0.60, 0.20, 0.60, 0.50, 0.55, 0.58, 0.40, 0.70, 0.60, 0.55, 0.60,
        );
        let neutral_psych = PsychologicalProfile::derived_from_personality(&neutral_p);
        let neutral_emo = EmotionalState::default();
        let shared_needs = NpcNeeds {
            hunger: 75.0,
            thirst: 75.0,
            sleep: 80.0,
            rest: 75.0,
            safety: 85.0,
            social: 72.0,
            belonging: 72.0,
        };

        for a in [&mut poor_striver, &mut prosperous_social] {
            a.state.personality = neutral_p.clone();
            a.state.psychological_profile = neutral_psych.clone();
            a.state.emotional_state = neutral_emo.clone();
            a.state.needs = shared_needs.clone();
            a.schedule.clear();
        }

        poor_striver.state.identity.family_background = FamilyBackground::Poor;
        poor_striver.state.identity.social_standing = SocialStanding::Destitute;
        poor_striver.state.identity.beliefs =
            vec!["Труд — единственная защита от нужды".to_string()];
        poor_striver.state.identity.life_ambitions = vec!["Выбиться из бедности".to_string()];

        prosperous_social.state.identity.family_background = FamilyBackground::Prosperous;
        prosperous_social.state.identity.social_standing = SocialStanding::Notable;
        prosperous_social.state.identity.beliefs =
            vec!["Нужно помогать соседям и общине".to_string()];
        prosperous_social.state.identity.habits =
            vec!["Заходит в таверну на разговор с соседями".to_string()];

        assert!(
            poor_striver.state.identity.economic_security_bias()
                > prosperous_social.state.identity.economic_security_bias(),
            "poor background must yield higher economic security bias"
        );
        assert!(
            prosperous_social.state.identity.community_solidarity_bias()
                > poor_striver.state.identity.community_solidarity_bias(),
            "community-oriented beliefs/habits must raise solidarity bias"
        );

        let ctx = DecisionContext {
            current_hour: 18,
            active_event: WorldEventKind::Calm,
            world_time: "0844-04-01T18:00:00".to_string(),
            nearby_npc_id: None,
            nearby_npc_pos: Some(GridCoord { x: 32, y: 32 }),
        };
        let d_poor = decide_next_action(&poor_striver, &map, &ctx);
        let d_prosperous = decide_next_action(&prosperous_social, &map, &ctx);
        assert_eq!(d_poor.activity, NpcActivity::Working);
        assert_eq!(d_prosperous.activity, NpcActivity::Socializing);
    }

    #[test]
    fn stage21_test3_emotional_events_alter_emotions_not_permanent_personality() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let mut npcs = create_initial_npcs(&map);
        let agent = &mut npcs[0];
        let original_personality = agent.state.personality.clone();
        let initial_fear = agent.state.emotional_state.fear;

        agent.state.emotional_state.apply_impulse(
            -0.15,
            0.10,
            0.55,
            0.05,
            0.45,
            0.35,
            0.0,
            -0.25,
            agent.state.psychological_profile.emotional_stability,
        );
        assert!(
            agent.state.emotional_state.fear > initial_fear + 0.25,
            "fear must spike after frightening event"
        );
        assert_eq!(
            agent.state.personality, original_personality,
            "temporary emotional event must NOT alter permanent personality"
        );

        let after_spike = agent.state.emotional_state.fear;
        agent
            .state
            .emotional_state
            .decay_toward_baseline(240.0, agent.state.psychological_profile.emotional_stability);
        assert!(
            agent.state.emotional_state.fear < after_spike,
            "temporary fear must decay back toward baseline over time"
        );
        assert_eq!(agent.state.personality, original_personality);
    }

    #[test]
    fn stage21_test4_important_events_persist_and_resist_decay() {
        use crate::domain::memory::{MemoryLayer, NpcMemory};

        let mut mem = NpcMemory::default();
        mem.record_rich(
            "0844-04-01T08:00:00",
            MemoryLayer::Episodic,
            MemoryCategory::Conversation,
            "Мимолётное замечание о погоде",
            None,
            0.25,
            0.05,
            vec!["weather".to_string()],
            Some("Площадь".to_string()),
        )
        .unwrap();
        mem.record_rich(
            "0844-04-01T09:00:00",
            MemoryLayer::Emotional,
            MemoryCategory::Achievement,
            "Спас ребёнка у канала Сигансины",
            None,
            0.92,
            0.85,
            vec!["rescue".to_string(), "canal".to_string()],
            Some("Канал".to_string()),
        )
        .unwrap();

        assert_eq!(mem.long_term.len(), 1);
        assert!(mem.short_term.iter().any(|m| m.summary.contains("погоде")));

        for _ in 0..48 {
            mem.consolidate_and_decay(1.0);
        }

        assert_eq!(
            mem.long_term.len(),
            1,
            "important memory (>=0.75) must remain in long-term memory"
        );
        assert!(
            mem.long_term[0].strength >= 0.99,
            "protected important memory must resist strength decay"
        );
        let weather_mem = mem.short_term.iter().find(|m| m.summary.contains("погоде"));
        assert!(
            weather_mem.is_none() || weather_mem.unwrap().strength < 0.80,
            "minor short-term memory must decay naturally over time"
        );
    }

    #[test]
    fn stage21_test5_contextual_memory_retrieval_influences_decisions() {
        use crate::domain::memory::{MemoryLayer, MemoryQuery};
        use crate::simulation::decision_engine::{decide_next_action, DecisionContext};

        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);
        let peer_id = npcs[1].state.id;

        let mut positive_agent = npcs[0].clone();
        let mut negative_agent = npcs[0].clone();

        let shared_needs = NpcNeeds {
            hunger: 80.0,
            thirst: 80.0,
            sleep: 85.0,
            rest: 80.0,
            safety: 85.0,
            social: 46.0,
            belonging: 50.0,
        };
        positive_agent.state.needs = shared_needs.clone();
        negative_agent.state.needs = shared_needs;

        positive_agent
            .memory
            .record_rich(
                "0844-04-01T09:00:00",
                MemoryLayer::Social,
                MemoryCategory::Help,
                "Помог в трудную минуту на площади",
                Some(peer_id),
                0.85,
                0.85,
                vec!["help".to_string(), "social".to_string()],
                Some("Площадь".to_string()),
            )
            .unwrap();
        negative_agent
            .memory
            .record_rich(
                "0844-04-01T09:00:00",
                MemoryLayer::Social,
                MemoryCategory::Conflict,
                "Тяжёлая ссора и оскорбление у прилавка",
                Some(peer_id),
                0.88,
                -0.90,
                vec!["conflict".to_string(), "social".to_string()],
                Some("Площадь".to_string()),
            )
            .unwrap();

        let recalled_pos = positive_agent.memory.retrieve_relevant(&MemoryQuery {
            target_npc_id: Some(peer_id),
            context_tags: &["social"],
            location: Some("Площадь"),
            preferred_layer: Some(MemoryLayer::Social),
            limit: 3,
        });
        assert_eq!(recalled_pos.len(), 1);
        assert!(positive_agent.memory.social_memory_bias_for(peer_id) > 0.4);
        assert!(negative_agent.memory.social_memory_bias_for(peer_id) < -0.4);

        let ctx = DecisionContext {
            current_hour: 10,
            active_event: WorldEventKind::Calm,
            world_time: "0844-04-01T10:00:00".to_string(),
            nearby_npc_id: Some(peer_id),
            nearby_npc_pos: Some(GridCoord { x: 32, y: 32 }),
        };
        let d_pos = decide_next_action(&positive_agent, &map, &ctx);
        let d_neg = decide_next_action(&negative_agent, &map, &ctx);
        assert_eq!(d_pos.activity, NpcActivity::Socializing);
        assert_ne!(
            d_neg.activity,
            NpcActivity::Socializing,
            "negative social memory of nearby peer should suppress socializing with them"
        );
    }

    #[test]
    fn stage21_test6_repeated_events_consolidate_without_duplicates() {
        use crate::domain::memory::{MemoryLayer, NpcMemory};

        let mut mem = NpcMemory::default();
        let peer = Uuid::new_v4();

        for i in 0..5 {
            mem.record_rich(
                format!("0844-04-01T0{}:15:00", 8 + i),
                MemoryLayer::Social,
                MemoryCategory::Conversation,
                "Тёплая беседа о делах квартала",
                Some(peer),
                0.35,
                0.30,
                vec!["social".to_string()],
                Some("Площадь".to_string()),
            )
            .unwrap();
        }

        assert_eq!(
            mem.long_term.len(),
            1,
            "repeated event must consolidate into exactly 1 long-term entry"
        );
        assert!(
            mem.short_term.is_empty(),
            "promoted repeated memory must not leave duplicate in short-term"
        );
        assert_eq!(mem.long_term[0].reinforcement_count, 5);
    }

    #[test]
    fn stage21_test7_gradual_personality_development_is_bounded_and_logged() {
        use crate::domain::personality::MAX_GRADUAL_TRAIT_DELTA;

        let mut p = Personality::default();
        let old_trust = p.trustfulness;

        let rec = p
            .apply_gradual_trait_shift(
                "trustfulness",
                0.40,
                "0844-04-02T14:00:00",
                "Многократная бескорыстная помощь соседей",
            )
            .expect("trait shift should be recorded");

        assert!(
            rec.delta.abs() <= MAX_GRADUAL_TRAIT_DELTA + 1e-6,
            "gradual shift must be bounded by MAX_GRADUAL_TRAIT_DELTA, got {}",
            rec.delta
        );
        assert!((p.trustfulness - (old_trust + rec.delta)).abs() < 1e-6);
        assert!(!rec.persisted);
        assert_eq!(rec.trait_name, "trustfulness");
    }

    #[test]
    fn stage21_test8_autobiography_records_real_milestones_without_duplicates() {
        use crate::domain::identity::{AutobiographyCategory, NpcAutobiography};

        let mut bio = NpcAutobiography::default();
        let friend_id = Uuid::new_v4();

        assert!(bio.record_milestone(
            "0844-04-01T11:30:00",
            AutobiographyCategory::Friendship,
            "Новая дружба: Ганс Крюгер",
            "После серии тёплых встреч сблизился с Гансом Крюгером.",
            Some(friend_id),
            0.78,
        ));
        assert!(!bio.record_milestone(
            "0844-04-01T12:00:00",
            AutobiographyCategory::Friendship,
            "Новая дружба: Ганс Крюгер",
            "Повторная запись",
            Some(friend_id),
            0.78,
        ));
        assert_eq!(bio.entries.len(), 1);
        assert_eq!(bio.pending().len(), 1);

        let id = bio.entries[0].id;
        bio.mark_persisted_ids(&[id]);
        assert!(bio.pending().is_empty());
    }

    #[test]
    fn stage21_test12_performance_scaling_20_100_500_1000_npcs() {
        use crate::domain::clock::SimulationClock;
        use crate::domain::npc_generator::generate_seeded_npc;
        use crate::domain::player::PlayerState;
        use crate::simulation::tick::execute_tick_with_event;
        use std::time::Instant;

        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let world_id = map.world_id;

        for &count in &[20usize, 100, 500, 1000] {
            let mut npcs = create_initial_npcs(&map);
            while npcs.len() < count {
                let idx = npcs.len();
                npcs.push(generate_seeded_npc(844_2026_u64, idx, &map));
            }
            npcs.truncate(count);

            let mut clock =
                SimulationClock::from_iso("0844-04-01T08:00:00", 2, false, 1.0).unwrap();
            let mut player = PlayerState::new(world_id, "Observer".to_string(), 32.0, 32.0);

            let ticks = 10u64;
            let start = Instant::now();
            for t in 1..=ticks {
                let _ = execute_tick_with_event(
                    &mut clock,
                    &map,
                    &mut player,
                    &mut npcs,
                    0.1,
                    t,
                    WorldEventKind::Calm,
                );
            }
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            let avg_ms = elapsed_ms / (ticks as f64);
            println!(
                "[STAGE 2.1 BENCHMARK] {count} NPCs: {ticks} ticks in {elapsed_ms:.2} ms (avg {avg_ms:.3} ms/tick)"
            );
            assert!(
                avg_ms < 200.0,
                "tick latency at {count} NPCs exceeded 200ms budget: {avg_ms:.2} ms"
            );
        }
    }
}
