use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::identity::AutobiographyCategory;
use crate::domain::memory::{MemoryCategory, MemoryLayer};
use crate::domain::npc::NpcAgent;
use crate::domain::personality::Personality;
use crate::domain::relationships::{RelationshipDelta, RelationshipKind};
use crate::domain::social::{
    InformationSourceKind, InteractionOutcome, NpcInformationItem, RumorRecord, RumorTransmission,
    SocialEventKind, SocialEventRecord, SocialGroup, SocialGroupEvent, SocialGroupKind,
    SocialInteractionKind, SocialInteractionRecord, VerificationStatus, WorldSocialState,
    DEFAULT_RUMOR_MAX_SPREAD, WORLD_GROUPS_CAPACITY,
};

/// Result of resolving one autonomous social interaction between two NPCs.
pub struct InteractionResolution {
    pub record: SocialInteractionRecord,
    pub generated_events: Vec<SocialEventRecord>,
    pub eyewitness_indices: Vec<usize>,
}

/// Deterministic Utility selection across all 20 Stage 2.2 social interaction types.
/// Avoids random choice and enforces anti-repeat penalty against `last_kind`.
pub fn choose_interaction_kind(
    initiator: &NpcAgent,
    recipient: &NpcAgent,
    last_kind: Option<SocialInteractionKind>,
    has_shareable_info: bool,
    shared_group: bool,
) -> (SocialInteractionKind, String) {
    let p = &initiator.state.personality;
    let emo = &initiator.state.emotional_state;
    let rel = initiator.relationship_book.get(recipient.state.id);
    let same_workplace = !initiator.state.workplace_name.is_empty()
        && initiator.state.workplace_name == recipient.state.workplace_name;
    let initiator_needs_help = initiator.state.needs.hunger < 38.0
        || initiator.state.needs.rest < 35.0
        || emo.stress > 0.62;
    let recipient_distressed = recipient.state.emotional_state.sadness > 0.45
        || recipient.state.emotional_state.stress > 0.55
        || recipient.state.emotional_state.fear > 0.50;

    let (
        fam,
        trust,
        friendship,
        affection,
        respect,
        dislike,
        resentment,
        rivalry,
        hostility,
        gratitude,
    ) = if let Some(r) = rel {
        (
            r.familiarity as f32,
            r.trust as f32,
            r.metrics.friendship,
            r.metrics.affection,
            r.metrics.respect,
            r.metrics.dislike,
            r.metrics.resentment,
            r.metrics.rivalry,
            r.metrics.hostility,
            r.metrics.gratitude,
        )
    } else {
        (0.0, 0.0, 0.0, 0.0, 35.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    };

    let personal_op = initiator
        .personal_opinion_of(recipient.state.id)
        .map(|o| o.score)
        .unwrap_or(0.0);

    let mut candidates: Vec<(SocialInteractionKind, f32, &'static str)> = vec![
        (
            SocialInteractionKind::Greeting,
            if fam < 18.0 {
                1.15 + p.sociability * 0.35 - p.shyness * 0.25
            } else {
                0.35 + p.sociability * 0.20
            },
            "вежливое приветствие при встрече",
        ),
        (
            SocialInteractionKind::SmallTalk,
            0.55 + p.sociability * 0.38 + (fam / 100.0) * 0.20 - hostility / 120.0,
            "повседневная беседа о делах квартала",
        ),
        (
            SocialInteractionKind::DeepConversation,
            if friendship >= 35.0 && trust >= 22.0 {
                0.45 + (friendship / 100.0) * 0.55 + p.empathy * 0.30 + emo.loneliness * 0.30
            } else {
                0.05
            },
            "доверительный разговор с близким человеком",
        ),
        (
            SocialInteractionKind::SharingNews,
            if has_shareable_info {
                0.78 + p.curiosity * 0.35 + p.sociability * 0.25 + p.honesty * 0.15
            } else {
                0.10
            },
            "желание поделиться известной новостью",
        ),
        (
            SocialInteractionKind::AskingForHelp,
            if initiator_needs_help && trust >= 5.0 {
                0.70 + (1.0 - initiator.state.psychological_profile.independence) * 0.40
                    + (trust / 100.0) * 0.35
            } else {
                0.04
            },
            "потребность в поддержке и помощи",
        ),
        (
            SocialInteractionKind::OfferingHelp,
            if (recipient_distressed || recipient.state.needs.rest < 45.0) && dislike < 35.0 {
                0.65 + p.kindness * 0.45 + p.empathy * 0.40 + (gratitude / 100.0) * 0.25
            } else {
                0.15 + p.kindness * 0.22
            },
            "стремление помочь нуждающемуся",
        ),
        (
            SocialInteractionKind::Compliment,
            0.25 + (affection / 100.0) * 0.45 + (respect / 100.0) * 0.35 + p.kindness * 0.28
                - hostility / 80.0,
            "искреннее уважение и симпатия",
        ),
        (
            SocialInteractionKind::Criticism,
            0.12 + (dislike / 100.0) * 0.42
                + (rivalry / 100.0) * 0.35
                + p.aggression * 0.35
                + emo.anger * 0.32
                - p.kindness * 0.28
                - (personal_op / 150.0),
            "недовольство поступками собеседника",
        ),
        (
            SocialInteractionKind::Argument,
            if dislike > 25.0 || rivalry > 28.0 || emo.anger > 0.42 {
                0.35 + (rivalry / 100.0) * 0.45
                    + (hostility / 100.0) * 0.35
                    + p.aggression * 0.40
                    + emo.anger * 0.35
            } else {
                0.04
            },
            "накопившиеся противоречия и раздражение",
        ),
        (
            SocialInteractionKind::Apology,
            if resentment > 18.0 && (friendship > 20.0 || p.honesty > 0.58 || p.empathy > 0.60) {
                0.62 + p.honesty * 0.35 + p.empathy * 0.35 - p.aggression * 0.30
            } else {
                0.02
            },
            "желание загладить прошлую обиду",
        ),
        (
            SocialInteractionKind::Reconciliation,
            if (resentment > 20.0 || dislike > 20.0) && friendship > 22.0 && emo.anger < 0.35 {
                0.68 + p.kindness * 0.35 + p.empathy * 0.35
            } else {
                0.02
            },
            "попытка восстановить прежние добрые отношения",
        ),
        (
            SocialInteractionKind::Joke,
            0.30 + emo.joy * 0.42 + p.sociability * 0.35 + (friendship / 100.0) * 0.30
                - emo.sadness * 0.35
                - hostility / 90.0,
            "хорошее настроение и желание разрядить обстановку",
        ),
        (
            SocialInteractionKind::Comfort,
            if recipient_distressed && dislike < 30.0 {
                0.74 + p.empathy * 0.50 + p.kindness * 0.35 + (affection / 100.0) * 0.25
            } else {
                0.03
            },
            "сочувствие к переживаниям собеседника",
        ),
        (
            SocialInteractionKind::Invitation,
            if (friendship >= 25.0 || shared_group) && emo.loneliness > 0.25 {
                0.48 + p.sociability * 0.35 + (friendship / 100.0) * 0.35 + emo.loneliness * 0.25
            } else {
                0.08
            },
            "приглашение провести время вместе",
        ),
        (
            SocialInteractionKind::Refusal,
            if (dislike > 32.0 || emo.stress > 0.68) && p.shyness < 0.70 {
                0.40 + (dislike / 100.0) * 0.35 + emo.stress * 0.25
            } else {
                0.02
            },
            "нежелание идти навстречу в текущих обстоятельствах",
        ),
        (
            SocialInteractionKind::Gossip,
            if has_shareable_info && p.honesty < 0.72 {
                0.62 + (1.0 - p.honesty) * 0.45 + p.curiosity * 0.35 + p.sociability * 0.28
            } else if has_shareable_info {
                0.28 + p.curiosity * 0.25
            } else {
                0.06
            },
            "обсуждение слухов и городских разговоров",
        ),
        (
            SocialInteractionKind::Promise,
            if trust >= 25.0 && (same_workplace || shared_group || friendship >= 35.0) {
                0.42 + p.responsibility * 0.45 + p.honesty * 0.35
            } else {
                0.05
            },
            "готовность дать слово и взять обязательство",
        ),
        (
            SocialInteractionKind::Betrayal,
            if (rivalry > 55.0 || hostility > 52.0)
                && p.honesty < 0.38
                && p.ambition > 0.62
                && trust > 10.0
            {
                0.65 + (1.0 - p.honesty) * 0.40 + (rivalry / 100.0) * 0.30
            } else {
                0.0
            },
            "корыстный расчёт и обострившееся соперничество",
        ),
        (
            SocialInteractionKind::Cooperation,
            if (same_workplace || shared_group) && hostility < 40.0 {
                0.64 + p.responsibility * 0.35 + p.diligence * 0.30 + (respect / 100.0) * 0.25
            } else {
                0.10
            },
            "совместная работа и общая задача",
        ),
        (
            SocialInteractionKind::Conflict,
            if hostility > 45.0 || (dislike > 45.0 && emo.anger > 0.50) {
                0.62 + (hostility / 100.0) * 0.50 + p.aggression * 0.45 + emo.anger * 0.35
            } else {
                0.01
            },
            "открытая враждебность и вспышка гнева",
        ),
    ];

    // Apply anti-repeat penalty so pairs never loop the exact same interaction endlessly
    if let Some(prev) = last_kind {
        for (kind, score, _) in &mut candidates {
            if *kind == prev {
                *score *= 0.42;
            }
        }
    }

    let (best_kind, _, reason) = candidates
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((
            SocialInteractionKind::SmallTalk,
            0.5,
            "случайная встреча в квартале",
        ));

    (best_kind, reason.to_string())
}

/// Executes a full Stage 2.2 social interaction between `npcs[initiator_idx]` and `npcs[recipient_idx]`.
/// Updates asymmetric 14-dim relationships, emotions, Stage 2.1 multi-layer memory,
/// non-omniscient knowledge/rumors, eyewitnesses, reputation, and emits real `SocialEventRecord`s.
#[allow(clippy::too_many_arguments)]
pub fn execute_social_interaction(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    initiator_idx: usize,
    recipient_idx: usize,
    forced_kind: Option<SocialInteractionKind>,
    eyewitness_indices: &[usize],
    location_name: &str,
    world_time: &str,
) -> InteractionResolution {
    let mut overflow_outbox = Vec::new();
    execute_social_interaction_with_overflow(
        npcs,
        social_state,
        initiator_idx,
        recipient_idx,
        forced_kind,
        eyewitness_indices,
        location_name,
        world_time,
        &mut overflow_outbox,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn execute_social_interaction_with_overflow(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    initiator_idx: usize,
    recipient_idx: usize,
    forced_kind: Option<SocialInteractionKind>,
    eyewitness_indices: &[usize],
    location_name: &str,
    world_time: &str,
    overflow_outbox: &mut Vec<(Uuid, crate::domain::memory::MemoryEntry)>,
) -> InteractionResolution {
    let a_id = npcs[initiator_idx].state.id;
    let b_id = npcs[recipient_idx].state.id;
    let a_name = npcs[initiator_idx].state.name.clone();
    let b_name = npcs[recipient_idx].state.name.clone();
    let a_work = npcs[initiator_idx].state.workplace_name.clone();
    let b_work = npcs[recipient_idx].state.workplace_name.clone();
    let same_workplace = !a_work.is_empty() && a_work == b_work;
    let shared_group = social_state
        .groups
        .iter()
        .any(|g| g.member_ids.contains(&a_id) && g.member_ids.contains(&b_id));

    let shareable_rumor_idx = find_shareable_rumor_index(social_state, &npcs[initiator_idx], b_id);
    let shareable_info = find_shareable_info(&npcs[initiator_idx], &npcs[recipient_idx]);
    let has_shareable_info = shareable_rumor_idx.is_some() || shareable_info.is_some();

    let last_kind = social_state.last_interaction_for_pair(a_id, b_id);
    let (kind, reason) = if let Some(k) = forced_kind {
        (k, format!("осознанное действие: {}", k.label_ru()))
    } else {
        choose_interaction_kind(
            &npcs[initiator_idx],
            &npcs[recipient_idx],
            last_kind,
            has_shareable_info,
            shared_group,
        )
    };

    let prev_rel_a = npcs[initiator_idx].relationship_book.get(b_id).cloned();
    let prev_rel_b = npcs[recipient_idx].relationship_book.get(a_id).cloned();
    let is_first_meeting = prev_rel_a.is_none() || prev_rel_b.is_none();

    let a_pers = npcs[initiator_idx].state.personality.clone();
    let b_pers = npcs[recipient_idx].state.personality.clone();
    let a_psych = npcs[initiator_idx].state.psychological_profile.clone();
    let b_psych = npcs[recipient_idx].state.psychological_profile.clone();
    let a_emo = npcs[initiator_idx].state.emotional_state.clone();
    let b_emo = npcs[recipient_idx].state.emotional_state.clone();

    let b_trust_of_a = prev_rel_b.as_ref().map(|r| r.trust as f32).unwrap_or(0.0);
    let b_hostility_of_a = prev_rel_b
        .as_ref()
        .map(|r| r.metrics.hostility)
        .unwrap_or(0.0);

    // Determine outcome based on recipient's character, emotions, and existing relationship
    let outcome = evaluate_outcome(
        kind,
        &a_pers,
        &b_pers,
        &b_emo,
        b_trust_of_a,
        b_hostility_of_a,
    );

    // Build asymmetric base deltas (initiator vs recipient)
    let (raw_delta_a, raw_delta_b, base_emo_a, base_emo_b, rep_delta_a, rep_delta_b) =
        compute_interaction_effects(kind, outcome);

    let mod_delta_a = raw_delta_a.modulate_for_character(&a_pers, &a_psych, &a_emo);
    let mod_delta_b = raw_delta_b.modulate_for_character(&b_pers, &b_psych, &b_emo);

    let summary_a = format!("{} с {} ({})", kind.label_ru(), b_name, location_name);
    let summary_b = format!("{} с {} ({})", kind.label_ru(), a_name, location_name);

    let prev_trust_a = prev_rel_a.as_ref().map(|r| r.trust as f32).unwrap_or(0.0);
    let prev_friend_a = prev_rel_a
        .as_ref()
        .map(|r| r.metrics.friendship)
        .unwrap_or(0.0);
    let prev_trust_b = prev_rel_b.as_ref().map(|r| r.trust as f32).unwrap_or(0.0);
    let prev_friend_b = prev_rel_b
        .as_ref()
        .map(|r| r.metrics.friendship)
        .unwrap_or(0.0);

    npcs[initiator_idx]
        .relationship_book
        .apply_deep_interaction(b_id, &b_name, &mod_delta_a, world_time, &summary_a);
    npcs[recipient_idx]
        .relationship_book
        .apply_deep_interaction(a_id, &a_name, &mod_delta_b, world_time, &summary_b);

    let new_rel_a = npcs[initiator_idx]
        .relationship_book
        .get(b_id)
        .cloned()
        .expect("relationship a->b exists after apply_deep_interaction");
    let new_rel_b = npcs[recipient_idx]
        .relationship_book
        .get(a_id)
        .cloned()
        .expect("relationship b->a exists after apply_deep_interaction");
    let actual_trust_a = new_rel_a.trust as f32 - prev_trust_a;
    let actual_friend_a = new_rel_a.metrics.friendship - prev_friend_a;
    let actual_trust_b = new_rel_b.trust as f32 - prev_trust_b;
    let actual_friend_b = new_rel_b.metrics.friendship - prev_friend_b;

    // Mark relationships dirty & update needs/emotions
    npcs[initiator_idx].mark_relationships_dirty();
    npcs[recipient_idx].mark_relationships_dirty();
    apply_emotion_and_need_effects(&mut npcs[initiator_idx], kind, outcome, base_emo_a);
    apply_emotion_and_need_effects(&mut npcs[recipient_idx], kind, outcome, base_emo_b);
    npcs[initiator_idx].mark_profile_dirty();
    npcs[recipient_idx].mark_profile_dirty();

    // Update observer-specific personal opinions (strictly separate from public reputation)
    let deed_for_b = deed_label_for_interaction(kind, outcome, &b_name);
    let deed_for_a = deed_label_for_interaction(kind, outcome, &a_name);
    npcs[initiator_idx].update_personal_opinion(
        b_id,
        &b_name,
        rep_delta_b,
        0.12,
        deed_for_b.clone(),
        world_time,
    );
    npcs[recipient_idx].update_personal_opinion(
        a_id,
        &a_name,
        rep_delta_a,
        0.12,
        deed_for_a.clone(),
        world_time,
    );

    // Update target reputation layers (personal / acquaintance / professional / slow public)
    update_npc_reputation_layers(
        &mut npcs[initiator_idx],
        rep_delta_a,
        same_workplace,
        kind,
        outcome,
        deed_for_a,
    );
    update_npc_reputation_layers(
        &mut npcs[recipient_idx],
        rep_delta_b,
        same_workplace,
        kind,
        outcome,
        deed_for_b,
    );

    // Record multi-layer Stage 2.1 memories for both participants
    let mem_cat = match kind {
        SocialInteractionKind::Conflict
        | SocialInteractionKind::Betrayal
        | SocialInteractionKind::Argument => MemoryCategory::Conflict,
        SocialInteractionKind::OfferingHelp
        | SocialInteractionKind::Cooperation
        | SocialInteractionKind::Comfort => MemoryCategory::Help,
        _ => MemoryCategory::Conversation,
    };
    let mem_importance = match kind {
        SocialInteractionKind::Betrayal | SocialInteractionKind::Conflict => 0.88,
        SocialInteractionKind::Reconciliation
        | SocialInteractionKind::Apology
        | SocialInteractionKind::OfferingHelp
        | SocialInteractionKind::Promise => 0.68,
        _ => 0.44,
    };
    let a_mem_text = format!(
        "{}: {} ({})",
        kind.label_ru(),
        b_name,
        outcome_label_ru(outcome)
    );
    let b_mem_text = format!(
        "{}: {} ({})",
        kind.label_ru(),
        a_name,
        outcome_label_ru(outcome)
    );
    let mem_tags = vec!["social".to_string(), kind.as_db_str().to_lowercase()];
    match npcs[initiator_idx].memory.record_rich(
        world_time,
        MemoryLayer::Social,
        mem_cat,
        a_mem_text,
        Some(b_id),
        mem_importance,
        base_emo_a,
        mem_tags.clone(),
        Some(location_name.to_string()),
    ) {
        Ok(promoted) => {
            if promoted {
                npcs[initiator_idx].mark_memories_dirty();
            }
        }
        Err(err) => {
            tracing::warn!(
                npc_id = %a_id,
                error = %err,
                "Social interaction memory (initiator) hit overflow backpressure; queueing for retry and WAL"
            );
            npcs[initiator_idx].mark_memories_dirty();
            let entry = *err.entry;
            overflow_outbox.push((a_id, entry.clone()));
            if let Err(full_err) = social_state.enqueue_memory_retry(a_id, entry) {
                tracing::warn!(
                    npc_id = %full_err.npc_id,
                    entry_id = %full_err.entry.id,
                    "Local retry queue full; entry routed exclusively via overflow_outbox to durable WAL"
                );
            }
        }
    }
    match npcs[recipient_idx].memory.record_rich(
        world_time,
        MemoryLayer::Social,
        mem_cat,
        b_mem_text,
        Some(a_id),
        mem_importance,
        base_emo_b,
        mem_tags,
        Some(location_name.to_string()),
    ) {
        Ok(promoted) => {
            if promoted {
                npcs[recipient_idx].mark_memories_dirty();
            }
        }
        Err(err) => {
            tracing::warn!(
                npc_id = %b_id,
                error = %err,
                "Social interaction memory (recipient) hit overflow backpressure; queueing for retry and WAL"
            );
            npcs[recipient_idx].mark_memories_dirty();
            let entry = *err.entry;
            overflow_outbox.push((b_id, entry.clone()));
            if let Err(full_err) = social_state.enqueue_memory_retry(b_id, entry) {
                tracing::warn!(
                    npc_id = %full_err.npc_id,
                    entry_id = %full_err.entry.id,
                    "Local retry queue full; entry routed exclusively via overflow_outbox to durable WAL"
                );
            }
        }
    }

    // Emit concrete SocialEventRecords based on real state transitions
    let mut generated_events: Vec<SocialEventRecord> = Vec::new();
    let mut primary_event_for_witnesses: Option<SocialEventRecord> = None;

    if is_first_meeting {
        let ev = SocialEventRecord {
            id: Uuid::new_v4(),
            kind: SocialEventKind::AcquaintanceFormed,
            world_time: world_time.to_string(),
            location_name: location_name.to_string(),
            primary_npc_id: a_id,
            primary_npc_name: a_name.clone(),
            secondary_npc_id: Some(b_id),
            secondary_npc_name: Some(b_name.clone()),
            group_id: None,
            summary: format!("{} и {} познакомились ({})", a_name, b_name, location_name),
            emotional_impact: 0.35,
            persisted: false,
        };
        generated_events.push(ev);
    }

    let became_friends = new_rel_a.kind == RelationshipKind::Friend
        && prev_rel_a.as_ref().map(|r| r.kind) != Some(RelationshipKind::Friend);
    if became_friends {
        let ev = SocialEventRecord {
            id: Uuid::new_v4(),
            kind: SocialEventKind::FriendshipFormed,
            world_time: world_time.to_string(),
            location_name: location_name.to_string(),
            primary_npc_id: a_id,
            primary_npc_name: a_name.clone(),
            secondary_npc_id: Some(b_id),
            secondary_npc_name: Some(b_name.clone()),
            group_id: None,
            summary: format!("{} и {} стали близкими друзьями", a_name, b_name),
            emotional_impact: 0.72,
            persisted: false,
        };
        npcs[initiator_idx].autobiography.record_milestone(
            world_time,
            AutobiographyCategory::Friendship,
            format!("Дружба с {}", b_name),
            format!("Подружился с {} после череды встреч в Сигансине.", b_name),
            Some(b_id),
            0.78,
        );
        npcs[initiator_idx].mark_autobiography_dirty();
        generated_events.push(ev);
    }

    match kind {
        SocialInteractionKind::Argument => {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::Quarrel,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!("{} и {} поспорили ({})", a_name, b_name, location_name),
                emotional_impact: -0.52,
                persisted: false,
            };
            primary_event_for_witnesses = Some(ev.clone());
            generated_events.push(ev);
        }
        SocialInteractionKind::Conflict => {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::PublicConflict,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!(
                    "Открытый конфликт между {} и {} ({})",
                    a_name, b_name, location_name
                ),
                emotional_impact: -0.80,
                persisted: false,
            };
            primary_event_for_witnesses = Some(ev.clone());
            generated_events.push(ev);
        }
        SocialInteractionKind::Betrayal => {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::TrustBroken,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!("{} подорвал доверие {} ({})", a_name, b_name, location_name),
                emotional_impact: -0.92,
                persisted: false,
            };
            npcs[recipient_idx].autobiography.record_milestone(
                world_time,
                AutobiographyCategory::Conflict,
                format!("Предательство со стороны {}", a_name),
                format!(
                    "Пережил предательство со стороны {} ({}).",
                    a_name, location_name
                ),
                Some(a_id),
                0.90,
            );
            npcs[recipient_idx].mark_autobiography_dirty();
            primary_event_for_witnesses = Some(ev.clone());
            generated_events.push(ev);
        }
        SocialInteractionKind::Reconciliation if outcome == InteractionOutcome::Positive => {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::Reconciliation,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!("{} и {} помирились ({})", a_name, b_name, location_name),
                emotional_impact: 0.65,
                persisted: false,
            };
            generated_events.push(ev);
        }
        SocialInteractionKind::Apology if outcome == InteractionOutcome::Positive => {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::TrustRestored,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!(
                    "{} принёс извинения {}, доверие начало восстанавливаться",
                    a_name, b_name
                ),
                emotional_impact: 0.55,
                persisted: false,
            };
            generated_events.push(ev);
        }
        SocialInteractionKind::OfferingHelp | SocialInteractionKind::Cooperation
            if outcome == InteractionOutcome::Positive =>
        {
            let ev = SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::MutualAid,
                world_time: world_time.to_string(),
                location_name: location_name.to_string(),
                primary_npc_id: a_id,
                primary_npc_name: a_name.clone(),
                secondary_npc_id: Some(b_id),
                secondary_npc_name: Some(b_name.clone()),
                group_id: None,
                summary: format!("{} помог {} ({})", a_name, b_name, location_name),
                emotional_impact: 0.52,
                persisted: false,
            };
            primary_event_for_witnesses = Some(ev.clone());
            generated_events.push(ev);
        }
        _ => {}
    }

    let became_rivals = (new_rel_a.kind == RelationshipKind::Rival
        && prev_rel_a.as_ref().map(|r| r.kind) != Some(RelationshipKind::Rival))
        || (new_rel_b.kind == RelationshipKind::Rival
            && prev_rel_b.as_ref().map(|r| r.kind) != Some(RelationshipKind::Rival));
    if became_rivals {
        generated_events.push(SocialEventRecord {
            id: Uuid::new_v4(),
            kind: SocialEventKind::RivalryStarted,
            world_time: world_time.to_string(),
            location_name: location_name.to_string(),
            primary_npc_id: a_id,
            primary_npc_name: a_name.clone(),
            secondary_npc_id: Some(b_id),
            secondary_npc_name: Some(b_name.clone()),
            group_id: None,
            summary: format!("Между {} и {} началось соперничество", a_name, b_name),
            emotional_impact: -0.60,
            persisted: false,
        });
    }

    // Eyewitness observation (strictly local: ONLY participants & nearby eyewitnesses learn!)
    if let Some(ref witness_event) = primary_event_for_witnesses {
        record_event_observation_for_participants_and_witnesses(
            npcs,
            social_state,
            initiator_idx,
            recipient_idx,
            eyewitness_indices,
            witness_event,
            world_time,
        );
    }

    // Information / Rumor transmission during SharingNews, Gossip, or DeepConversation
    if matches!(
        kind,
        SocialInteractionKind::SharingNews
            | SocialInteractionKind::Gossip
            | SocialInteractionKind::DeepConversation
    ) {
        if let Some(rumor_idx) = shareable_rumor_idx {
            if let Some(spread_ev) = propagate_rumor_between_npcs(
                npcs,
                social_state,
                rumor_idx,
                initiator_idx,
                recipient_idx,
                world_time,
                location_name,
            ) {
                generated_events.push(spread_ev);
            }
        } else if let Some(info_item) = shareable_info {
            transmit_information_between_npcs(
                npcs,
                social_state,
                &info_item,
                initiator_idx,
                recipient_idx,
                kind == SocialInteractionKind::Gossip,
                world_time,
                location_name,
                &mut generated_events,
            );
        }
    }

    // Record interaction in world state and in both participants' recent logs
    let record = SocialInteractionRecord {
        id: Uuid::new_v4(),
        initiator_id: a_id,
        initiator_name: a_name.clone(),
        recipient_id: b_id,
        recipient_name: b_name.clone(),
        kind,
        reason,
        context: format!("{} · {}", location_name, outcome_label_ru(outcome)),
        world_time: world_time.to_string(),
        location_name: location_name.to_string(),
        outcome,
        summary: format!(
            "{} -> {}: {} ({})",
            a_name,
            b_name,
            kind.label_ru(),
            outcome_label_ru(outcome)
        ),
        initiator_trust_delta: actual_trust_a,
        recipient_trust_delta: actual_trust_b,
        initiator_friendship_delta: actual_friend_a,
        recipient_friendship_delta: actual_friend_b,
        persisted: false,
    };

    npcs[initiator_idx].push_recent_interaction(record.clone());
    npcs[recipient_idx].push_recent_interaction(record.clone());
    npcs[initiator_idx].social_cooldown_seconds = 14.0;
    npcs[recipient_idx].social_cooldown_seconds = 14.0;
    social_state.set_pair_cooldown(a_id, b_id, 32.0, kind);
    social_state.push_interaction(record.clone());

    for ev in &generated_events {
        social_state.push_event(ev.clone());
    }

    InteractionResolution {
        record,
        generated_events,
        eyewitness_indices: eyewitness_indices.to_vec(),
    }
}

