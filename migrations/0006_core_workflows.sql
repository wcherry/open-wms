-- Phase 1: core WMS workflows (agent_docs/design.md §13).

-- ---------------------------------------------------------------- Load lifecycle
-- One status set, advanced by PUT /api/loads/{id}/status:
--   RECEIVING: SCHEDULED -> IN_TRANSIT -> AT_DOCK -> UNLOADING -> COMPLETED
--   SHIPPING:  SCHEDULED -> PICKING    -> AT_DOCK -> LOADING   -> COMPLETED
--   any open load can be CANCELLED.
-- Map the old free-text values onto it.
UPDATE loads SET status = CASE
    WHEN status = 'TRANSIT' AND load_type = 'SHIPPING' THEN 'SCHEDULED'
    WHEN status = 'TRANSIT' THEN 'IN_TRANSIT'
    WHEN status = 'DOCK' AND load_type = 'SHIPPING' THEN 'LOADING'
    WHEN status = 'DOCK' THEN 'AT_DOCK'
    WHEN completed_at IS NOT NULL THEN 'COMPLETED'
    ELSE 'SCHEDULED'
END
WHERE status IS NULL
   OR status NOT IN ('SCHEDULED', 'IN_TRANSIT', 'PICKING', 'AT_DOCK', 'UNLOADING', 'LOADING', 'COMPLETED', 'CANCELLED');

CREATE INDEX IF NOT EXISTS loads_warehouse_expected_indx ON loads(warehouse_id, expected_delivery);

-- ---------------------------------------------------------------- Putaway and the floor map
-- How many pallets a storage space holds, and where it is drawn on the warehouse map
-- (inches from the top-left corner of the layout).
ALTER TABLE storage_space ADD COLUMN capacity INTEGER NOT NULL DEFAULT 1;
ALTER TABLE storage_space ADD COLUMN map_x INTEGER;
ALTER TABLE storage_space ADD COLUMN map_y INTEGER;
ALTER TABLE storage_space ADD COLUMN map_width INTEGER;
ALTER TABLE storage_space ADD COLUMN map_height INTEGER;

ALTER TABLE docks ADD COLUMN map_x INTEGER;
ALTER TABLE docks ADD COLUMN map_y INTEGER;
ALTER TABLE docks ADD COLUMN map_width INTEGER;
ALTER TABLE docks ADD COLUMN map_height INTEGER;

-- One layout per warehouse.
DELETE FROM warehouse_layouts WHERE id NOT IN (SELECT MAX(id) FROM warehouse_layouts GROUP BY warehouse_id);
CREATE UNIQUE INDEX IF NOT EXISTS warehouse_layouts_warehouse_uniq ON warehouse_layouts(warehouse_id);

CREATE INDEX IF NOT EXISTS lots_storage_indx ON lots(storage_id, status);
CREATE INDEX IF NOT EXISTS lots_sku_indx ON lots(warehouse_id, sku, status);

-- ---------------------------------------------------------------- Shipping and picking
-- What a shipping load must carry.
CREATE TABLE IF NOT EXISTS load_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    qty BIGINT NOT NULL CHECK (qty > 0),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (load_id) REFERENCES loads(id)
);
CREATE INDEX IF NOT EXISTS load_lines_load_indx ON load_lines(load_id);

-- A quantity of one lot allocated (FEFO) to a load line. PENDING until a worker picks it onto
-- an outbound pallet, then PICKED; a pending pick can be CANCELLED to release the stock.
CREATE TABLE IF NOT EXISTS picks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT NOT NULL,
    load_line_id BIGINT NOT NULL,
    lot_id BIGINT NOT NULL,
    qty BIGINT NOT NULL CHECK (qty > 0),
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING',
    pallet_id BIGINT,
    picked_lot_id BIGINT,
    picked_by BIGINT,
    picked_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (load_line_id) REFERENCES load_lines(id),
    FOREIGN KEY (lot_id) REFERENCES lots(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (picked_lot_id) REFERENCES lots(id)
);
CREATE INDEX IF NOT EXISTS picks_load_indx ON picks(load_id, status);
CREATE INDEX IF NOT EXISTS picks_lot_indx ON picks(lot_id, status);

-- ---------------------------------------------------------------- Load schedule
-- The persisted output of build_schedule_for_loads: one row per unit of work (a pallet, or a
-- line of a shipping load that has no pallets yet) given to one worker on one shift.
-- Replaces the 0003 table, which needed a storage location before putaway had happened.
DROP TABLE IF EXISTS schedule_pallets;
CREATE TABLE schedule_pallets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shift_id BIGINT NOT NULL,
    shift_worker_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    pallet_id BIGINT,
    dock_id BIGINT,
    start_time timestamp NOT NULL,
    end_time timestamp NOT NULL,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (shift_id) REFERENCES shifts(id),
    FOREIGN KEY (shift_worker_id) REFERENCES shift_workers(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);
CREATE INDEX IF NOT EXISTS schedule_pallets_shift_indx ON schedule_pallets(shift_id);
CREATE INDEX IF NOT EXISTS schedule_pallets_load_indx ON schedule_pallets(load_id);

-- ---------------------------------------------------------------- Maintenance photos
CREATE TABLE IF NOT EXISTS maintenance_photos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    issue_id BIGINT NOT NULL,
    content_type VARCHAR(64) NOT NULL,
    data BLOB NOT NULL,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (issue_id) REFERENCES maintenance_issues(id)
);
CREATE INDEX IF NOT EXISTS maintenance_photos_issue_indx ON maintenance_photos(issue_id);

-- ---------------------------------------------------------------- Settings editor
-- One value per (warehouse, name): keep the newest of any duplicates.
DELETE FROM settings WHERE id NOT IN (SELECT MAX(id) FROM settings GROUP BY warehouse_id, name);
CREATE UNIQUE INDEX IF NOT EXISTS settings_warehouse_name_uniq ON settings(warehouse_id, name);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'default_storage_region', ''
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'default_storage_region');
