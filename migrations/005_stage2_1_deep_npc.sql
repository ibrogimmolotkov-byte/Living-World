-- LIVING WORLD — Stage 2.1 Deep NPC Personality, Identity & Human Memory System
-- PostgreSQL migration 005_stage2_1_deep_npc.sql
-- Non-destructive & idempotent: fully compatible with Stage 1 and Stage 2.0 saves.

-- 1. Extend npc_profiles with Stage 2.1 identity, psychological profile, and temporary emotional state
ALTER TABLE npc_profiles
    ADD COLUMN IF NOT EXISTS identity_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS psychological_profile_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS emotional_state_json JSONB NOT NULL DEFAULT '{}'::jsonb;

-- 2. Extend npc_memories with multi-layer taxonomy, associative tags, location, strength & reinforcement
ALTER TABLE npc_memories DROP CONSTRAINT IF EXISTS npc_memories_category_check;
ALTER TABLE npc_memories
    ADD CONSTRAINT npc_memories_category_check
    CHECK (
        category IN (
            'Conversation', 'Acquaintance', 'Conflict', 'Help', 'WorldEvent', 'RelationshipChange',
            'FirstMeeting', 'Loss', 'Achievement', 'Humiliation', 'HappyEvent',
            'Knowledge', 'HabitSkill', 'SocialImpression', 'PersonalGrowth'
        )
    );

ALTER TABLE npc_memories
    ADD COLUMN IF NOT EXISTS layer TEXT NOT NULL DEFAULT 'Episodic',
    ADD COLUMN IF NOT EXISTS tags_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS location TEXT,
    ADD COLUMN IF NOT EXISTS strength REAL NOT NULL DEFAULT 1.0,
    ADD COLUMN IF NOT EXISTS reinforcement_count INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS last_recalled_time TEXT;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_npc_memories_layer'
    ) THEN
        ALTER TABLE npc_memories
            ADD CONSTRAINT chk_npc_memories_layer
            CHECK (layer IN ('Episodic', 'Semantic', 'Emotional', 'Procedural', 'Social'));
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_npc_memories_strength'
    ) THEN
        ALTER TABLE npc_memories
            ADD CONSTRAINT chk_npc_memories_strength
            CHECK (strength >= 0.0 AND strength <= 1.0);
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_npc_memories_reinforcement'
    ) THEN
        ALTER TABLE npc_memories
            ADD CONSTRAINT chk_npc_memories_reinforcement
            CHECK (reinforcement_count >= 1);
    END IF;
END
$$;

CREATE INDEX IF NOT EXISTS idx_npc_memories_npc_layer
    ON npc_memories (npc_id, layer, importance DESC);

-- 3. Gradual personality development history (audit log of experience-driven trait shifts)
CREATE TABLE IF NOT EXISTS npc_personality_history (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_time TEXT NOT NULL,
    trait_name TEXT NOT NULL,
    old_value REAL NOT NULL CHECK (old_value >= 0.0 AND old_value <= 1.0),
    new_value REAL NOT NULL CHECK (new_value >= 0.0 AND new_value <= 1.0),
    delta REAL NOT NULL,
    reason TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_personality_history_npc
    ON npc_personality_history (npc_id, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_npc_personality_history_world
    ON npc_personality_history (world_id);

-- 4. Chronological event-driven NPC autobiography milestones
CREATE TABLE IF NOT EXISTS npc_autobiography (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_time TEXT NOT NULL,
    category TEXT NOT NULL CHECK (
        category IN (
            'Birth', 'Childhood', 'Education', 'Career', 'Acquaintance',
            'Friendship', 'Conflict', 'Achievement', 'Loss', 'GoalChange',
            'WorldEvent', 'PersonalGrowth'
        )
    ),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    related_npc_id UUID,
    significance REAL NOT NULL CHECK (significance >= 0.0 AND significance <= 1.0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_autobiography_npc
    ON npc_autobiography (npc_id, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_npc_autobiography_world
    ON npc_autobiography (world_id);
