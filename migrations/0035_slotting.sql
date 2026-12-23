-- Group E step E2: slotting optimization (agent_docs/design.md §20.3).

-- What slotting needs of a location: the height of its shelf floor above the ground (in the
-- shelf sizes' units), the most weight it takes, and whether slotting may use it at all.
ALTER TABLE storage_space ADD COLUMN level_height REAL;
ALTER TABLE storage_space ADD COLUMN max_weight REAL;
ALTER TABLE storage_space ADD COLUMN slottable BOOL NOT NULL DEFAULT true;

-- A run's proposal, kept as it was made.
CREATE TABLE IF NOT EXISTS slotting_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    scope VARCHAR(16) NOT NULL CHECK (scope IN ('PICK_FACES', 'ALL')),
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'APPLIED', 'DISCARDED')),
    -- MAP (distance to the nearest outbound dock) or SEQUENCE (pick_sequence)
    cost_mode VARCHAR(16) NOT NULL,
    -- The settings it used, as JSON
    settings TEXT NOT NULL DEFAULT '{}',
    moves BIGINT NOT NULL DEFAULT 0,
    expected_saving REAL NOT NULL DEFAULT 0,
    -- Average travel cost per pick, weighted by velocity, now and with every move made
    cost_before REAL,
    cost_after REAL,
    -- Share (%) of A picks from locations in the golden zone, now and after
    golden_a_before REAL,
    golden_a_after REAL,
    note TEXT,
    created_by BIGINT NOT NULL DEFAULT 0,
    created_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    applied_by BIGINT,
    applied_at timestamp
);
CREATE INDEX IF NOT EXISTS slotting_runs_warehouse_indx ON slotting_runs(warehouse_id, created_at);

-- One SKU's move. Two SKUs trading places are a swap pair (each names the other); a swap goes
-- through a temporary location (via_storage_id): the faster SKU goes out to it, the other comes
-- in, then the faster one goes on to its new place. Its MOVE tasks are work_tasks with
-- ref_type SLOTTING_MOVE and ref_id = this id.
CREATE TABLE IF NOT EXISTS slotting_moves (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id BIGINT NOT NULL REFERENCES slotting_runs(id),
    sku VARCHAR(64) NOT NULL,
    -- The pick face that follows the stock, when it is one
    face_id BIGINT,
    from_storage_id BIGINT NOT NULL REFERENCES storage_space(id),
    to_storage_id BIGINT NOT NULL REFERENCES storage_space(id),
    swap_with_move_id BIGINT,
    via_storage_id BIGINT REFERENCES storage_space(id),
    -- Base units of the SKU at from (and at to) when the run was made, to tell stale moves
    qty BIGINT NOT NULL DEFAULT 0,
    velocity REAL NOT NULL DEFAULT 0,
    from_cost REAL NOT NULL,
    to_cost REAL NOT NULL,
    travel_saving REAL NOT NULL DEFAULT 0,
    reason TEXT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'PROPOSED' CHECK (status IN ('PROPOSED', 'ACCEPTED', 'REJECTED', 'TASKED', 'DONE', 'SKIPPED')),
    -- While TASKED: DIRECT, TO_TEMP, WAITING (out at the temporary location), SWAP_IN or FROM_TEMP
    phase VARCHAR(16),
    skip_reason TEXT,
    done_at timestamp
);
CREATE INDEX IF NOT EXISTS slotting_moves_run_indx ON slotting_moves(run_id);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'golden_zone_min' AS n, '24' AS v
    UNION ALL SELECT 'golden_zone_max', '60'
    UNION ALL SELECT 'golden_zone_weight', '2'
    UNION ALL SELECT 'slotting_max_moves', '50'
    UNION ALL SELECT 'slotting_min_saving', '1'
    UNION ALL SELECT 'heavy_item_weight', '50'
    UNION ALL SELECT 'slotting_min_coverage_pct', '50'
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
