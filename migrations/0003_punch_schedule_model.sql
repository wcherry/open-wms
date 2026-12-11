-- One punch model and one schedule model (T6 / KI-20, agent_docs/design.md §12).
-- Punches live in timeclock, linked to the shift assignment they were made against.
-- Schedules are shifts + shift_workers; the parallel `schedules` table is retired.

-- Punches: link each punch to the shift assignment it was made against.
ALTER TABLE timeclock ADD COLUMN shift_worker_id BIGINT REFERENCES shift_workers(id);
CREATE INDEX IF NOT EXISTS timeclock_user_clock_in_indx ON timeclock(user_id, clock_in);

-- Assignments only: clock times now live in timeclock.
ALTER TABLE shift_workers DROP COLUMN clock_in;
ALTER TABLE shift_workers DROP COLUMN clock_out;
CREATE UNIQUE INDEX IF NOT EXISTS shift_workers_shift_worker_uniq ON shift_workers(shift_id, worker_id);

-- One record per shift per warehouse, e.g. ('2026-12-14-1', 08:00-16:00).
CREATE UNIQUE INDEX IF NOT EXISTS shifts_warehouse_shift_uniq ON shifts(warehouse_id, shift_id);

-- Retire the parallel schedule model. schedule_pallets is empty and referenced schedules(id),
-- so recreate it against shift_workers.
DROP TABLE schedule_pallets;
DROP TABLE schedules;
CREATE TABLE schedule_pallets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shift_worker_id BIGINT NOT NULL,
    pallet_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    storage_id BIGINT NOT NULL,
    dock_id BIGINT NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (shift_worker_id) REFERENCES shift_workers(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id),
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);
