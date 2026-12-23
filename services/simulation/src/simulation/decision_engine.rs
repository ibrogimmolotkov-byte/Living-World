use uuid::Uuid;

use crate::domain::daily_life::PlanBlockKind;
use crate::domain::map::WorldMap;
use crate::domain::needs::NeedKind;
use crate::domain::npc::{NpcActivity, NpcAgent};
use crate::domain::player::GridCoord;
use crate::domain::relationships::RelationshipKind;
use crate::domain::schedule::active_slot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorldEventKind {
    Calm,
    MarketBell,
    GateAlarm,
    SuddenRain,
}

#[derive(Debug, Clone)]
pub struct DecisionContext {
    pub current_hour: u8,
    pub world_time: String,
    pub active_event: WorldEventKind,
    pub nearby_npc_pos: Option<GridCoord>,
    pub nearby_npc_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutonomousDecision {
    pub activity: NpcActivity,
    pub target: GridCoord,
    pub goal_ru: String,
    pub score: f32,
}

/// Pure, deterministic Rust Utility AI Decision Engine (Stage 2.1, zero external AI APIs).
/// Scores candidate actions from:
///  1. Physiological & social need urgency (7 needs)
///  2. Multi-layer Personality (12+ stable traits + psychological profile + temporary emotional state)
///  3. Behavioral Identity / Biography modifiers (upbringing, social standing, beliefs, ambitions)
///  4. Contextual associative memory retrieval (social memory of nearby NPC + danger/emotional memory)
///  5. Daily schedule alignment (soft bias, overridable by urgent needs or world events)
///  6. Directed social relationships & active world events
pub fn decide_next_action(
    agent: &NpcAgent,
    map: &WorldMap,
    ctx: &DecisionContext,
) -> AutonomousDecision {
    let p = &agent.state.personality;
    let psych = &agent.state.psychological_profile;
    let emo = &agent.state.emotional_state;
    let id_prof = &agent.state.identity;
    let n = &agent.state.needs;

    let slot = active_slot(&agent.schedule, ctx.current_hour);
    let plan_block = agent.daily_plan.active_block_at(ctx.current_hour);
    let is_night = !(6..22).contains(&ctx.current_hour);
    let memory_bias = agent.memory.recent_emotional_bias();
    let nearby_rel = ctx
        .nearby_npc_id
        .and_then(|id| agent.relationship_book.get(id));

    // Contextual associative memory retrieval (only queried when relevant context exists)
    let social_mem_bias = ctx
        .nearby_npc_id
        .map(|id| agent.memory.social_memory_bias_for(id))
        .unwrap_or(0.0);
    let danger_mem_bias =
        if ctx.active_event == WorldEventKind::GateAlarm || n.safety < 60.0 || emo.fear > 0.35 {
            agent.memory.danger_memory_bias()
        } else {
            0.0
        };

    // Biographical behavioral modifiers (biography directly participates in decision-making)
    let econ_bias = id_prof.economic_security_bias();
    let safety_vigilance = id_prof.safety_vigilance_bias();
    let status_ambition = id_prof.status_ambition_bias();
    let community_bias = id_prof.community_solidarity_bias();

    // 1. Sleep (at home)
    let sleep_urg = n.urgency(NeedKind::Sleep);
    let mut sleep_score = sleep_urg * 1.15 + if is_night { 0.32 } else { 0.0 };
    if matches!(
        slot.map(|s| s.activity),
        Some(NpcActivity::Resting | NpcActivity::Sleeping)
    ) {
        sleep_score += 0.30;
    }
    if n.sleep < 24.0 {
        sleep_score += 0.65;
    }
    let sleep_cand = AutonomousDecision {
        activity: NpcActivity::Sleeping,
        target: map.nearest_walkable(agent.home_tile),
        goal_ru: "Отправиться домой спать и восстановить силы".to_string(),
        score: sleep_score,
    };

    // 2. Eat / Drink (at bakery/tavern/market food point or home)
    let hunger_urg = n.urgency(NeedKind::Hunger);
    let thirst_urg = n.urgency(NeedKind::Thirst);
    let food_urg = hunger_urg.max(thirst_urg);
    let mut eat_score = food_urg * 1.12;
    if n.hunger < 34.0 || n.thirst < 32.0 {
        eat_score += 0.60;
    }
    // High diligence/ambition can slightly delay non-critical meals during work hours
    if matches!(slot.map(|s| s.activity), Some(NpcActivity::Working)) && food_urg < 0.65 {
        eat_score -= p.work_bias() * 0.22 + econ_bias.max(0.0) * 0.12;
    }
    let food_target = if agent.food_tile.x > 0 && agent.food_tile.y > 0 {
        map.nearest_walkable(agent.food_tile)
    } else {
        map.nearest_walkable(agent.leisure_tile)
    };
    let eat_cand = AutonomousDecision {
        activity: NpcActivity::Eating,
        target: food_target,
        goal_ru: if thirst_urg > hunger_urg {
            "Утолить жажду и перекусить в городе".to_string()
        } else {
            "Поесть, чтобы восстановить силы".to_string()
        },
        score: eat_score,
    };

    // 3. Rest / Seek Safety (at home)
    let rest_urg = n.urgency(NeedKind::Rest);
    let safety_urg = n.urgency(NeedKind::Safety);
    let mut rest_score = rest_urg * 0.96
        + safety_urg * (0.85 + p.caution_bias() * 0.55 + safety_vigilance * 0.60)
        + emo.fear * 0.55
        + emo.stress * 0.35
        + emo.anxiety * 0.28
        + emo.sadness * 0.18
        + (1.0 - psych.risk_tolerance) * 0.14;
    if matches!(slot.map(|s| s.activity), Some(NpcActivity::Resting)) {
        rest_score += 0.34;
    }
    // Negative recent memories & recalled danger memories push cautious/traumatized NPCs to retreat
    if memory_bias < -0.25 {
        rest_score += (-memory_bias) * 0.42;
    }
    if danger_mem_bias > 0.15 {
        rest_score += danger_mem_bias * (0.45 + (1.0 - p.bravery) * 0.30);
    }
    if ctx.active_event == WorldEventKind::GateAlarm {
        // Cautious/anxious/poor-upbringing NPCs retreat; brave & high-risk-tolerance resist retreating
        rest_score +=
            p.caution_bias() * 1.15 + safety_vigilance * 0.55 + (1.0 - psych.risk_tolerance) * 0.25
                - p.bravery * 0.45;
    } else if ctx.active_event == WorldEventKind::SuddenRain {
        rest_score += 0.35 + (1.0 - p.curiosity) * 0.25;
    }
    let rest_cand = AutonomousDecision {
        activity: NpcActivity::Resting,
        target: map.nearest_walkable(agent.home_tile),
        goal_ru: if ctx.active_event == WorldEventKind::GateAlarm
            || safety_urg > 0.5
            || emo.fear > 0.55
        {
            if danger_mem_bias > 0.25 {
                "Укрыться дома — тревога напомнила о прежней опасности".to_string()
            } else {
                "Укрыться дома ради безопасности".to_string()
            }
        } else if emo.stress > 0.55 || memory_bias < -0.35 {
            "Перевести дух дома после напряжённых событий".to_string()
        } else {
            "Отдохнуть дома от дневных забот".to_string()
        },
        score: rest_score,
    };

    // 4. Work / Career Advancement (at workplace)
    let mut work_score = 0.12
        + p.work_bias() * 0.54
        + econ_bias * 0.65
        + status_ambition * 0.48
        + psych.need_for_recognition * 0.18
        + emo.contentment * 0.08
        - emo.stress * 0.15;
    if matches!(slot.map(|s| s.activity), Some(NpcActivity::Working)) {
        work_score += 0.52;
    } else if is_night {
        work_score -= 0.45;
    }
    if ctx.active_event == WorldEventKind::MarketBell {
        work_score += p.diligence * 0.22 + p.ambition * 0.18 + status_ambition * 0.15;
    }
    let work_cand = AutonomousDecision {
        activity: NpcActivity::Working,
        target: map.nearest_walkable(agent.work_tile),
        goal_ru: if p.ambition > 0.72 && status_ambition > 0.18 {
            format!("Укрепить положение трудом ({})", agent.state.workplace_name)
        } else {
            format!("Заняться работой ({})", agent.state.workplace_name)
        },
        score: work_score,
    };

    // 5. Socialize / Help Others (at market square / leisure spot or with nearby resident)
    let social_urg = n
        .urgency(NeedKind::Social)
        .max(n.urgency(NeedKind::Belonging));
    let mut social_score = social_urg * 0.90
        + p.social_bias() * 0.48
        + psych.need_for_belonging * 0.24
        + community_bias * 0.40
        + emo.loneliness * 0.42
        + emo.joy * 0.16
        - p.shyness * 0.34
        - psych.independence * 0.16
        - emo.anger * 0.22;
    if matches!(
        slot.map(|s| s.activity),
        Some(NpcActivity::Idle | NpcActivity::Socializing)
    ) {
        social_score += 0.36;
    }
    // Positive recent memories encourage socializing; negative memories dampen it
    if memory_bias > 0.20 {
        social_score += memory_bias * 0.24;
    } else if memory_bias < -0.30 {
        social_score += memory_bias * 0.20;
    }
    // Contextual social memory of the SPECIFIC nearby NPC
    let mut social_goal = "Пообщаться с жителями и обсудить новости Сигансины".to_string();
    if social_mem_bias > 0.18 {
        social_score += social_mem_bias * 0.48;
        social_goal = "Подойти к человеку, который ранее проявил доброту и помощь".to_string();
    } else if social_mem_bias < -0.18 {
        social_score += social_mem_bias * 0.55;
    }
    // Stage 2.2: 14-dim directed relationship, personal opinion & group membership influence Utility AI
    let nearby_opinion = ctx
        .nearby_npc_id
        .and_then(|id| agent.personal_opinion_of(id))
        .map(|op| op.score)
        .unwrap_or(0.0);
    if nearby_opinion <= -25.0 {
        social_score -= 0.35;
    } else if nearby_opinion >= 25.0 {
        social_score += 0.22;
    }

    if let Some(rel) = nearby_rel {
        let m = &rel.metrics;
        if rel.kind == RelationshipKind::Rival
            || rel.affinity <= -20
            || m.hostility >= 35.0
            || m.fear >= 40.0
            || m.resentment >= 45.0
        {
            social_score -= 0.55 + (m.hostility / 100.0) * 0.30 + (m.fear / 100.0) * 0.28;
            if m.fear >= 40.0 {
                social_goal = format!("Избежать встречи с {}", rel.target_name);
            }
        } else if rel.kind == RelationshipKind::Friend
            || rel.kind == RelationshipKind::Family
            || rel.affinity >= 25
            || m.friendship >= 40.0
            || m.gratitude >= 35.0
        {
            social_score += 0.38 + (m.friendship / 100.0) * 0.22 + (m.gratitude / 100.0) * 0.16;
            social_goal = format!("Пообщаться с близким жителем ({})", rel.target_name);
        }
    }
    // Belonging to an active social group slightly lifts belonging-driven socializing
    if !agent.state.social_groups.is_empty() && n.belonging < 65.0 {
        social_score += 0.14;
    }
    if ctx.active_event == WorldEventKind::MarketBell {
        social_score += 0.26 + p.sociability * 0.24;
    }
    if is_night {
        social_score -= 0.35;
    }
    let avoid_nearby = nearby_rel
        .map(|r| {
            r.kind == RelationshipKind::Rival
                || r.affinity <= -20
                || r.metrics.hostility >= 35.0
                || r.metrics.fear >= 40.0
        })
        .unwrap_or(false)
        || nearby_opinion <= -35.0
        || social_mem_bias < -0.25;
    let social_target = if avoid_nearby {
        map.nearest_walkable(agent.leisure_tile)
    } else {
        ctx.nearby_npc_pos
            .map(|pos| map.nearest_walkable(pos))
            .unwrap_or_else(|| map.nearest_walkable(agent.leisure_tile))
    };
    let social_cand = AutonomousDecision {
        activity: NpcActivity::Socializing,
        target: social_target,
        goal_ru: social_goal,
        score: social_score,
    };

    // 6. Explore / Patrol / Voluntarily Help During Danger
    let mut explore_score =
        0.16 + p.explore_bias() * 0.40 + psych.risk_tolerance * 0.16 + psych.confidence * 0.12
            - emo.fear * 0.30;
    if matches!(slot.map(|s| s.activity), Some(NpcActivity::Idle)) {
        explore_score += 0.24;
    }
    if ctx.active_event == WorldEventKind::GateAlarm {
        // Brave, altruistic, high-risk-tolerance residents step up to check/help at the gate
        explore_score += p.bravery * 0.82
            + p.altruism_bias() * 0.20
            + psych.risk_tolerance * 0.18
            + p.curiosity * 0.18
            - p.caution_bias() * 0.45
            - danger_mem_bias * 0.25;
    }
    if is_night {
        explore_score -= 0.30;
    }
    let explore_target = if ctx.active_event == WorldEventKind::GateAlarm {
        map.nearest_walkable(GridCoord {
            x: (map.width / 2).clamp(2, map.width - 3),
            y: (map.height / 4).clamp(4, map.height - 3),
        })
    } else {
        map.nearest_walkable(agent.leisure_tile)
    };
    let explore_cand = AutonomousDecision {
        activity: NpcActivity::Idle,
        target: explore_target,
        goal_ru: if ctx.active_event == WorldEventKind::GateAlarm {
            if p.altruism_bias() > 0.65 && p.bravery > 0.65 {
                "Поспешить к воротам, чтобы помочь жителям при тревоге".to_string()
            } else {
                "Проверить обстановку у ворот Стены Мария".to_string()
            }
        } else {
            "Прогуляться по району и осмотреть улицы".to_string()
        },
        score: explore_score,
    };

    // Stage 2.3.2: Soft alignment with the NPC's individual DailyPlan (only during calm conditions;
    // urgent physiological needs, safety retreats, and hostile rival avoidance always retain precedence).
    let mut sleep_cand = sleep_cand;
    let mut eat_cand = eat_cand;
    let mut rest_cand = rest_cand;
    let mut work_cand = work_cand;
    let mut social_cand = social_cand;
    let mut explore_cand = explore_cand;
    let has_urgent_need =
        n.hunger < 40.0 || n.thirst < 40.0 || n.sleep < 30.0 || n.rest < 30.0 || n.safety < 50.0;
    if ctx.active_event == WorldEventKind::Calm && !has_urgent_need {
        if let Some(block) = plan_block {
            let safe_prio = if block.priority.is_finite() {
                block.priority.clamp(0.0, 1.0)
            } else {
                0.5
            };
            let bonus = (0.08 + safe_prio * 0.10).clamp(0.08, 0.18);
            match block.kind {
                PlanBlockKind::NightSleep => {
                    sleep_cand.score += bonus;
                    sleep_cand.goal_ru = block.title.clone();
                }
                PlanBlockKind::MorningRoutine | PlanBlockKind::WorkBreak => {
                    eat_cand.score += bonus;
                    eat_cand.goal_ru = block.title.clone();
                }
                PlanBlockKind::WorkShift => {
                    work_cand.score += bonus;
                    work_cand.goal_ru = block.title.clone();
                }
                PlanBlockKind::SocialMeeting => {
                    if !avoid_nearby {
                        social_cand.score += bonus;
                        if nearby_rel.is_none() && social_mem_bias <= 0.18 {
                            social_cand.goal_ru = block.title.clone();
                        }
                    }
                }
                PlanBlockKind::PersonalErrand | PlanBlockKind::MeaningfulLeisure => {
                    explore_cand.score += bonus;
                    explore_cand.goal_ru = block.title.clone();
                }
                PlanBlockKind::EveningRest => {
                    rest_cand.score += bonus;
                    if safety_urg <= 0.5 && emo.fear <= 0.55 && emo.stress <= 0.55 {
                        rest_cand.goal_ru = block.title.clone();
                    }
                }
            }
        }
    }

    let candidates = [
        sleep_cand,
        eat_cand,
        rest_cand,
        work_cand,
        social_cand,
        explore_cand,
    ];

    candidates
        .into_iter()
        .max_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(AutonomousDecision {
            activity: NpcActivity::Idle,
            target: map.nearest_walkable(agent.leisure_tile),
            goal_ru: "Наблюдать за жизнью Сигансины".to_string(),
            score: 0.0,
        })
}