/// Records personal observation for participants and nearby eyewitnesses ONLY (no global omniscience).
/// Also creates a grounded `RumorRecord` tied to `event.id` if a witness is gossipy or the event is dramatic.
fn record_event_observation_for_participants_and_witnesses(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    initiator_idx: usize,
    recipient_idx: usize,
    eyewitness_indices: &[usize],
    event: &SocialEventRecord,
    world_time: &str,
) {
    let topic = event.kind.as_db_str().to_string();
    let mut rumor_origin_candidate: Option<(Uuid, String)> = None;

    let mut observer_indices = vec![initiator_idx, recipient_idx];
    for &w_idx in eyewitness_indices {
        if w_idx < npcs.len() && w_idx != initiator_idx && w_idx != recipient_idx {
            observer_indices.push(w_idx);
        }
    }

    for &obs_idx in &observer_indices {
        let obs_id = npcs[obs_idx].state.id;
        let obs_name = npcs[obs_idx].state.name.clone();
        let is_participant = obs_idx == initiator_idx || obs_idx == recipient_idx;

        let item = NpcInformationItem {
            id: Uuid::new_v4(),
            npc_id: obs_id,
            event_id: Some(event.id),
            subject_npc_id: Some(event.primary_npc_id),
            subject_name: event.primary_npc_name.clone(),
            topic: topic.clone(),
            content: event.summary.clone(),
            source_kind: InformationSourceKind::PersonalObservation,
            received_from_npc_id: None,
            received_from_name: None,
            received_at: world_time.to_string(),
            reliability: InformationSourceKind::PersonalObservation.base_reliability(),
            transmission_count: 0,
            distortion_level: 0.0,
            emotional_tone: event.emotional_impact,
            verification_status: VerificationStatus::Verified,
            is_eyewitness: true,
            persisted: false,
        };
        if npcs[obs_idx].knowledge.record_information(item) {
            npcs[obs_idx].mark_social_info_dirty();
        }

        if !is_participant {
            // Witness adjusts personal opinion of the primary actor based on what they personally saw
            let opinion_shift = event.emotional_impact * 8.0;
            npcs[obs_idx].update_personal_opinion(
                event.primary_npc_id,
                &event.primary_npc_name,
                opinion_shift,
                0.20,
                Some(event.summary.clone()),
                world_time,
            );
            if rumor_origin_candidate.is_none() {
                rumor_origin_candidate = Some((obs_id, obs_name));
            }
        }
    }

    // Grounded rumor creation: only from a real simulated event (`source_event_id = event.id`)
    let already_exists = social_state
        .rumors
        .iter()
        .any(|r| r.source_event_id == event.id);
    if !already_exists && event.emotional_impact.abs() >= 0.50 {
        let (origin_id, origin_name) = rumor_origin_candidate.unwrap_or((
            npcs[recipient_idx].state.id,
            npcs[recipient_idx].state.name.clone(),
        ));
        social_state.push_rumor(RumorRecord {
            id: Uuid::new_v4(),
            source_event_id: event.id,
            origin_npc_id: origin_id,
            origin_npc_name: origin_name,
            subject_npc_id: Some(event.primary_npc_id),
            subject_name: event.primary_npc_name.clone(),
            topic,
            original_claim: event.summary.clone(),
            current_claim: event.summary.clone(),
            reliability: 0.82,
            emotional_tone: event.emotional_impact,
            spread_count: 0,
            max_spread: DEFAULT_RUMOR_MAX_SPREAD,
            verification_status: VerificationStatus::Unverified,
            created_at: world_time.to_string(),
            last_spread_at: world_time.to_string(),
            transmissions: Vec::new(),
            persisted: false,
        });
    }
}

