-- Group A step A3: floor work as stored tasks, starting with picks (agent_docs/design.md §17.3).
--
-- One table for every kind of task (decision D1 in roadmaps/group-a-outbound.md): only PICK
-- for now; putaway, replenishment and moves join it later. A PICK task follows its pick: it is
-- created when the pick is allocated and closed when the pick is made or cancelled
-- (tasks::service::sync_pick_tasks).

CREATE TABLE IF NOT EXISTS work_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    kind VARCHAR(16) NOT NULL DEFAULT 'PICK',
    -- OPEN → ASSIGNED → IN_PROGRESS → DONE, or SHORT / CANCELLED
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN',
    pick_id BIGINT,
    -- The lot picked from. A SHORT task holds its short_qty of this lot off allocation until
    -- the lot's location is counted (picking::allocate_in).
    lot_id BIGINT,
    load_id BIGINT,
    assigned_to BIGINT,
    -- 1 (most urgent) to 5
    priority TINYINT NOT NULL DEFAULT 3 CHECK (priority BETWEEN 1 AND 5),
    from_storage_id BIGINT,
    started_at timestamp,
    finished_at timestamp,
    short_qty BIGINT,
    short_reason VARCHAR(256),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (pick_id) REFERENCES picks(id),
    FOREIGN KEY (lot_id) REFERENCES lots(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (assigned_to) REFERENCES users(id),
    FOREIGN KEY (from_storage_id) REFERENCES storage_space(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS work_tasks_pick_uindx ON work_tasks(pick_id) WHERE kind = 'PICK' AND active;
CREATE INDEX IF NOT EXISTS work_tasks_queue_indx ON work_tasks(warehouse_id, status, assigned_to);

-- Where a location comes in the walk, for warehouses whose location names don't sort into a
-- sensible path. Locations without one are walked by region, then name.
ALTER TABLE storage_space ADD COLUMN pick_sequence INTEGER;

-- Picks already allocated get their tasks.
INSERT INTO work_tasks (warehouse_id, kind, status, pick_id, lot_id, load_id, from_storage_id, created_by, updated_by)
SELECT l.warehouse_id, 'PICK', 'OPEN', p.id, p.lot_id, p.load_id, lo.storage_id, p.created_by, p.created_by
FROM picks p JOIN loads l ON l.id = p.load_id JOIN lots lo ON lo.id = p.lot_id
WHERE p.status = 'PENDING' AND p.active;
