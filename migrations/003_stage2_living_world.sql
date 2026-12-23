-- LIVING WORLD — Stage 2.0 Living World Simulation Schema
-- PostgreSQL migration 003_stage2_living_world.sql
-- Non-destructive & fully compatible with Stage 1 saves.

-- 1. Expand allowed NPC activities without touching existing rows
ALTER TABLE npc_states DROP CONSTRAINT IF EXISTS npc_states_activity_check;
ALTER TABLE npc_states
    ADD CONSTRAINT npc_states_activity_check
    CHECK (activity IN ('Idle', 'Walking', 'Working', 'Resting', 'Eating', 'Socializing', 'Sleeping'));

-- 2. Persistent NPC profile, personality, needs, current autonomous goal & schedule
CREATE TABLE IF NOT EXISTS npc_profiles (
    npc_id UUID PRIMARY KEY REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    first_name TEXT NOT NULL DEFAULT '',
    last_name TEXT NOT NULL DEFAULT '',
    age SMALLINT NOT NULL DEFAULT 28 CHECK (age BETWEEN 1 AND 120),
    gender TEXT NOT NULL DEFAULT 'Male' CHECK (gender IN ('Male', 'Female')),
    biography TEXT NOT NULL DEFAULT '',
    appearance_summary TEXT NOT NULL DEFAULT '',
    profession TEXT NOT NULL DEFAULT 'Resident',
    home_name TEXT NOT NULL DEFAULT '',
    workplace_name TEXT NOT NULL DEFAULT '',
    personality_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    needs_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    current_goal TEXT NOT NULL DEFAULT '',
    mood REAL NOT NULL DEFAULT 0.0,
    schedule_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_profiles_world
    ON npc_profiles (world_id);

-- 3. Selective long-term important NPC memories (short-term stays in RAM, never floods DB)
CREATE TABLE IF NOT EXISTS npc_memories (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_time TEXT NOT NULL,
    category TEXT NOT NULL CHECK (
        category IN ('Conversation', 'Acquaintance', 'Conflict', 'Help', 'WorldEvent', 'RelationshipChange')
    ),
    summary TEXT NOT NULL,
    other_npc_id UUID,
    importance REAL NOT NULL CHECK (importance >= 0.0 AND importance <= 1.0),
    emotional_impact REAL NOT NULL CHECK (emotional_impact >= -1.0 AND emotional_impact <= 1.0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_memories_npc
    ON npc_memories (npc_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_npc_memories_world
    ON npc_memories (world_id);

-- 4. Directed NPC social relationships (prepared for Stage 2.1 social dynamics)
CREATE TABLE IF NOT EXISTS npc_relationships (
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    target_npc_id UUID NOT NULL,
    target_name TEXT NOT NULL,
    affinity SMALLINT NOT NULL DEFAULT 0 CHECK (affinity BETWEEN -100 AND 100),
    trust SMALLINT NOT NULL DEFAULT 0 CHECK (trust BETWEEN -100 AND 100),
    familiarity SMALLINT NOT NULL DEFAULT 0 CHECK (familiarity BETWEEN 0 AND 100),
    kind TEXT NOT NULL DEFAULT 'Stranger' CHECK (
        kind IN ('Stranger', 'Acquaintance', 'Colleague', 'Neighbor', 'Friend', 'Rival', 'Family')
    ),
    last_interaction_time TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (npc_id, target_npc_id)
);

CREATE INDEX IF NOT EXISTS idx_npc_relationships_world
    ON npc_relationships (world_id);

-- 5. Procedural world generation chunk delta storage (Stage 2.0 extensible architecture)
CREATE TABLE IF NOT EXISTS world_chunks (
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    chunk_x INTEGER NOT NULL,
    chunk_y INTEGER NOT NULL,
    seed BIGINT NOT NULL,
    state TEXT NOT NULL DEFAULT 'Loaded',
    delta_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (world_id, chunk_x, chunk_y)
);
