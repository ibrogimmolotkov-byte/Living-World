-- Preserve Stage 2.3.3's preferred leisure style across reload and save.
-- Nullable for old saved worlds: their latest snapshot can recover the style.
ALTER TABLE npc_daily_plans
    ADD COLUMN IF NOT EXISTS preferred_leisure_style TEXT;
