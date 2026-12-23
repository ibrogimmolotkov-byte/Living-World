-- LIVING WORLD — Stage 2.0 Integrity Constraints
-- PostgreSQL migration 004_stage2_integrity.sql
-- Non-destructive & idempotent: cleans any legacy invalid rows, prevents self-relationships,
-- and enforces target FK cascade.

DELETE FROM npc_relationships
WHERE npc_id = target_npc_id;

DELETE FROM npc_relationships r
WHERE NOT EXISTS (
    SELECT 1 FROM npc_states s WHERE s.id = r.target_npc_id
);

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'chk_npc_relationships_no_self'
    ) THEN
        ALTER TABLE npc_relationships
            ADD CONSTRAINT chk_npc_relationships_no_self
            CHECK (npc_id <> target_npc_id);
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'fk_npc_relationships_target_npc'
    ) THEN
        ALTER TABLE npc_relationships
            ADD CONSTRAINT fk_npc_relationships_target_npc
            FOREIGN KEY (target_npc_id) REFERENCES npc_states(id) ON DELETE CASCADE;
    END IF;
END
$$;