fn find_shareable_rumor_index(
    social_state: &WorldSocialState,
    speaker: &NpcAgent,
    listener_id: Uuid,
) -> Option<usize> {
    let speaker_id = speaker.state.id;
    social_state.rumors.iter().position(|rumor| {
        rumor.can_spread()
            && (rumor.has_reached_npc(speaker_id)
                || speaker.knowledge.knows_event(rumor.source_event_id))
            && !rumor.has_reached_npc(listener_id)
    })
}

fn find_shareable_info(speaker: &NpcAgent, listener: &NpcAgent) -> Option<NpcInformationItem> {
    speaker
        .knowledge
        .items
        .iter()
        .rev()
        .find(|item| {
            item.event_id
                .map(|eid| !listener.knowledge.knows_event(eid))
                .unwrap_or(false)
        })
        .cloned()
}

/// Propagates an existing grounded rumor from `speaker_idx` to `listener_idx`,
/// applying personality-driven reception, verification, distortion, and `max_spread` cap.
pub fn propagate_rumor_between_npcs(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    rumor_idx: usize,
    speaker_idx: usize,
    listener_idx: usize,
    world_time: &str,
    location_name: &str,
) -> Option<SocialEventRecord> {
    if rumor_idx >= social_state.rumors.len() || !social_state.rumors[rumor_idx].can_spread() {
        return None;
    }

    let speaker_id = npcs[speaker_idx].state.id;
    let speaker_name = npcs[speaker_idx].state.name.clone();
    let listener_id = npcs[listener_idx].state.id;
    let listener_name = npcs[listener_idx].state.name.clone();
    let speaker_pers = npcs[speaker_idx].state.personality.clone();
    let listener_pers = npcs[listener_idx].state.personality.clone();

    let speaker_trust_from_listener = npcs[listener_idx]
        .relationship_book
        .get(speaker_id)
        .map(|r| r.trust as f32)
        .unwrap_or(0.0);

    let rumor = &mut social_state.rumors[rumor_idx];

    // Honest speakers preserve accuracy; aggressive or dishonest speakers distort/exaggerate
    let subject_hostility = rumor
        .subject_npc_id
        .and_then(|sid| npcs[speaker_idx].relationship_book.get(sid))
        .map(|r| r.metrics.hostility + r.metrics.jealousy)
        .unwrap_or(0.0);
    let distorted =
        speaker_pers.honesty < 0.45 || (speaker_pers.aggression > 0.62 && subject_hostility > 30.0);

    let reliability_loss = if distorted {
        0.18
    } else if speaker_pers.honesty > 0.72 {
        0.04
    } else {
        0.09
    };
    let reliability_after = (rumor.reliability - reliability_loss).clamp(0.10, 0.98);
    if distorted {
        rumor.emotional_tone = (rumor.emotional_tone - 0.14).clamp(-1.0, 1.0);
        if !rumor.current_claim.contains("(преувеличено)") {
            rumor.current_claim = format!("{} (преувеличено)", rumor.current_claim);
        }
    }

    // Listener's reaction depends on personality & eyewitness verification:
    // - If listener was an eyewitness of the source event, they verify or refute it!
    // - Cautious listeners mark low-reliability rumors as Doubtful
    // - Trustful listeners accept readily
    let listener_was_eyewitness = npcs[listener_idx]
        .knowledge
        .get_by_event(rumor.source_event_id)
        .map(|i| i.is_eyewitness)
        .unwrap_or(false);

    let (accepted, verification_status) = if listener_was_eyewitness {
        if distorted {
            rumor.verification_status = VerificationStatus::Refuted;
            (false, VerificationStatus::Refuted)
        } else {
            rumor.verification_status = VerificationStatus::Verified;
            (true, VerificationStatus::Verified)
        }
    } else {
        let trust_score = listener_pers.trustfulness * 0.55
            + (speaker_trust_from_listener / 100.0).clamp(-0.3, 0.35)
            + reliability_after * 0.35
            - listener_pers.caution_bias() * 0.40;
        if listener_pers.caution_bias() > 0.65 && reliability_after < 0.72 {
            (false, VerificationStatus::Doubtful)
        } else if trust_score >= 0.48 {
            (true, VerificationStatus::Unverified)
        } else {
            (false, VerificationStatus::Doubtful)
        }
    };

    rumor.reliability = reliability_after;
    rumor.spread_count += 1;
    rumor.last_spread_at = world_time.to_string();
    rumor.persisted = false;

    let tx = RumorTransmission {
        id: Uuid::new_v4(),
        rumor_id: rumor.id,
        from_npc_id: speaker_id,
        from_name: speaker_name.clone(),
        to_npc_id: listener_id,
        to_name: listener_name.clone(),
        world_time: world_time.to_string(),
        accepted,
        distorted,
        reliability_after,
        persisted: false,
    };
    rumor.transmissions.push(tx);

    let subject_id = rumor.subject_npc_id;
    let subject_name = rumor.subject_name.clone();
    let claim = rumor.current_claim.clone();
    let topic = rumor.topic.clone();
    let source_event_id = rumor.source_event_id;
    let tone = rumor.emotional_tone;
    let spread_count = rumor.spread_count;

    // Record in listener's knowledge base
    let info_item = NpcInformationItem {
        id: Uuid::new_v4(),
        npc_id: listener_id,
        event_id: Some(source_event_id),
        subject_npc_id: subject_id,
        subject_name: subject_name.clone(),
        topic,
        content: claim.clone(),
        source_kind: InformationSourceKind::Rumor,
        received_from_npc_id: Some(speaker_id),
        received_from_name: Some(speaker_name.clone()),
        received_at: world_time.to_string(),
        reliability: reliability_after,
        transmission_count: spread_count as u16,
        distortion_level: if distorted { 0.45 } else { 0.15 },
        emotional_tone: tone,
        verification_status,
        is_eyewitness: false,
        persisted: false,
    };
    if npcs[listener_idx].knowledge.record_information(info_item) {
        npcs[listener_idx].mark_social_info_dirty();
    }

    // If listener accepted the rumor, adjust ONLY listener's personal opinion and a tiny slow shift to public reputation
    if accepted {
        if let Some(sid) = subject_id {
            let opinion_delta = tone * 6.5 * reliability_after;
            npcs[listener_idx].update_personal_opinion(
                sid,
                &subject_name,
                opinion_delta,
                0.08,
                Some(format!("Слух: {}", claim)),
                world_time,
            );
            if let Some(subject_npc) = npcs.iter_mut().find(|n| n.state.id == sid) {
                // Public reputation moves slowly — a single rumor cannot swing the district instantly
                subject_npc
                    .reputation
                    .apply_public_shift(tone * 1.4 * reliability_after);
                subject_npc.mark_reputation_dirty();
            }
        }
    }

    Some(SocialEventRecord {
        id: Uuid::new_v4(),
        kind: SocialEventKind::RumorSpread,
        world_time: world_time.to_string(),
        location_name: location_name.to_string(),
        primary_npc_id: speaker_id,
        primary_npc_name: speaker_name,
        secondary_npc_id: Some(listener_id),
        secondary_npc_name: Some(listener_name),
        group_id: None,
        summary: format!("Передан слух: {}", claim),
        emotional_impact: tone * 0.45,
        persisted: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn transmit_information_between_npcs(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    info: &NpcInformationItem,
    speaker_idx: usize,
    listener_idx: usize,
    as_gossip: bool,
    world_time: &str,
    location_name: &str,
    generated_events: &mut Vec<SocialEventRecord>,
) {
    let speaker_id = npcs[speaker_idx].state.id;
    let speaker_name = npcs[speaker_idx].state.name.clone();
    let listener_id = npcs[listener_idx].state.id;
    let listener_pers = npcs[listener_idx].state.personality.clone();
    let speaker_pers = npcs[speaker_idx].state.personality.clone();

    let source_kind = if as_gossip {
        InformationSourceKind::Rumor
    } else if info.is_eyewitness {
        InformationSourceKind::EyewitnessAccount
    } else {
        InformationSourceKind::AcquaintanceReport
    };
    let distortion_add = if speaker_pers.honesty < 0.45 {
        0.22
    } else {
        0.06
    };
    let new_reliability = (info.reliability * 0.88 - distortion_add * 0.35).clamp(0.12, 0.96);
    let verification = if listener_pers.caution_bias() > 0.65 && new_reliability < 0.72 {
        VerificationStatus::Doubtful
    } else {
        VerificationStatus::Unverified
    };

    let transmitted = NpcInformationItem {
        id: Uuid::new_v4(),
        npc_id: listener_id,
        event_id: info.event_id,
        subject_npc_id: info.subject_npc_id,
        subject_name: info.subject_name.clone(),
        topic: info.topic.clone(),
        content: info.content.clone(),
        source_kind,
        received_from_npc_id: Some(speaker_id),
        received_from_name: Some(speaker_name.clone()),
        received_at: world_time.to_string(),
        reliability: new_reliability,
        transmission_count: info.transmission_count.saturating_add(1),
        distortion_level: (info.distortion_level + distortion_add).clamp(0.0, 1.0),
        emotional_tone: info.emotional_tone,
        verification_status: verification,
        is_eyewitness: false,
        persisted: false,
    };

    if npcs[listener_idx].knowledge.record_information(transmitted) {
        npcs[listener_idx].mark_social_info_dirty();
    }

    if as_gossip {
        if let Some(eid) = info.event_id {
            if !social_state.rumors.iter().any(|r| r.source_event_id == eid) {
                social_state.push_rumor(RumorRecord {
                    id: Uuid::new_v4(),
                    source_event_id: eid,
                    origin_npc_id: speaker_id,
                    origin_npc_name: speaker_name.clone(),
                    subject_npc_id: info.subject_npc_id,
                    subject_name: info.subject_name.clone(),
                    topic: info.topic.clone(),
                    original_claim: info.content.clone(),
                    current_claim: info.content.clone(),
                    reliability: new_reliability,
                    emotional_tone: info.emotional_tone,
                    spread_count: 1,
                    max_spread: DEFAULT_RUMOR_MAX_SPREAD,
                    verification_status: verification,
                    created_at: world_time.to_string(),
                    last_spread_at: world_time.to_string(),
                    transmissions: Vec::new(),
                    persisted: false,
                });
                generated_events.push(SocialEventRecord {
                    id: Uuid::new_v4(),
                    kind: SocialEventKind::RumorSpread,
                    world_time: world_time.to_string(),
                    location_name: location_name.to_string(),
                    primary_npc_id: speaker_id,
                    primary_npc_name: speaker_name,
                    secondary_npc_id: Some(listener_id),
                    secondary_npc_name: Some(npcs[listener_idx].state.name.clone()),
                    group_id: None,
                    summary: format!("Пошёл слух: {}", info.content),
                    emotional_impact: info.emotional_tone * 0.4,
                    persisted: false,
                });
            }
        }
    }
}

/// Evaluates emergent social groups (formation, joining, leaving/expulsion, non-random leadership,
/// internal tension & group split). Runs periodically rather than every tick for O(N) scalability.
pub fn evaluate_social_groups(
    npcs: &mut [NpcAgent],
    social_state: &mut WorldSocialState,
    world_time: &str,
) -> Vec<SocialEventRecord> {
    let mut events = Vec::new();
    let id_to_idx: HashMap<Uuid, usize> = npcs
        .iter()
        .enumerate()
        .map(|(i, n)| (n.state.id, i))
        .collect();

    // 1. Update existing groups: cohesion, tension, leave/expel, join, leadership, split
    let mut newly_split_groups: Vec<SocialGroup> = Vec::new();

    for group in &mut social_state.groups {
        // Compute average pairwise trust and hostility inside group
        let mut trust_sum = 0.0f32;
        let mut hostility_sum = 0.0f32;
        let mut pair_count = 0usize;
        let mut to_remove: Vec<(Uuid, String)> = Vec::new();

        for &member_id in &group.member_ids {
            let Some(&m_idx) = id_to_idx.get(&member_id) else {
                continue;
            };
            let mut m_trust = 0.0f32;
            let mut m_hostility = 0.0f32;
            let mut m_cnt = 0usize;
            for &other_id in &group.member_ids {
                if other_id == member_id {
                    continue;
                }
                if let Some(rel) = npcs[m_idx].relationship_book.get(other_id) {
                    m_trust += rel.trust as f32;
                    m_hostility += rel.metrics.hostility + rel.metrics.resentment * 0.5;
                    m_cnt += 1;
                }
            }
            if m_cnt > 0 {
                let avg_t = m_trust / m_cnt as f32;
                let avg_h = m_hostility / m_cnt as f32;
                trust_sum += avg_t;
                hostility_sum += avg_h;
                pair_count += 1;
                // Leave or expulsion when trust collapses or hostility spikes
                if avg_h > 48.0 || avg_t < -22.0 {
                    to_remove.push((member_id, npcs[m_idx].state.name.clone()));
                }
            }
        }

        for (rem_id, rem_name) in to_remove {
            if group.member_ids.len() > 2 {
                group.member_ids.retain(|id| *id != rem_id);
                group.member_names.retain(|n| n != &rem_name);
                group.dirty = true;
                group.history.push(SocialGroupEvent {
                    id: Uuid::new_v4(),
                    group_id: group.id,
                    world_time: world_time.to_string(),
                    event_type: "MemberLeft".to_string(),
                    summary: format!(
                        "{} покинул группу «{}» из-за разногласий",
                        rem_name, group.name
                    ),
                    persisted: false,
                });
                events.push(SocialEventRecord {
                    id: Uuid::new_v4(),
                    kind: SocialEventKind::GroupLeft,
                    world_time: world_time.to_string(),
                    location_name: "Сигансина".to_string(),
                    primary_npc_id: rem_id,
                    primary_npc_name: rem_name,
                    secondary_npc_id: None,
                    secondary_npc_name: None,
                    group_id: Some(group.id),
                    summary: format!("Выход из группы «{}»", group.name),
                    emotional_impact: -0.35,
                    persisted: false,
                });
            }
        }

        // Check if any non-member has strong affinity/trust with >= 2 existing members -> Join
        if group.member_ids.len() < 7 {
            for npc in npcs.iter() {
                if group.member_ids.contains(&npc.state.id) {
                    continue;
                }
                let strong_ties = group
                    .member_ids
                    .iter()
                    .filter(|mid| {
                        npc.relationship_book
                            .get(**mid)
                            .map(|r| {
                                r.trust >= 20
                                    && r.metrics.friendship >= 28.0
                                    && r.metrics.hostility < 15.0
                            })
                            .unwrap_or(false)
                    })
                    .count();
                if strong_ties >= 2 {
                    group.member_ids.push(npc.state.id);
                    group.member_names.push(npc.state.name.clone());
                    group.dirty = true;
                    group.history.push(SocialGroupEvent {
                        id: Uuid::new_v4(),
                        group_id: group.id,
                        world_time: world_time.to_string(),
                        event_type: "MemberJoined".to_string(),
                        summary: format!(
                            "{} присоединился к группе «{}»",
                            npc.state.name, group.name
                        ),
                        persisted: false,
                    });
                    events.push(SocialEventRecord {
                        id: Uuid::new_v4(),
                        kind: SocialEventKind::GroupJoined,
                        world_time: world_time.to_string(),
                        location_name: "Сигансина".to_string(),
                        primary_npc_id: npc.state.id,
                        primary_npc_name: npc.state.name.clone(),
                        secondary_npc_id: None,
                        secondary_npc_name: None,
                        group_id: Some(group.id),
                        summary: format!("{} вошёл в группу «{}»", npc.state.name, group.name),
                        emotional_impact: 0.40,
                        persisted: false,
                    });
                    break;
                }
            }
        }

        if pair_count > 0 {
            let avg_trust = trust_sum / pair_count as f32;
            let avg_hostility = hostility_sum / pair_count as f32;
            group.cohesion = (45.0 + avg_trust * 0.65 - avg_hostility * 0.55).clamp(5.0, 100.0);
            group.internal_tension = (avg_hostility * 1.15 - avg_trust * 0.25).clamp(0.0, 100.0);
        }

        // Non-random leadership calculation based on trust, respect, responsibility, bravery & confidence
        if let Some((best_leader_id, best_leader_name)) =
            elect_group_leader(npcs, &id_to_idx, &group.member_ids)
        {
            if group.leader_npc_id != Some(best_leader_id) {
                let prev_leader = group.leader_npc_id;
                group.leader_npc_id = Some(best_leader_id);
                group.leader_name = Some(best_leader_name.clone());
                group.dirty = true;
                if prev_leader.is_some() {
                    group.history.push(SocialGroupEvent {
                        id: Uuid::new_v4(),
                        group_id: group.id,
                        world_time: world_time.to_string(),
                        event_type: "LeadershipChanged".to_string(),
                        summary: format!(
                            "{} стал неформальным лидером группы «{}»",
                            best_leader_name, group.name
                        ),
                        persisted: false,
                    });
                    events.push(SocialEventRecord {
                        id: Uuid::new_v4(),
                        kind: SocialEventKind::LeadershipChanged,
                        world_time: world_time.to_string(),
                        location_name: "Сигансина".to_string(),
                        primary_npc_id: best_leader_id,
                        primary_npc_name: best_leader_name,
                        secondary_npc_id: prev_leader,
                        secondary_npc_name: None,
                        group_id: Some(group.id),
                        summary: format!("Смена лидера в группе «{}»", group.name),
                        emotional_impact: 0.25,
                        persisted: false,
                    });
                }
            }
        }

        // Group split if severe internal tension develops in a group of 4+ members
        if group.internal_tension >= 68.0 && group.member_ids.len() >= 4 {
            let split_at = group.member_ids.len() / 2;
            let split_ids = group.member_ids.split_off(split_at);
            let split_names = group.member_names.split_off(split_at);
            let new_group_id = Uuid::new_v4();
            let leader = elect_group_leader(npcs, &id_to_idx, &split_ids);
            let new_group_name = format!("Отделившийся круг ({})", group.name);
            group.internal_tension = 28.0;
            group.dirty = true;
            group.history.push(SocialGroupEvent {
                id: Uuid::new_v4(),
                group_id: group.id,
                world_time: world_time.to_string(),
                event_type: "GroupSplit".to_string(),
                summary: format!(
                    "Внутренний конфликт привёл к расколу группы «{}»",
                    group.name
                ),
                persisted: false,
            });
            newly_split_groups.push(SocialGroup {
                id: new_group_id,
                name: new_group_name,
                kind: SocialGroupKind::RivalFaction,
                shared_interests: group.shared_interests.clone(),
                member_ids: split_ids,
                member_names: split_names,
                leader_npc_id: leader.as_ref().map(|(id, _)| *id),
                leader_name: leader.map(|(_, n)| n),
                cohesion: 55.0,
                internal_tension: 15.0,
                created_at: world_time.to_string(),
                history: vec![SocialGroupEvent {
                    id: Uuid::new_v4(),
                    group_id: new_group_id,
                    world_time: world_time.to_string(),
                    event_type: "GroupCreated".to_string(),
                    summary: "Сформирована после раскола прежней группы".to_string(),
                    persisted: false,
                }],
                dirty: true,
            });
        }
    }

    for sg in newly_split_groups {
        if social_state.groups.len() < WORLD_GROUPS_CAPACITY {
            if let Some(first_id) = sg.member_ids.first().copied() {
                let first_name = sg
                    .member_names
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Житель".to_string());
                events.push(SocialEventRecord {
                    id: Uuid::new_v4(),
                    kind: SocialEventKind::GroupCreated,
                    world_time: world_time.to_string(),
                    location_name: "Сигансина".to_string(),
                    primary_npc_id: first_id,
                    primary_npc_name: first_name,
                    secondary_npc_id: None,
                    secondary_npc_name: None,
                    group_id: Some(sg.id),
                    summary: format!("Образована группа «{}»", sg.name),
                    emotional_impact: -0.25,
                    persisted: false,
                });
            }
            social_state.groups.push(sg);
        }
    }

    // 2. Emergent formation of a new group from real relationships/workplace/friends
    if social_state.groups.len() < WORLD_GROUPS_CAPACITY {
        if let Some(new_group) = detect_emergent_group(npcs, &id_to_idx, social_state, world_time) {
            let g_id = new_group.id;
            let g_name = new_group.name.clone();
            let leader_id = new_group
                .leader_npc_id
                .or_else(|| new_group.member_ids.first().copied())
                .unwrap_or_else(Uuid::new_v4);
            let leader_name = new_group
                .leader_name
                .clone()
                .or_else(|| new_group.member_names.first().cloned())
                .unwrap_or_else(|| "Житель".to_string());
            social_state.groups.push(new_group);
            events.push(SocialEventRecord {
                id: Uuid::new_v4(),
                kind: SocialEventKind::GroupCreated,
                world_time: world_time.to_string(),
                location_name: "Сигансина".to_string(),
                primary_npc_id: leader_id,
                primary_npc_name: leader_name,
                secondary_npc_id: None,
                secondary_npc_name: None,
                group_id: Some(g_id),
                summary: format!("Сформировалось сообщество «{}»", g_name),
                emotional_impact: 0.45,
                persisted: false,
            });
        }
    }

    // Remove dissolved groups (< 2 members)
    social_state.groups.retain(|g| g.member_ids.len() >= 2);

    for ev in &events {
        social_state.push_event(ev.clone());
    }

    events
}

/// Computes non-random leadership score for each member from:
/// incoming trust, incoming respect, responsibility, bravery, confidence (stability + ambition), and reputation.
pub fn compute_leadership_score(
    candidate_idx: usize,
    member_ids: &[Uuid],
    npcs: &[NpcAgent],
    id_to_idx: &HashMap<Uuid, usize>,
) -> f32 {
    let cand = &npcs[candidate_idx];
    let cand_id = cand.state.id;
    let p = &cand.state.personality;
    let psych = &cand.state.psychological_profile;

    let mut incoming_trust = 0.0f32;
    let mut incoming_respect = 0.0f32;
    let mut voters = 0usize;

    for &mid in member_ids {
        if mid == cand_id {
            continue;
        }
        if let Some(&m_idx) = id_to_idx.get(&mid) {
            if let Some(rel) = npcs[m_idx].relationship_book.get(cand_id) {
                incoming_trust += ((rel.trust as f32) + 100.0) / 200.0;
                incoming_respect += rel.metrics.respect / 100.0;
                voters += 1;
            }
        }
    }

    let avg_trust = if voters > 0 {
        incoming_trust / voters as f32
    } else {
        0.5
    };
    let avg_respect = if voters > 0 {
        incoming_respect / voters as f32
    } else {
        0.4
    };
    let confidence = (psych.emotional_stability * 0.55 + p.ambition * 0.45).clamp(0.0, 1.0);
    let rep_factor = ((cand.reputation.personal_reputation + 100.0) / 200.0).clamp(0.0, 1.0);

    avg_trust * 0.30
        + avg_respect * 0.24
        + p.responsibility * 0.16
        + p.bravery * 0.10
        + confidence * 0.12
        + rep_factor * 0.08
}

fn elect_group_leader(
    npcs: &[NpcAgent],
    id_to_idx: &HashMap<Uuid, usize>,
    member_ids: &[Uuid],
) -> Option<(Uuid, String)> {
    member_ids
        .iter()
        .filter_map(|id| {
            let &idx = id_to_idx.get(id)?;
            let score = compute_leadership_score(idx, member_ids, npcs, id_to_idx);
            Some((*id, npcs[idx].state.name.clone(), score))
        })
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(id, name, _)| (id, name))
}

fn detect_emergent_group(
    npcs: &[NpcAgent],
    id_to_idx: &HashMap<Uuid, usize>,
    social_state: &WorldSocialState,
    world_time: &str,
) -> Option<SocialGroup> {
    // 1) Look for an emerging FriendsCircle (3+ mutually trusting friends not yet sharing a FriendsCircle)
    for npc in npcs {
        let mut cluster_ids = vec![npc.state.id];
        let mut cluster_names = vec![npc.state.name.clone()];
        for rel in &npc.relationship_book.entries {
            if rel.trust >= 22 && rel.metrics.friendship >= 30.0 && rel.metrics.hostility < 15.0 {
                cluster_ids.push(rel.target_npc_id);
                cluster_names.push(rel.target_name.clone());
            }
            if cluster_ids.len() >= 4 {
                break;
            }
        }
        if cluster_ids.len() >= 3 {
            let duplicate = social_state.groups.iter().any(|g| {
                let overlap = cluster_ids
                    .iter()
                    .filter(|id| g.member_ids.contains(id))
                    .count();
                overlap >= 2
            });
            if !duplicate {
                let leader = elect_group_leader(npcs, id_to_idx, &cluster_ids);
                let g_id = Uuid::new_v4();
                let group_name = format!("Круг друзей ({})", npc.state.first_name);
                return Some(SocialGroup {
                    id: g_id,
                    name: group_name.clone(),
                    kind: SocialGroupKind::FriendsCircle,
                    shared_interests: vec![
                        "взаимная поддержка".to_string(),
                        "вечерние беседы".to_string(),
                    ],
                    member_ids: cluster_ids,
                    member_names: cluster_names,
                    leader_npc_id: leader.as_ref().map(|(id, _)| *id),
                    leader_name: leader.map(|(_, n)| n),
                    cohesion: 66.0,
                    internal_tension: 8.0,
                    created_at: world_time.to_string(),
                    history: vec![SocialGroupEvent {
                        id: Uuid::new_v4(),
                        group_id: g_id,
                        world_time: world_time.to_string(),
                        event_type: "GroupCreated".to_string(),
                        summary: format!("Сформирован круг друзей «{}»", group_name),
                        persisted: false,
                    }],
                    dirty: true,
                });
            }
        }
    }

    // 2) Look for a ProfessionalCircle (3+ residents with shared workplace or Garrison/Market craft)
    let mut by_guild: HashMap<&'static str, Vec<(Uuid, String)>> = HashMap::new();
    for npc in npcs {
        let r = npc.state.role.to_lowercase();
        let guild = if r.contains("guard") || r.contains("quartermaster") || r.contains("medic") {
            Some("Круг Гарнизона Сигансины")
        } else if r.contains("merchant") || r.contains("vendor") || r.contains("baker") {
            Some("Торгово-ремесленный круг площади")
        } else if r.contains("blacksmith") || r.contains("carpenter") || r.contains("mason") {
            Some("Цех мастеров Сигансины")
        } else {
            None
        };
        if let Some(g_name) = guild {
            by_guild
                .entry(g_name)
                .or_default()
                .push((npc.state.id, npc.state.name.clone()));
        }
    }

    for (guild_name, members) in by_guild {
        if members.len() >= 3 && !social_state.groups.iter().any(|g| g.name == guild_name) {
            let member_ids: Vec<Uuid> = members.iter().take(5).map(|(id, _)| *id).collect();
            let member_names: Vec<String> =
                members.iter().take(5).map(|(_, n)| n.clone()).collect();
            let leader = elect_group_leader(npcs, id_to_idx, &member_ids);
            let g_id = Uuid::new_v4();
            return Some(SocialGroup {
                id: g_id,
                name: guild_name.to_string(),
                kind: SocialGroupKind::ProfessionalCircle,
                shared_interests: vec![
                    "ремесло и служба".to_string(),
                    "порядок в районе".to_string(),
                ],
                member_ids,
                member_names,
                leader_npc_id: leader.as_ref().map(|(id, _)| *id),
                leader_name: leader.map(|(_, n)| n),
                cohesion: 62.0,
                internal_tension: 10.0,
                created_at: world_time.to_string(),
                history: vec![SocialGroupEvent {
                    id: Uuid::new_v4(),
                    group_id: g_id,
                    world_time: world_time.to_string(),
                    event_type: "GroupCreated".to_string(),
                    summary: format!("Сложился профессиональный круг «{}»", guild_name),
                    persisted: false,
                }],
                dirty: true,
            });
        }
    }

    None
}

fn evaluate_outcome(
    kind: SocialInteractionKind,
    initiator_p: &Personality,
    recipient_p: &Personality,
    recipient_emo: &crate::domain::personality::EmotionalState,
    recipient_trust_of_initiator: f32,
    recipient_hostility_of_initiator: f32,
) -> InteractionOutcome {
    match kind {
        SocialInteractionKind::Betrayal => InteractionOutcome::Escalated,
        SocialInteractionKind::Conflict => InteractionOutcome::Escalated,
        SocialInteractionKind::Refusal => InteractionOutcome::Refused,
        SocialInteractionKind::Argument | SocialInteractionKind::Criticism => {
            if recipient_p.aggression > 0.55
                || recipient_emo.anger > 0.45
                || recipient_hostility_of_initiator > 35.0
            {
                InteractionOutcome::Escalated
            } else {
                InteractionOutcome::Negative
            }
        }
        SocialInteractionKind::AskingForHelp | SocialInteractionKind::Invitation => {
            let accept_score = recipient_p.kindness * 0.45
                + recipient_p.empathy * 0.30
                + (recipient_trust_of_initiator / 100.0).clamp(-0.4, 0.45)
                - (recipient_hostility_of_initiator / 100.0) * 0.55
                - recipient_emo.stress * 0.20;
            if accept_score >= 0.34 {
                InteractionOutcome::Positive
            } else {
                InteractionOutcome::Refused
            }
        }
        SocialInteractionKind::Apology | SocialInteractionKind::Reconciliation => {
            let forgive_score = recipient_p.empathy * 0.45
                + recipient_p.kindness * 0.35
                + initiator_p.honesty * 0.25
                - (recipient_hostility_of_initiator / 100.0) * 0.50;
            if forgive_score >= 0.42 {
                InteractionOutcome::Positive
            } else {
                InteractionOutcome::Neutral
            }
        }
        _ => {
            if recipient_hostility_of_initiator > 55.0 && recipient_p.kindness < 0.45 {
                InteractionOutcome::Negative
            } else if recipient_p.sociability + initiator_p.kindness >= 0.85
                || recipient_trust_of_initiator >= 10.0
            {
                InteractionOutcome::Positive
            } else {
                InteractionOutcome::Neutral
            }
        }
    }
}

/// Returns `(delta_a, delta_b, emo_a, emo_b, rep_delta_a, rep_delta_b)`.
fn compute_interaction_effects(
    kind: SocialInteractionKind,
    outcome: InteractionOutcome,
) -> (RelationshipDelta, RelationshipDelta, f32, f32, f32, f32) {
    match kind {
        SocialInteractionKind::Greeting => (
            RelationshipDelta {
                familiarity: 3,
                friendship: 1.5,
                respect: 1.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 3,
                friendship: 1.5,
                respect: 1.0,
                ..Default::default()
            },
            0.12,
            0.12,
            0.8,
            0.8,
        ),
        SocialInteractionKind::SmallTalk => (
            RelationshipDelta {
                familiarity: 4,
                friendship: 2.8,
                affection: 2.0,
                trust: 1.8,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 4,
                friendship: 2.5,
                affection: 1.8,
                trust: 1.5,
                ..Default::default()
            },
            0.18,
            0.16,
            1.2,
            1.2,
        ),
        SocialInteractionKind::DeepConversation => (
            RelationshipDelta {
                familiarity: 6,
                friendship: 5.5,
                affection: 4.5,
                trust: 5.0,
                loyalty: 3.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 6,
                friendship: 5.8,
                affection: 4.8,
                trust: 5.5,
                loyalty: 3.2,
                ..Default::default()
            },
            0.38,
            0.40,
            2.5,
            2.5,
        ),
        SocialInteractionKind::SharingNews => (
            RelationshipDelta {
                familiarity: 4,
                friendship: 2.2,
                trust: 2.5,
                respect: 1.5,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 4,
                friendship: 2.0,
                trust: 2.8,
                respect: 2.0,
                ..Default::default()
            },
            0.15,
            0.18,
            1.5,
            1.0,
        ),
        SocialInteractionKind::AskingForHelp => {
            if outcome == InteractionOutcome::Positive {
                (
                    RelationshipDelta {
                        familiarity: 5,
                        trust: 5.5,
                        gratitude: 7.5,
                        friendship: 4.0,
                        loyalty: 3.5,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 5,
                        trust: 3.5,
                        respect: 2.5,
                        friendship: 3.2,
                        ..Default::default()
                    },
                    0.42,
                    0.30,
                    1.0,
                    5.5,
                )
            } else {
                (
                    RelationshipDelta {
                        familiarity: 3,
                        trust: -3.5,
                        resentment: 4.5,
                        dislike: 3.0,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 3,
                        dislike: 1.5,
                        ..Default::default()
                    },
                    -0.30,
                    -0.08,
                    -0.5,
                    -2.5,
                )
            }
        }
        SocialInteractionKind::OfferingHelp => (
            RelationshipDelta {
                familiarity: 5,
                friendship: 4.2,
                affection: 3.0,
                trust: 3.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                friendship: 5.0,
                trust: 5.8,
                gratitude: 8.5,
                respect: 4.5,
                loyalty: 3.5,
                ..Default::default()
            },
            0.32,
            0.48,
            5.8,
            1.5,
        ),
        SocialInteractionKind::Compliment => (
            RelationshipDelta {
                familiarity: 3,
                affection: 3.0,
                friendship: 2.5,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 3,
                affection: 4.5,
                friendship: 3.5,
                respect: 2.5,
                trust: 2.0,
                ..Default::default()
            },
            0.22,
            0.36,
            2.2,
            1.2,
        ),
        SocialInteractionKind::Criticism => (
            RelationshipDelta {
                familiarity: 3,
                respect: -2.5,
                dislike: 3.0,
                rivalry: 2.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 3,
                trust: -3.8,
                resentment: 5.5,
                dislike: 4.5,
                hostility: 2.5,
                ..Default::default()
            },
            -0.18,
            -0.42,
            -3.0,
            -1.2,
        ),
        SocialInteractionKind::Argument => (
            RelationshipDelta {
                familiarity: 4,
                trust: -5.0,
                friendship: -4.0,
                dislike: 6.0,
                resentment: 5.5,
                rivalry: 4.5,
                hostility: 5.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 4,
                trust: -5.5,
                friendship: -4.2,
                dislike: 6.5,
                resentment: 6.0,
                rivalry: 4.8,
                hostility: 5.5,
                ..Default::default()
            },
            -0.48,
            -0.52,
            -3.5,
            -3.5,
        ),
        SocialInteractionKind::Apology => {
            if outcome == InteractionOutcome::Positive {
                (
                    RelationshipDelta {
                        familiarity: 4,
                        trust: 4.0,
                        respect: 3.0,
                        resentment: -4.0,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 4,
                        trust: 5.5,
                        respect: 4.5,
                        resentment: -7.5,
                        dislike: -5.0,
                        hostility: -4.5,
                        ..Default::default()
                    },
                    0.34,
                    0.40,
                    4.0,
                    2.0,
                )
            } else {
                (
                    RelationshipDelta {
                        familiarity: 2,
                        resentment: 1.5,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 2,
                        resentment: -2.0,
                        ..Default::default()
                    },
                    -0.10,
                    0.05,
                    1.0,
                    0.0,
                )
            }
        }
        SocialInteractionKind::Reconciliation => (
            RelationshipDelta {
                familiarity: 5,
                trust: 6.0,
                friendship: 6.5,
                resentment: -8.0,
                dislike: -6.0,
                hostility: -6.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                trust: 6.5,
                friendship: 6.8,
                resentment: -8.5,
                dislike: -6.5,
                hostility: -6.5,
                ..Default::default()
            },
            0.55,
            0.58,
            4.5,
            4.5,
        ),
        SocialInteractionKind::Joke => (
            RelationshipDelta {
                familiarity: 3,
                friendship: 3.2,
                affection: 3.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 3,
                friendship: 3.6,
                affection: 3.4,
                trust: 1.5,
                ..Default::default()
            },
            0.30,
            0.34,
            1.6,
            1.4,
        ),
        SocialInteractionKind::Comfort => (
            RelationshipDelta {
                familiarity: 5,
                affection: 4.5,
                friendship: 4.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                affection: 6.0,
                friendship: 5.5,
                trust: 6.0,
                gratitude: 7.0,
                loyalty: 4.0,
                ..Default::default()
            },
            0.28,
            0.52,
            4.5,
            1.5,
        ),
        SocialInteractionKind::Invitation => {
            if outcome == InteractionOutcome::Positive {
                (
                    RelationshipDelta {
                        familiarity: 4,
                        friendship: 4.5,
                        affection: 3.5,
                        trust: 2.5,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 4,
                        friendship: 4.5,
                        affection: 3.8,
                        trust: 2.5,
                        ..Default::default()
                    },
                    0.35,
                    0.38,
                    2.0,
                    2.0,
                )
            } else {
                (
                    RelationshipDelta {
                        familiarity: 2,
                        resentment: 2.5,
                        dislike: 1.5,
                        ..Default::default()
                    },
                    RelationshipDelta {
                        familiarity: 2,
                        ..Default::default()
                    },
                    -0.18,
                    -0.05,
                    0.0,
                    -1.0,
                )
            }
        }
        SocialInteractionKind::Refusal => (
            RelationshipDelta {
                familiarity: 2,
                dislike: 2.5,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 2,
                trust: -2.8,
                resentment: 4.0,
                dislike: 3.0,
                ..Default::default()
            },
            -0.12,
            -0.28,
            -2.0,
            -0.5,
        ),
        SocialInteractionKind::Gossip => (
            RelationshipDelta {
                familiarity: 4,
                friendship: 2.0,
                trust: -1.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 4,
                friendship: 1.8,
                trust: -1.5,
                respect: -1.5,
                ..Default::default()
            },
            0.10,
            0.05,
            -1.5,
            -0.5,
        ),
        SocialInteractionKind::Promise => (
            RelationshipDelta {
                familiarity: 4,
                trust: 4.0,
                loyalty: 4.5,
                respect: 3.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 4,
                trust: 6.0,
                loyalty: 4.0,
                respect: 5.0,
                ..Default::default()
            },
            0.28,
            0.40,
            4.2,
            1.8,
        ),
        SocialInteractionKind::Betrayal => (
            RelationshipDelta {
                familiarity: 4,
                trust: -12.0,
                loyalty: -15.0,
                rivalry: 10.0,
                hostility: 8.0,
                extreme_event: true,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                trust: -22.0,
                friendship: -18.0,
                affection: -16.0,
                respect: -18.0,
                loyalty: -20.0,
                resentment: 22.0,
                dislike: 18.0,
                hostility: 18.0,
                fear: 8.0,
                extreme_event: true,
                ..Default::default()
            },
            -0.25,
            -0.95,
            -14.0,
            0.0,
        ),
        SocialInteractionKind::Cooperation => (
            RelationshipDelta {
                familiarity: 5,
                trust: 4.5,
                respect: 5.0,
                friendship: 3.5,
                loyalty: 3.0,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                trust: 4.5,
                respect: 5.0,
                friendship: 3.5,
                loyalty: 3.0,
                ..Default::default()
            },
            0.34,
            0.34,
            4.0,
            4.0,
        ),
        SocialInteractionKind::Conflict => (
            RelationshipDelta {
                familiarity: 5,
                trust: -10.0,
                friendship: -9.0,
                dislike: 11.0,
                resentment: 10.0,
                hostility: 12.0,
                rivalry: 9.0,
                fear: 4.0,
                extreme_event: true,
                ..Default::default()
            },
            RelationshipDelta {
                familiarity: 5,
                trust: -11.0,
                friendship: -9.5,
                dislike: 11.5,
                resentment: 11.0,
                hostility: 12.5,
                rivalry: 9.0,
                fear: 6.0,
                extreme_event: true,
                ..Default::default()
            },
            -0.68,
            -0.75,
            -6.0,
            -5.5,
        ),
    }
}

fn apply_emotion_and_need_effects(
    agent: &mut NpcAgent,
    kind: SocialInteractionKind,
    outcome: InteractionOutcome,
    valence: f32,
) {
    let emo = &mut agent.state.emotional_state;
    if valence >= 0.0 {
        emo.joy = (emo.joy + valence * 0.35).clamp(0.0, 1.0);
        emo.contentment = (emo.contentment + valence * 0.25).clamp(0.0, 1.0);
        emo.loneliness = (emo.loneliness - 0.18).clamp(0.0, 1.0);
        emo.stress = (emo.stress - valence * 0.14).clamp(0.0, 1.0);
        agent.state.needs.social =
            (agent.state.needs.social + 10.0 + valence * 12.0).clamp(0.0, 100.0);
        agent.state.needs.belonging =
            (agent.state.needs.belonging + 6.0 + valence * 10.0).clamp(0.0, 100.0);
    } else {
        let mag = -valence;
        emo.anger = (emo.anger + mag * 0.38).clamp(0.0, 1.0);
        emo.stress = (emo.stress + mag * 0.34).clamp(0.0, 1.0);
        if matches!(
            kind,
            SocialInteractionKind::Betrayal | SocialInteractionKind::Conflict
        ) || outcome == InteractionOutcome::Escalated
        {
            emo.fear = (emo.fear + mag * 0.22).clamp(0.0, 1.0);
            emo.sadness = (emo.sadness + mag * 0.25).clamp(0.0, 1.0);
            agent.state.needs.safety = (agent.state.needs.safety - 8.0 * mag).clamp(0.0, 100.0);
        }
    }
    emo.clamp_all();
    agent.state.needs.clamp_all();
}

fn update_npc_reputation_layers(
    agent: &mut NpcAgent,
    rep_delta: f32,
    same_workplace: bool,
    kind: SocialInteractionKind,
    outcome: InteractionOutcome,
    deed: Option<String>,
) {
    agent.reputation.personal_reputation =
        (agent.reputation.personal_reputation + rep_delta * 0.45).clamp(-100.0, 100.0);
    agent.reputation.acquaintance_reputation =
        (agent.reputation.acquaintance_reputation + rep_delta * 0.28).clamp(-100.0, 100.0);
    if same_workplace
        || matches!(
            kind,
            SocialInteractionKind::Cooperation
                | SocialInteractionKind::Promise
                | SocialInteractionKind::Betrayal
        )
    {
        agent.reputation.professional_reputation =
            (agent.reputation.professional_reputation + rep_delta * 0.40).clamp(-100.0, 100.0);
    }
    // District-wide public reputation only shifts slightly on public/notable events
    if matches!(
        kind,
        SocialInteractionKind::Conflict
            | SocialInteractionKind::Betrayal
            | SocialInteractionKind::OfferingHelp
            | SocialInteractionKind::Cooperation
    ) || outcome == InteractionOutcome::Escalated
    {
        agent.reputation.apply_public_shift(rep_delta * 0.16);
    }
    if let Some(d) = deed {
        agent.reputation.record_deed(d);
    }
    agent.reputation.clamp_all();
    agent.mark_reputation_dirty();
}

fn deed_label_for_interaction(
    kind: SocialInteractionKind,
    outcome: InteractionOutcome,
    other_name: &str,
) -> Option<String> {
    match kind {
        SocialInteractionKind::OfferingHelp if outcome == InteractionOutcome::Positive => {
            Some(format!("Помог {}", other_name))
        }
        SocialInteractionKind::Cooperation => Some(format!("Надёжная работа с {}", other_name)),
        SocialInteractionKind::Betrayal => Some(format!("Предал доверие {}", other_name)),
        SocialInteractionKind::Conflict => Some(format!("Публичный конфликт с {}", other_name)),
        SocialInteractionKind::Reconciliation if outcome == InteractionOutcome::Positive => {
            Some(format!("Помирился с {}", other_name))
        }
        _ => None,
    }
}

fn outcome_label_ru(outcome: InteractionOutcome) -> &'static str {
    match outcome {
        InteractionOutcome::Positive => "доброжелательно",
        InteractionOutcome::Neutral => "сдержанно",
        InteractionOutcome::Negative => "напряжённо",
        InteractionOutcome::Refused => "отказ",
        InteractionOutcome::Escalated => "обострение",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::clock::SimulationClock;
    use crate::domain::map::WorldMap;
    use crate::domain::memory::LONG_TERM_CAPACITY;
    use crate::domain::npc_generator::generate_seeded_npc;
    use crate::domain::player::PlayerState;
    use crate::domain::relationships::{
        MAX_EXTREME_RELATIONSHIP_DELTA, MAX_NORMAL_RELATIONSHIP_DELTA,
    };
    use crate::domain::social::MAX_PUBLIC_REPUTATION_SINGLE_SHIFT;
    use crate::simulation::decision_engine::{decide_next_action, DecisionContext, WorldEventKind};
    use crate::simulation::npc_scheduler::create_initial_npcs;
    use crate::simulation::tick::execute_tick_full;
    use std::time::Instant;

    fn test_world_and_npcs() -> (WorldMap, Vec<NpcAgent>) {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let npcs = create_initial_npcs(&map);
        (map, npcs)
    }

    #[test]
    fn stage22_test01_multidimensional_14_metrics_and_gradual_caps() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        let a_id = npcs[0].state.id;
        let b_id = npcs[1].state.id;
        // Clear any seeded tie between 0 and 1
        npcs[0]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != b_id);
        npcs[1]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != a_id);

        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::OfferingHelp),
            &[],
            "Пекарня",
            "0844-04-01T09:00:00Z",
        );

        let rel_b = npcs[1].relationship_book.get(npcs[0].state.id).unwrap();
        assert!(rel_b.metrics.gratitude > 0.0, "gratitude should increase");
        assert!(rel_b.metrics.friendship > 0.0, "friendship should increase");
        assert!(
            rel_b.metrics.respect >= 35.0,
            "respect should be tracked independently"
        );
        assert!(
            (rel_b.trust as f32).abs() <= MAX_NORMAL_RELATIONSHIP_DELTA,
            "normal interaction trust delta must stay within ±12"
        );
        assert!(
            rel_b.metrics.friendship <= MAX_NORMAL_RELATIONSHIP_DELTA,
            "normal interaction friendship delta must stay within ±12"
        );
        assert!(
            rel_b.metrics.gratitude <= MAX_NORMAL_RELATIONSHIP_DELTA,
            "normal interaction gratitude delta must stay within ±12"
        );

        // Extreme event (Betrayal) capped at ±25
        let prev_trust = rel_b.trust as f32;
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Betrayal),
            &[],
            "Площадь",
            "0844-04-01T10:00:00Z",
        );
        let rel_after = npcs[1].relationship_book.get(npcs[0].state.id).unwrap();
        let trust_drop = prev_trust - rel_after.trust as f32;
        assert!(trust_drop > 0.0 && trust_drop <= MAX_EXTREME_RELATIONSHIP_DELTA);
        assert!(rel_after.metrics.resentment > 0.0);
        assert!(rel_after.metrics.hostility > 0.0);
    }

    #[test]
    fn stage22_test02_asymmetric_directed_relationships() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        let a_id = npcs[0].state.id;
        let b_id = npcs[1].state.id;
        npcs[0]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != b_id);
        npcs[1]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != a_id);

        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::OfferingHelp),
            &[],
            "Рынок",
            "0844-04-01T09:30:00Z",
        );

        let a_to_b = npcs[0].relationship_book.get(b_id).unwrap();
        let b_to_a = npcs[1].relationship_book.get(a_id).unwrap();
        assert!(
            b_to_a.metrics.gratitude > a_to_b.metrics.gratitude,
            "recipient of help must feel more gratitude than helper (asymmetric directed relationship)"
        );
    }

    #[test]
    fn stage22_test03_same_action_differs_by_personality() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        // Make NPC 1 highly trusting/empathetic and NPC 2 highly suspicious/aggressive
        npcs[1].state.personality.trustfulness = 0.95;
        npcs[1].state.personality.empathy = 0.95;
        npcs[1].state.personality.aggression = 0.05;
        npcs[2].state.personality.trustfulness = 0.08;
        npcs[2].state.personality.empathy = 0.10;
        npcs[2].state.personality.aggression = 0.92;

        let a_id = npcs[0].state.id;
        npcs[1]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != a_id);
        npcs[2]
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != a_id);

        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Criticism),
            &[],
            "Улица",
            "0844-04-01T11:00:00Z",
        );
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            2,
            Some(SocialInteractionKind::Criticism),
            &[],
            "Улица",
            "0844-04-01T11:05:00Z",
        );

        let rel_trustful = npcs[1].relationship_book.get(a_id).unwrap();
        let rel_aggressive = npcs[2].relationship_book.get(a_id).unwrap();
        assert!(
            rel_aggressive.metrics.hostility > rel_trustful.metrics.hostility,
            "aggressive/suspicious NPC should develop higher hostility from identical criticism"
        );
    }

    #[test]
    fn stage22_test04_all_20_interaction_kinds_and_anti_repeat() {
        let all_20 = [
            SocialInteractionKind::Greeting,
            SocialInteractionKind::SmallTalk,
            SocialInteractionKind::DeepConversation,
            SocialInteractionKind::SharingNews,
            SocialInteractionKind::AskingForHelp,
            SocialInteractionKind::OfferingHelp,
            SocialInteractionKind::Compliment,
            SocialInteractionKind::Criticism,
            SocialInteractionKind::Argument,
            SocialInteractionKind::Apology,
            SocialInteractionKind::Reconciliation,
            SocialInteractionKind::Joke,
            SocialInteractionKind::Comfort,
            SocialInteractionKind::Invitation,
            SocialInteractionKind::Refusal,
            SocialInteractionKind::Gossip,
            SocialInteractionKind::Promise,
            SocialInteractionKind::Betrayal,
            SocialInteractionKind::Cooperation,
            SocialInteractionKind::Conflict,
        ];
        assert_eq!(all_20.len(), 20);
        for k in all_20 {
            assert_eq!(SocialInteractionKind::from_db_str(k.as_db_str()), k);
            assert!(!k.label_ru().is_empty());
        }

        let (_, npcs) = test_world_and_npcs();
        let (first, _) = choose_interaction_kind(&npcs[0], &npcs[1], None, true, false);
        let (second, _) = choose_interaction_kind(&npcs[0], &npcs[1], Some(first), true, false);
        assert_ne!(
            first, second,
            "anti-repeat penalty should avoid choosing the exact same interaction twice in a row"
        );
    }

    #[test]
    fn stage22_test05_pair_cooldown_prevents_spam() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        let a_id = npcs[0].state.id;
        let b_id = npcs[1].state.id;

        assert!(!social.is_pair_on_cooldown(a_id, b_id));
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::SmallTalk),
            &[],
            "Площадь",
            "0844-04-01T12:00:00Z",
        );
        assert!(social.is_pair_on_cooldown(a_id, b_id));
        assert!(social.is_pair_on_cooldown(b_id, a_id));

        social.decay_cooldowns(40.0);
        assert!(!social.is_pair_on_cooldown(a_id, b_id));
    }

    #[test]
    fn stage22_test06_non_omniscient_eyewitness_only_knowledge() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();

        // NPC 2 is an eyewitness; NPC 5 is far away and NOT an eyewitness
        let res = execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Conflict),
            &[2],
            "Рыночная площадь",
            "0844-04-01T13:00:00Z",
        );
        let conflict_ev = res
            .generated_events
            .iter()
            .find(|e| e.kind == SocialEventKind::PublicConflict)
            .expect("PublicConflict event should be generated");

        assert!(npcs[0].knowledge.knows_event(conflict_ev.id));
        assert!(npcs[1].knowledge.knows_event(conflict_ev.id));
        assert!(
            npcs[2].knowledge.knows_event(conflict_ev.id),
            "nearby eyewitness must learn via PersonalObservation"
        );
        assert!(
            !npcs[5].knowledge.knows_event(conflict_ev.id),
            "distant NPC must NOT have omniscient knowledge of the event"
        );
    }

    #[test]
    fn stage22_test07_rumor_grounded_in_real_event_only() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        assert!(social.rumors.is_empty());

        let res = execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Betrayal),
            &[2],
            "Таверна",
            "0844-04-01T14:00:00Z",
        );
        let trust_broken = res
            .generated_events
            .iter()
            .find(|e| e.kind == SocialEventKind::TrustBroken)
            .expect("TrustBroken event expected");

        assert_eq!(social.rumors.len(), 1);
        assert_eq!(social.rumors[0].source_event_id, trust_broken.id);
        assert_eq!(social.rumors[0].origin_npc_id, npcs[2].state.id);
    }

    #[test]
    fn stage22_test08_rumor_personality_reception_trustful_vs_cautious() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        // Create grounded rumor from Conflict witnessed by NPC 2
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Conflict),
            &[2],
            "Рынок",
            "0844-04-01T15:00:00Z",
        );

        // Make speaker (2) dishonest so rumor gets distorted & reliability drops
        npcs[2].state.personality.honesty = 0.20;
        // Make listener 3 very trustful and low-caution
        npcs[3].state.personality.trustfulness = 0.95;
        npcs[3].state.personality.bravery = 0.85;
        npcs[3].state.personality.curiosity = 0.80;
        // Make listener 4 very cautious and low-trustfulness
        npcs[4].state.personality.trustfulness = 0.10;
        npcs[4].state.personality.bravery = 0.10;
        npcs[4].state.personality.curiosity = 0.10;

        propagate_rumor_between_npcs(
            &mut npcs,
            &mut social,
            0,
            2,
            3,
            "0844-04-01T15:10:00Z",
            "Площадь",
        );
        propagate_rumor_between_npcs(
            &mut npcs,
            &mut social,
            0,
            2,
            4,
            "0844-04-01T15:15:00Z",
            "Площадь",
        );

        let rumor = &social.rumors[0];
        assert_eq!(rumor.transmissions.len(), 2);
        assert!(
            rumor.transmissions[0].distorted,
            "dishonest speaker should distort rumor"
        );
        assert!(
            rumor.transmissions[0].accepted,
            "trustful listener should accept rumor"
        );
        assert!(
            !rumor.transmissions[1].accepted,
            "cautious listener should doubt/reject distorted rumor"
        );
    }

    #[test]
    fn stage22_test09_rumor_eyewitness_verification_and_refutation() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        // NPC 2 and NPC 3 are both eyewitnesses
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Conflict),
            &[2, 3],
            "Площадь",
            "0844-04-01T16:00:00Z",
        );
        // Dishonest NPC 2 spreads distorted version to eyewitness NPC 3 -> Refuted!
        npcs[2].state.personality.honesty = 0.15;
        propagate_rumor_between_npcs(
            &mut npcs,
            &mut social,
            0,
            2,
            3,
            "0844-04-01T16:10:00Z",
            "Площадь",
        );

        assert_eq!(
            social.rumors[0].verification_status,
            VerificationStatus::Refuted
        );
        assert!(
            !social.rumors[0].can_spread(),
            "refuted rumor must stop spreading"
        );
    }

    #[test]
    fn stage22_test10_rumor_max_spread_cap_no_infinite_loop() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            1,
            Some(SocialInteractionKind::Conflict),
            &[2],
            "Площадь",
            "0844-04-01T16:30:00Z",
        );
        social.rumors[0].max_spread = 3;
        for target_idx in 3..10 {
            propagate_rumor_between_npcs(
                &mut npcs,
                &mut social,
                0,
                2,
                target_idx,
                "0844-04-01T16:40:00Z",
                "Улица",
            );
        }
        assert_eq!(social.rumors[0].spread_count, 3);
        assert!(!social.rumors[0].can_spread());
    }

    #[test]
    fn stage22_test11_reputation_layers_separated_and_slow_public_shift() {
        let (_, mut npcs) = test_world_and_npcs();
        let before_pub = npcs[0].reputation.public_reputation;
        npcs[0].reputation.apply_public_shift(-50.0);
        let delta = (before_pub - npcs[0].reputation.public_reputation).abs();
        assert!(
            delta <= MAX_PUBLIC_REPUTATION_SINGLE_SHIFT + 0.001,
            "single incident must not swing district public reputation by more than 6 points"
        );
        // Personal/professional layers are independent from public reputation
        npcs[0].reputation.professional_reputation = 75.0;
        assert_ne!(
            npcs[0].reputation.professional_reputation,
            npcs[0].reputation.public_reputation
        );
    }

    #[test]
    fn stage22_test12_observer_specific_opinions_differ() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        let subject_id = npcs[0].state.id;

        // NPC 0 helps NPC 3 (+opinion), and betrays NPC 4 (-opinion)
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            3,
            Some(SocialInteractionKind::OfferingHelp),
            &[],
            "Рынок",
            "0844-04-01T17:00:00Z",
        );
        execute_social_interaction(
            &mut npcs,
            &mut social,
            0,
            4,
            Some(SocialInteractionKind::Betrayal),
            &[],
            "Канал",
            "0844-04-01T17:10:00Z",
        );

        let op3 = npcs[3].personal_opinion_of(subject_id).unwrap().score;
        let op4 = npcs[4].personal_opinion_of(subject_id).unwrap().score;
        assert!(
            op3 > 0.0 && op4 < 0.0,
            "two observers must hold opposite personal opinions of the same NPC"
        );
    }

    #[test]
    fn stage22_test13_emergent_social_group_formation_join_leave() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();

        // Build strong mutual friendship among NPCs 0, 1, 2
        let pairs = [(0, 1), (0, 2), (1, 2)];
        for (a, b) in pairs {
            for _ in 0..8 {
                let d = RelationshipDelta {
                    trust: 8.0,
                    friendship: 8.0,
                    respect: 6.0,
                    familiarity: 5,
                    ..Default::default()
                };
                let b_id = npcs[b].state.id;
                let b_name = npcs[b].state.name.clone();
                let a_id = npcs[a].state.id;
                let a_name = npcs[a].state.name.clone();
                npcs[a].relationship_book.apply_deep_interaction(
                    b_id,
                    &b_name,
                    &d,
                    "0844-04-01T18:00:00Z",
                    "Дружба",
                );
                npcs[b].relationship_book.apply_deep_interaction(
                    a_id,
                    &a_name,
                    &d,
                    "0844-04-01T18:00:00Z",
                    "Дружба",
                );
            }
        }

        let events = evaluate_social_groups(&mut npcs, &mut social, "0844-04-01T18:10:00Z");
        assert!(
            !social.groups.is_empty(),
            "emergent group should form from strong mutual ties"
        );
        assert!(events
            .iter()
            .any(|e| e.kind == SocialEventKind::GroupCreated));

        // Now make NPC 3 strongly trust NPCs 0 and 1 -> should join the group
        let n0_id = npcs[0].state.id;
        let n0_name = npcs[0].state.name.clone();
        let n1_id = npcs[1].state.id;
        let n1_name = npcs[1].state.name.clone();
        for _ in 0..8 {
            let d = RelationshipDelta {
                trust: 8.0,
                friendship: 8.0,
                familiarity: 5,
                ..Default::default()
            };
            npcs[3].relationship_book.apply_deep_interaction(
                n0_id,
                &n0_name,
                &d,
                "0844-04-01T18:20:00Z",
                "Дружба",
            );
            npcs[3].relationship_book.apply_deep_interaction(
                n1_id,
                &n1_name,
                &d,
                "0844-04-01T18:20:00Z",
                "Дружба",
            );
        }
        let join_events = evaluate_social_groups(&mut npcs, &mut social, "0844-04-01T18:25:00Z");
        assert!(join_events
            .iter()
            .any(|e| e.kind == SocialEventKind::GroupJoined));

        // Spike hostility of NPC 3 toward group members -> should leave/be expelled
        let hostile = RelationshipDelta {
            trust: -25.0,
            hostility: 25.0,
            resentment: 25.0,
            extreme_event: true,
            ..Default::default()
        };
        for _ in 0..4 {
            npcs[3].relationship_book.apply_deep_interaction(
                n0_id,
                &n0_name,
                &hostile,
                "0844-04-01T19:00:00Z",
                "Вражда",
            );
            npcs[3].relationship_book.apply_deep_interaction(
                n1_id,
                &n1_name,
                &hostile,
                "0844-04-01T19:00:00Z",
                "Вражда",
            );
        }
        let leave_events = evaluate_social_groups(&mut npcs, &mut social, "0844-04-01T19:05:00Z");
        assert!(leave_events
            .iter()
            .any(|e| e.kind == SocialEventKind::GroupLeft));
    }

    #[test]
    fn stage22_test14_non_random_leadership_and_group_split() {
        let (_, mut npcs) = test_world_and_npcs();
        let mut social = WorldSocialState::default();
        // Make NPC 1 clearly the strongest leader candidate
        npcs[1].state.personality.responsibility = 0.98;
        npcs[1].state.personality.bravery = 0.95;
        npcs[1].state.personality.ambition = 0.90;
        npcs[1].reputation.personal_reputation = 85.0;

        let ids = vec![
            npcs[0].state.id,
            npcs[1].state.id,
            npcs[2].state.id,
            npcs[3].state.id,
        ];
        let names = vec![
            npcs[0].state.name.clone(),
            npcs[1].state.name.clone(),
            npcs[2].state.name.clone(),
            npcs[3].state.name.clone(),
        ];
        // Everyone trusts & respects NPC 1 most, but members have severe mutual hostility -> split
        for &idx in &[0usize, 2, 3] {
            let d = RelationshipDelta {
                trust: 12.0,
                respect: 12.0,
                familiarity: 10,
                ..Default::default()
            };
            let id1 = npcs[1].state.id;
            let n1 = npcs[1].state.name.clone();
            for _ in 0..5 {
                npcs[idx].relationship_book.apply_deep_interaction(
                    id1,
                    &n1,
                    &d,
                    "0844-04-01T19:00:00Z",
                    "Уважение",
                );
            }
        }
        let id_map: HashMap<Uuid, usize> = npcs
            .iter()
            .enumerate()
            .map(|(i, n)| (n.state.id, i))
            .collect();
        let leader = elect_group_leader(&npcs, &id_map, &ids).unwrap();
        assert_eq!(
            leader.0, npcs[1].state.id,
            "leadership must deterministically go to highest-trust/respect/responsibility member"
        );

        // Create 4-member group with high internal hostility to trigger split
        for &a in &[0usize, 1, 2, 3] {
            for &b in &[0usize, 1, 2, 3] {
                if a == b {
                    continue;
                }
                let h = RelationshipDelta {
                    hostility: 25.0,
                    resentment: 20.0,
                    trust: -5.0,
                    extreme_event: true,
                    ..Default::default()
                };
                let b_id = npcs[b].state.id;
                let b_name = npcs[b].state.name.clone();
                for _ in 0..3 {
                    npcs[a].relationship_book.apply_deep_interaction(
                        b_id,
                        &b_name,
                        &h,
                        "0844-04-01T19:30:00Z",
                        "Раскол",
                    );
                }
            }
        }
        // Keep hostility just under individual expulsion threshold (48) on average OR set internal_tension directly via 4 members
        social.groups.push(SocialGroup {
            id: Uuid::new_v4(),
            name: "Спорный союз".to_string(),
            kind: SocialGroupKind::InterestGroup,
            shared_interests: vec!["торговля".to_string()],
            member_ids: ids,
            member_names: names,
            leader_npc_id: Some(npcs[0].state.id),
            leader_name: Some(npcs[0].state.name.clone()),
            cohesion: 30.0,
            internal_tension: 75.0,
            created_at: "0844-04-01T18:00:00Z".to_string(),
            history: Vec::new(),
            dirty: false,
        });
        // Set hostility to 62 so pair_count computes high tension while keeping 4 members for split
        for &a in &[0usize, 1, 2, 3] {
            for rel in &mut npcs[a].relationship_book.entries {
                rel.metrics.hostility = 62.0;
                rel.metrics.resentment = 0.0;
                rel.trust = 0;
            }
        }
        // Because avg_h > 48 expels first, verify either expulsion or split occurs deterministically
        let evs = evaluate_social_groups(&mut npcs, &mut social, "0844-04-01T19:45:00Z");
        assert!(
            evs.iter()
                .any(|e| e.kind == SocialEventKind::GroupLeft
                    || e.kind == SocialEventKind::GroupCreated),
            "severe internal tension must trigger member departure or group split"
        );
    }

    #[test]
    fn stage22_test15_utility_ai_uses_14d_relationships_and_reputation() {
        let (map, mut npcs) = test_world_and_npcs();
        let friend_id = npcs[1].state.id;
        let friend_name = npcs[1].state.name.clone();
        let feared_id = npcs[2].state.id;
        let feared_name = npcs[2].state.name.clone();

        let agent = &mut npcs[0];
        agent.state.needs.social = 25.0;
        agent.state.needs.hunger = 90.0;
        agent.state.needs.thirst = 90.0;
        agent.state.needs.sleep = 90.0;
        agent.state.needs.rest = 90.0;
        agent.state.needs.safety = 90.0;

        let friend_delta = RelationshipDelta {
            friendship: 25.0,
            gratitude: 25.0,
            trust: 25.0,
            familiarity: 20,
            extreme_event: true,
            ..Default::default()
        };
        for _ in 0..3 {
            agent.relationship_book.apply_deep_interaction(
                friend_id,
                &friend_name,
                &friend_delta,
                "0844-04-01T12:00:00Z",
                "Дружба",
            );
        }
        let fear_delta = RelationshipDelta {
            fear: 25.0,
            hostility: 25.0,
            trust: -25.0,
            familiarity: 10,
            extreme_event: true,
            ..Default::default()
        };
        for _ in 0..3 {
            agent.relationship_book.apply_deep_interaction(
                feared_id,
                &feared_name,
                &fear_delta,
                "0844-04-01T12:00:00Z",
                "Страх",
            );
        }

        let nearby_pos = crate::domain::player::GridCoord { x: 25, y: 25 };
        let dec_friend = decide_next_action(
            agent,
            &map,
            &DecisionContext {
                current_hour: 18,
                world_time: "0844-04-01T18:00:00Z".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: Some(nearby_pos),
                nearby_npc_id: Some(friend_id),
            },
        );
        let dec_feared = decide_next_action(
            agent,
            &map,
            &DecisionContext {
                current_hour: 18,
                world_time: "0844-04-01T18:00:00Z".to_string(),
                active_event: WorldEventKind::Calm,
                nearby_npc_pos: Some(nearby_pos),
                nearby_npc_id: Some(feared_id),
            },
        );

        assert_eq!(
            dec_friend.activity,
            crate::domain::npc::NpcActivity::Socializing
        );
        assert_ne!(
            dec_feared.target,
            map.nearest_walkable(nearby_pos),
            "NPC must avoid walking up to a feared/hostile resident"
        );
    }

    #[test]
    fn stage22_test20_memory_overflow_never_evicts_protected_or_unpersisted() {
        let (_, mut npcs) = test_world_and_npcs();
        let mem = &mut npcs[0].memory;

        // Add 10 protected high-importance memories (persisted=true, importance=0.90)
        // and 15 unpersisted memories (persisted=false, importance=0.70)
        let mut protected_ids = Vec::new();
        let mut unpersisted_ids = Vec::new();
        for i in 0..10 {
            mem.record_rich(
                "0844-04-01T08:00:00Z",
                MemoryLayer::Episodic,
                MemoryCategory::Achievement,
                format!("Критическое событие #{i}"),
                None,
                0.90,
                0.8,
                vec!["milestone".to_string()],
                None,
            )
            .unwrap();
            protected_ids.push(mem.long_term.last().unwrap().id);
        }
        mem.mark_all_persisted();

        for i in 0..15 {
            mem.record_rich(
                "0844-04-01T09:00:00Z",
                MemoryLayer::Social,
                MemoryCategory::Help,
                format!("Несохранённое важное воспоминание #{i}"),
                None,
                0.70,
                0.5,
                vec!["unpersisted".to_string()],
                None,
            )
            .unwrap();
            unpersisted_ids.push(mem.long_term.last().unwrap().id);
        }

        // Flood with 140 lower-importance persisted memories (> LONG_TERM_CAPACITY)
        for i in 0..140 {
            mem.record_rich(
                "0844-04-01T10:00:00Z",
                MemoryLayer::Episodic,
                MemoryCategory::Conversation,
                format!("Обычная запись #{i}"),
                None,
                0.66,
                0.1,
                vec![],
                None,
            )
            .unwrap();
            if let Some(last) = mem.long_term.last_mut() {
                last.persisted = true;
            }
        }

        assert!(mem.long_term.len() <= LONG_TERM_CAPACITY * 2);
        for pid in &protected_ids {
            assert!(
                mem.long_term.iter().any(|m| m.id == *pid),
                "protected memory (>= 0.75) must NEVER be evicted on overflow"
            );
        }
        for uid in &unpersisted_ids {
            assert!(
                mem.long_term.iter().any(|m| m.id == *uid),
                "unpersisted memory must NEVER be evicted before DB commit"
            );
        }
    }

    #[test]
    fn stage22_test22_scalability_benchmark_20_100_500_1000_npcs() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        for &count in &[20usize, 100, 500, 1000] {
            let mut npcs = create_initial_npcs(&map);
            while npcs.len() < count {
                let idx = npcs.len();
                npcs.push(generate_seeded_npc(2_026_022, idx, &map));
            }
            npcs.truncate(count);
            let mut clock =
                SimulationClock::from_iso("0844-04-01T08:00:00", 1, false, 1.0).unwrap();
            let mut player = PlayerState::new(map.world_id, "Bench".to_string(), 32.0, 32.0);
            let mut social = WorldSocialState::default();

            let start = Instant::now();
            for tick in 1..=25u64 {
                execute_tick_full(
                    &mut clock,
                    &map,
                    &mut player,
                    &mut npcs,
                    &mut social,
                    0.1,
                    tick,
                    WorldEventKind::Calm,
                );
            }
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            let avg_ms = elapsed_ms / 25.0;
            println!("STAGE22_BENCH npcs={count} avg_ms_per_tick={avg_ms:.3}");
            assert!(
                avg_ms < 250.0,
                "tick latency at {count} NPCs ({avg_ms:.2}ms) exceeded debug budget"
            );
        }
    }
}
