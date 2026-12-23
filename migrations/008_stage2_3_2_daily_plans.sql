-- LIVING WORLD — Stage 2.3.2: Autonomous Daily Life (Individual NPC Daily Plans & Planned Blocks)
-- Idempotent migration preserving full compatibility with Stage 1, 2.0, 2.1, 2.2, and 2.3.1 saves.

-- 1. Authoritative per-NPC daily plan header (rebuilt automatically on each new game day)
CREATE TABLE IF NOT EXISTS npc_daily_plans (
    npc_id UUID PRIMARY KEY REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    plan_date TEXT NOT NULL DEFAULT '0844-04-01',
    generation_seed BIGINT NOT NULL DEFAULT 0,
    focus_theme TEXT NOT NULL DEFAULT '',
    completed_blocks SMALLINT NOT NULL DEFAULT 0,
    rebuilt_count INTEGER NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_daily_plans_world
    ON npc_daily_plans (world_id);

-- 2. Ordered planned blocks for each NPC's active daily plan
CREATE TABLE IF NOT EXISTS npc_daily_plan_blocks (
    id UUID PRIMARY KEY,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    block_order SMALLINT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    start_hour SMALLINT NOT NULL,
    end_hour SMALLINT NOT NULL,
    target_x INTEGER NOT NULL,
    target_y INTEGER NOT NULL,
    activity TEXT NOT NULL,
    priority REAL NOT NULL DEFAULT 0.5,
    related_npc_id UUID,
    related_npc_name TEXT,
    reason TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'Pending',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (npc_id, block_order)
);

CREATE INDEX IF NOT EXISTS idx_npc_daily_plan_blocks_world_npc
    ON npc_daily_plan_blocks (world_id, npc_id, block_order);
