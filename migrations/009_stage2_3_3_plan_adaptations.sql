-- LIVING WORLD — Stage 2.3.3: Autonomous Daily Life (Dynamic Plan Adaptations & Meaningful Rest)
-- Idempotent migration preserving 100% backward compatibility with Stage 1..2.3.2 saves.

-- 1. Extend npc_daily_plans with bounded adaptation tracking columns
ALTER TABLE npc_daily_plans
    ADD COLUMN IF NOT EXISTS adaptation_count SMALLINT NOT NULL DEFAULT 0;

ALTER TABLE npc_daily_plans
    ADD COLUMN IF NOT EXISTS last_adapted_hour SMALLINT;

ALTER TABLE npc_daily_plans
    ADD COLUMN IF NOT EXISTS last_adaptation_reason TEXT;

-- 2. Bounded per-day adaptation log for each NPC's active daily plan
CREATE TABLE IF NOT EXISTS npc_daily_plan_adaptations (
    id UUID PRIMARY KEY,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    adaptation_order SMALLINT NOT NULL,
    trigger_kind TEXT NOT NULL,
    hour SMALLINT NOT NULL,
    summary TEXT NOT NULL,
    affected_block_order SMALLINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (npc_id, adaptation_order)
);

CREATE INDEX IF NOT EXISTS idx_npc_daily_plan_adaptations_world_npc
    ON npc_daily_plan_adaptations (world_id, npc_id, adaptation_order);
