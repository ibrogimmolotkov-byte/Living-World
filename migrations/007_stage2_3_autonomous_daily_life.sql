-- LIVING WORLD — Stage 2.3.1: Autonomous Daily Life (Professions, Shifts, Workplaces, Skills & Duties)
-- Idempotent migration preserving full compatibility with Stage 1, 2.0, 2.1, and 2.2 saves.

-- 1. Authoritative per-NPC profession, workplace, shift, and daily work cycle state
CREATE TABLE IF NOT EXISTS npc_work_profiles (
    npc_id UUID PRIMARY KEY REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    profession TEXT NOT NULL,
    role_title TEXT NOT NULL,
    workplace_name TEXT NOT NULL,
    workplace_district TEXT NOT NULL,
    workplace_x INTEGER NOT NULL,
    workplace_y INTEGER NOT NULL,
    station_role TEXT NOT NULL,
    workplace_capacity SMALLINT NOT NULL DEFAULT 4,
    shift_start_hour SMALLINT NOT NULL,
    shift_end_hour SMALLINT NOT NULL,
    break_start_hour SMALLINT NOT NULL,
    break_duration_minutes SMALLINT NOT NULL DEFAULT 45,
    shift_cadence TEXT NOT NULL DEFAULT 'DayShift',
    shift_label TEXT NOT NULL DEFAULT '',
    work_fatigue REAL NOT NULL DEFAULT 0,
    shifts_completed_total INTEGER NOT NULL DEFAULT 0,
    duties_completed_today SMALLINT NOT NULL DEFAULT 0,
    last_work_date TEXT NOT NULL DEFAULT '0844-04-01',
    active_duty_title TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_npc_work_profiles_world
    ON npc_work_profiles (world_id);

-- 2. Per-NPC professional skills & mastery progression
CREATE TABLE IF NOT EXISTS npc_work_skills (
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    skill_key TEXT NOT NULL,
    display_name TEXT NOT NULL,
    level REAL NOT NULL DEFAULT 15,
    xp REAL NOT NULL DEFAULT 0,
    mastery_tier TEXT NOT NULL DEFAULT 'Novice',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (npc_id, skill_key)
);

CREATE INDEX IF NOT EXISTS idx_npc_work_skills_world_npc
    ON npc_work_skills (world_id, npc_id);

-- 3. Per-NPC daily work duties & completion progress
CREATE TABLE IF NOT EXISTS npc_work_duties (
    id UUID PRIMARY KEY,
    npc_id UUID NOT NULL REFERENCES npc_states(id) ON DELETE CASCADE,
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    duty_key TEXT NOT NULL,
    title TEXT NOT NULL,
    target_hour SMALLINT NOT NULL,
    duration_minutes SMALLINT NOT NULL,
    progress_minutes REAL NOT NULL DEFAULT 0,
    completed_today BOOLEAN NOT NULL DEFAULT FALSE,
    energy_cost REAL NOT NULL DEFAULT 8,
    skill_key TEXT NOT NULL,
    skill_xp_reward REAL NOT NULL DEFAULT 12,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (npc_id, duty_key)
);

CREATE INDEX IF NOT EXISTS idx_npc_work_duties_world_npc
    ON npc_work_duties (world_id, npc_id, target_hour);
