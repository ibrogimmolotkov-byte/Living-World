-- LIVING WORLD — Stage 2.2: Relationship & Communication System
-- Idempotent migration preserving full compatibility with Stage 1, 2.0, and 2.1 saves.

-- 1. Extend directed npc_relationships with 14-dimension metrics and interaction history
ALTER TABLE npc_relationships
    ADD COLUMN IF NOT EXISTS metrics_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS interaction_count INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS history_json JSONB NOT NULL DEFAULT '[]'::jsonb;

-- 2. Autonomous social interactions log
CREATE TABLE IF NOT EXISTS social_interactions (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    initiator_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    recipient_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    initiator_name TEXT NOT NULL,
    recipient_name TEXT NOT NULL,
    kind TEXT NOT NULL,
    reason TEXT NOT NULL,
    context TEXT NOT NULL,
    world_time TEXT NOT NULL,
    location_name TEXT NOT NULL,
    outcome TEXT NOT NULL,
    summary TEXT NOT NULL,
    initiator_trust_delta REAL NOT NULL DEFAULT 0,
    recipient_trust_delta REAL NOT NULL DEFAULT 0,
    initiator_friendship_delta REAL NOT NULL DEFAULT 0,
    recipient_friendship_delta REAL NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_social_interactions_world_created
    ON social_interactions (world_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_social_interactions_participants
    ON social_interactions (world_id, initiator_id, recipient_id);

-- 3. Simulated social events
CREATE TABLE IF NOT EXISTS social_events (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    world_time TEXT NOT NULL,
    location_name TEXT NOT NULL,
    primary_npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    primary_npc_name TEXT NOT NULL,
    secondary_npc_id UUID REFERENCES npc_states(id) ON DELETE SET NULL,
    secondary_npc_name TEXT,
    group_id UUID,
    summary TEXT NOT NULL,
    emotional_impact REAL NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_social_events_world_created
    ON social_events (world_id, created_at DESC);

-- 4. Per-NPC non-omniscient knowledge base
CREATE TABLE IF NOT EXISTS npc_information (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    event_id UUID,
    subject_npc_id UUID,
    subject_name TEXT NOT NULL DEFAULT '',
    topic TEXT NOT NULL,
    content TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    received_from_npc_id UUID,
    received_from_name TEXT,
    received_at TEXT NOT NULL,
    reliability REAL NOT NULL,
    transmission_count INTEGER NOT NULL DEFAULT 0,
    distortion_level REAL NOT NULL DEFAULT 0,
    emotional_tone REAL NOT NULL DEFAULT 0,
    verification_status TEXT NOT NULL DEFAULT 'Unverified',
    is_eyewitness BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_information_world_npc
    ON npc_information (world_id, npc_id, created_at DESC);

-- 5. Grounded world rumors
CREATE TABLE IF NOT EXISTS rumors (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    source_event_id UUID NOT NULL,
    origin_npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    origin_npc_name TEXT NOT NULL,
    subject_npc_id UUID,
    subject_name TEXT NOT NULL DEFAULT '',
    topic TEXT NOT NULL,
    original_claim TEXT NOT NULL,
    current_claim TEXT NOT NULL,
    reliability REAL NOT NULL,
    emotional_tone REAL NOT NULL DEFAULT 0,
    spread_count INTEGER NOT NULL DEFAULT 0,
    max_spread INTEGER NOT NULL DEFAULT 6,
    verification_status TEXT NOT NULL DEFAULT 'Unverified',
    created_at TEXT NOT NULL,
    last_spread_at TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_rumors_world_updated
    ON rumors (world_id, updated_at DESC);

-- 6. Rumor transmission chain
CREATE TABLE IF NOT EXISTS rumor_transmissions (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    rumor_id UUID NOT NULL REFERENCES rumors(id) ON DELETE CASCADE,
    from_npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    from_name TEXT NOT NULL,
    to_npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    to_name TEXT NOT NULL,
    world_time TEXT NOT NULL,
    accepted BOOLEAN NOT NULL,
    distorted BOOLEAN NOT NULL,
    reliability_after REAL NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_rumor_transmissions_rumor
    ON rumor_transmissions (rumor_id, created_at ASC);

-- 7. Multi-layer NPC reputation & observer-specific personal opinions
CREATE TABLE IF NOT EXISTS npc_reputation (
    npc_id UUID PRIMARY KEY REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    personal_reputation REAL NOT NULL DEFAULT 12,
    acquaintance_reputation REAL NOT NULL DEFAULT 14,
    professional_reputation REAL NOT NULL DEFAULT 20,
    public_reputation REAL NOT NULL DEFAULT 10,
    known_deeds_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    personal_opinions_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_reputation_world
    ON npc_reputation (world_id);

-- 8. Emergent social groups
CREATE TABLE IF NOT EXISTS social_groups (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    shared_interests_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    leader_npc_id UUID REFERENCES npc_states(id) ON DELETE SET NULL,
    leader_name TEXT,
    cohesion REAL NOT NULL DEFAULT 50,
    internal_tension REAL NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_social_groups_world
    ON social_groups (world_id);

-- 9. Social group membership
CREATE TABLE IF NOT EXISTS social_group_members (
    group_id UUID NOT NULL REFERENCES social_groups(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_name TEXT NOT NULL,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (group_id, npc_id)
);

CREATE INDEX IF NOT EXISTS idx_social_group_members_world_npc
    ON social_group_members (world_id, npc_id);

-- 10. Social group event history
CREATE TABLE IF NOT EXISTS social_group_history (
    id UUID PRIMARY KEY,
    group_id UUID NOT NULL REFERENCES social_groups(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    world_time TEXT NOT NULL,
    event_type TEXT NOT NULL,
    summary TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_social_group_history_group
    ON social_group_history (group_id, created_at ASC);
