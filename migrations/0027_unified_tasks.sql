-- Unified task management (agent_docs/design.md §21.1, Group F's F1): every piece of floor work is
-- a stored task. RECEIVE (a pallet on a docked receiving load), PUTAWAY (a received pallet not
-- yet stored) and COUNT (a pending cycle count) join PICK, MOVE and REPLENISH in work_tasks. They
-- are kept in step with their cause by tasks::floor::sync_floor_tasks, which also creates the
-- tasks for work already pending (run at startup).

ALTER TABLE work_tasks ADD COLUMN cycle_count_id BIGINT REFERENCES cycle_counts(id);
-- When the task was claimed from the queue or assigned
ALTER TABLE work_tasks ADD COLUMN claimed_at timestamp;
-- When it is due: the wave cutoff or load time (picks), the load time (receiving), the count date
ALTER TABLE work_tasks ADD COLUMN due_at timestamp;
-- The storage region of its first location
ALTER TABLE work_tasks ADD COLUMN zone VARCHAR(64);
-- A supervisor's pause: a held task is never handed out
ALTER TABLE work_tasks ADD COLUMN held BOOL NOT NULL DEFAULT false;
CREATE UNIQUE INDEX IF NOT EXISTS work_tasks_receive_uindx ON work_tasks(pallet_id) WHERE kind = 'RECEIVE' AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS');
CREATE UNIQUE INDEX IF NOT EXISTS work_tasks_putaway_uindx ON work_tasks(pallet_id) WHERE kind = 'PUTAWAY' AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS');
CREATE UNIQUE INDEX IF NOT EXISTS work_tasks_count_uindx ON work_tasks(cycle_count_id) WHERE kind = 'COUNT' AND active;
CREATE INDEX IF NOT EXISTS work_tasks_kind_indx ON work_tasks(warehouse_id, kind, status);

-- What happened to a task, and when: the time record labor productivity (F2) reads. A task's
-- creation is its created_at.
CREATE TABLE IF NOT EXISTS work_task_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id BIGINT NOT NULL REFERENCES work_tasks(id),
    -- CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, HELD, RELEASED, DONE, SHORT or CANCELLED
    event VARCHAR(16) NOT NULL,
    user_id BIGINT,
    at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    detail VARCHAR(255)
);
CREATE INDEX IF NOT EXISTS work_task_events_task_indx ON work_task_events(task_id, at);
CREATE INDEX IF NOT EXISTS work_task_events_user_indx ON work_task_events(user_id, event, at);

-- The kinds of task a worker may be given, in the order they prefer them. None: by their role.
CREATE TABLE IF NOT EXISTS worker_task_kinds (
    user_id BIGINT NOT NULL REFERENCES users(id),
    kind VARCHAR(16) NOT NULL,
    rank INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, kind)
);

-- The storage regions a worker works in. None: all of them.
CREATE TABLE IF NOT EXISTS worker_zones (
    user_id BIGINT NOT NULL REFERENCES users(id),
    region VARCHAR(64) NOT NULL,
    PRIMARY KEY (user_id, region)
);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'task_skip_minutes', '10'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'task_skip_minutes');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'task_stalled_minutes', '30'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'task_stalled_minutes');
