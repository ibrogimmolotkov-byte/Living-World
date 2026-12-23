-- LIVING WORLD — Stage 1.1 Session Ownership Isolation
-- Sequential migration 002_session_isolation.sql (preserves 001_initial_world.sql intact)

ALTER TABLE worlds
    ADD COLUMN IF NOT EXISTS owner_session_id TEXT;

CREATE INDEX IF NOT EXISTS idx_worlds_owner_session
    ON worlds (owner_session_id);
