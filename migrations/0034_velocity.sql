-- Group E step E1: ABC velocity analysis (agent_docs/design.md §20.1).
--
-- A daily job ranks each warehouse's SKUs by how fast they move over a window (pick lines by
-- default, or units or value) and classes them A, B, C, or N (stock but no picks). The result is
-- stored and dated; a class can be locked by hand.

-- Daily jobs (velocity, space snapshots): when each last ran, so they run once a day even across
-- restarts. One database per tenant, so no tenant column.
CREATE TABLE IF NOT EXISTS job_runs (
    job VARCHAR(32) PRIMARY KEY,
    last_run_on DATE NOT NULL,
    last_run_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    note VARCHAR(255)
);

CREATE TABLE IF NOT EXISTS item_velocity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    sku VARCHAR(64) NOT NULL,
    window_days INTEGER NOT NULL,
    -- picks (and kit builds consuming it) in the window
    pick_lines BIGINT NOT NULL DEFAULT 0,
    -- base units picked
    units BIGINT NOT NULL DEFAULT 0,
    -- units × cost (design.md §16.10)
    value REAL NOT NULL DEFAULT 0,
    -- distinct orders picked for
    orders BIGINT NOT NULL DEFAULT 0,
    avg_daily_units REAL NOT NULL DEFAULT 0,
    -- 1 = fastest; ties share a rank
    rank INTEGER NOT NULL,
    -- the share of the basis taken by the SKUs ranked above it, in % (what decides the class)
    share_before REAL NOT NULL DEFAULT 0,
    abc_class VARCHAR(1) NOT NULL CHECK (abc_class IN ('A', 'B', 'C', 'N')),
    -- the class the numbers give; differs from abc_class only when it is locked
    computed_class VARCHAR(1) NOT NULL CHECK (computed_class IN ('A', 'B', 'C', 'N')),
    class_locked BOOL NOT NULL DEFAULT false,
    basis VARCHAR(12) NOT NULL,
    computed_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    locked_by BIGINT,
    locked_at timestamp
);
CREATE UNIQUE INDEX IF NOT EXISTS item_velocity_sku_uindx ON item_velocity(warehouse_id, sku);
CREATE INDEX IF NOT EXISTS item_velocity_class_indx ON item_velocity(warehouse_id, abc_class);

-- One row per SKU and run where its class changed (the first class too: old_class NULL).
CREATE TABLE IF NOT EXISTS item_velocity_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    old_class VARCHAR(1),
    new_class VARCHAR(1) NOT NULL,
    -- RUN, or LOCK when set by hand
    source VARCHAR(8) NOT NULL DEFAULT 'RUN',
    changed_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    changed_by BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS item_velocity_history_indx ON item_velocity_history(warehouse_id, sku, changed_at);

-- Picks by type and time, for the window (the roadmap's performance note)
CREATE INDEX IF NOT EXISTS inventory_txn_type_indx ON inventory_transactions(warehouse_id, txn_type, created_at);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'abc_window_days' AS n, '90' AS v
    UNION ALL SELECT 'abc_basis', 'PICK_LINES'
    UNION ALL SELECT 'abc_a_pct', '80'
    UNION ALL SELECT 'abc_b_pct', '95'
    UNION ALL SELECT 'abc_run_hour', '2'
    UNION ALL SELECT 'cycle_count_interval_days_a', '30'
    UNION ALL SELECT 'cycle_count_interval_days_b', '60'
    UNION ALL SELECT 'cycle_count_interval_days_c', '90'
    UNION ALL SELECT 'face_min_days', '1'
    UNION ALL SELECT 'face_max_days', '3'
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
