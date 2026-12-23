-- LIVING WORLD — Stage 1 Initial Schema
-- PostgreSQL migration 001_initial_world.sql

CREATE TABLE IF NOT EXISTS worlds (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    universe TEXT NOT NULL,
    location TEXT NOT NULL,
    start_date TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS world_snapshots (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    world_time TEXT NOT NULL,
    clock_speed SMALLINT NOT NULL CHECK (clock_speed IN (0, 1, 2, 5, 10)),
    paused BOOLEAN NOT NULL DEFAULT FALSE,
    world_revision BIGINT NOT NULL CHECK (world_revision >= 0),
    snapshot_json JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_world_snapshots_world_revision UNIQUE (world_id, world_revision)
);

CREATE INDEX IF NOT EXISTS idx_world_snapshots_world_rev
    ON world_snapshots (world_id, world_revision DESC);

CREATE TABLE IF NOT EXISTS player_states (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    position_x REAL NOT NULL,
    position_y REAL NOT NULL,
    direction REAL NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_player_states_world UNIQUE (world_id)
);

CREATE TABLE IF NOT EXISTS npc_states (
    id UUID PRIMARY KEY,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    position_x REAL NOT NULL,
    position_y REAL NOT NULL,
    activity TEXT NOT NULL CHECK (activity IN ('Idle', 'Walking', 'Working', 'Resting')),
    destination_x REAL,
    destination_y REAL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_states_world
    ON npc_states (world_id);
