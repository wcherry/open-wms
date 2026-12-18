-- Labor productivity (agent_docs/design.md §21.2, Group F's F2): how long work should take (labor
-- standards), how long it took (each finished task's actual time), and time spent on work that
-- isn't a task (indirect activities). Performance and utilization are worked out from these and
-- the punches in `timeclock` (src/labor/).

-- How long a task of a kind should take: base + per unit + per line + per metre walked.
-- ENGINEERED standards are entered by a manager and win; HISTORICAL ones are the median of recent
-- finished tasks, refreshed weekly (the rows with samples = 0 are the starting points seeded
-- here). A standard in use has no ended_at; changing one ends it and adds a new row, so the
-- history of standards is kept. warehouse_id 0: every warehouse.
CREATE TABLE IF NOT EXISTS labor_standards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    kind VARCHAR(16) NOT NULL,
    base_seconds REAL NOT NULL DEFAULT 0 CHECK (base_seconds >= 0),
    per_unit_seconds REAL NOT NULL DEFAULT 0 CHECK (per_unit_seconds >= 0),
    per_line_seconds REAL NOT NULL DEFAULT 0 CHECK (per_line_seconds >= 0),
    per_distance_seconds REAL NOT NULL DEFAULT 0 CHECK (per_distance_seconds >= 0),
    source VARCHAR(12) NOT NULL CHECK (source IN ('ENGINEERED', 'HISTORICAL')),
    -- HISTORICAL: how many finished tasks it was worked out from
    samples INTEGER NOT NULL DEFAULT 0,
    effective_from timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    ended_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE INDEX IF NOT EXISTS labor_standards_kind_indx ON labor_standards(kind, warehouse_id, source, ended_at);

INSERT INTO labor_standards (warehouse_id, kind, base_seconds, per_unit_seconds, per_line_seconds, per_distance_seconds, source, effective_from)
SELECT 0, s.kind, s.base, s.per_unit, s.per_line, s.per_distance, 'HISTORICAL', '2000-01-01 00:00:00'
FROM (SELECT 'PICK' AS kind, 30 AS base, 3 AS per_unit, 0 AS per_line, 1 AS per_distance
      UNION ALL SELECT 'MOVE', 90, 0, 0, 1
      UNION ALL SELECT 'REPLENISH', 120, 0, 0, 1
      UNION ALL SELECT 'RECEIVE', 60, 0, 15, 0
      UNION ALL SELECT 'PUTAWAY', 90, 0, 0, 1
      UNION ALL SELECT 'COUNT', 45, 0, 30, 0) s
WHERE NOT EXISTS (SELECT 1 FROM labor_standards);

-- Set when a task is settled, after it finishes (labor::settle): what it was, how long it
-- should have taken and how long it took (from its events, pauses left out). done_by is who
-- finished it.
ALTER TABLE work_tasks ADD COLUMN done_by BIGINT REFERENCES users(id);
ALTER TABLE work_tasks ADD COLUMN units BIGINT;
ALTER TABLE work_tasks ADD COLUMN lines INTEGER;
-- metres walked to it (and with it, for a move), on the floor plan
ALTER TABLE work_tasks ADD COLUMN distance_m REAL;
ALTER TABLE work_tasks ADD COLUMN standard_id BIGINT REFERENCES labor_standards(id);
ALTER TABLE work_tasks ADD COLUMN standard_seconds REAL;
-- NULL when it was never started on a handheld (done from the web, or closed by its cause)
ALTER TABLE work_tasks ADD COLUMN actual_seconds INTEGER;
CREATE INDEX IF NOT EXISTS work_tasks_done_by_indx ON work_tasks(done_by, finished_at);

-- Time on work that isn't a task. Starting a task ends the open one.
CREATE TABLE IF NOT EXISTS indirect_activities (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL REFERENCES users(id),
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    -- MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER
    activity VARCHAR(16) NOT NULL,
    started_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    ended_at timestamp,
    note VARCHAR(255),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE INDEX IF NOT EXISTS indirect_activities_user_indx ON indirect_activities(user_id, started_at);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'labor_history_days', '30'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'labor_history_days');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'worker_idle_minutes', '15'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'worker_idle_minutes');
