-- Group B step B2: inventory moves and transfers between warehouses (agent_docs/design.md §16.5).

-- MOVE tasks (and, from B6, REPLENISH tasks) live in work_tasks next to PICK tasks. A move task
-- moves a lot (all of it, or `qty`) or a whole pallet (`pallet_id`, no lot) from
-- `from_storage_id` to `to_storage_id` (or wherever the worker scans, when it is empty).
-- `ref_type`/`ref_id` say what asked for it: a pick face (B6) or a kit work order (B9).
ALTER TABLE work_tasks ADD COLUMN to_storage_id BIGINT REFERENCES storage_space(id);
ALTER TABLE work_tasks ADD COLUMN qty BIGINT;
ALTER TABLE work_tasks ADD COLUMN pallet_id BIGINT REFERENCES pallets(id);
ALTER TABLE work_tasks ADD COLUMN ref_type VARCHAR(24);
ALTER TABLE work_tasks ADD COLUMN ref_id BIGINT;
ALTER TABLE work_tasks ADD COLUMN note VARCHAR(255);
CREATE INDEX IF NOT EXISTS work_tasks_ref_indx ON work_tasks(ref_type, ref_id);

-- A transfer sends stock from one warehouse to another: DRAFT → PICKING (a shipping load in the
-- sending warehouse is allocated and picked) → IN_TRANSIT (the stock left; a receiving load waits
-- in the other warehouse) → RECEIVED, or CANCELLED before it ships.
CREATE TABLE IF NOT EXISTS transfers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    from_warehouse_id BIGINT NOT NULL,
    to_warehouse_id BIGINT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'PICKING', 'IN_TRANSIT', 'RECEIVED', 'CANCELLED')),
    ship_date timestamp,
    expected_date timestamp,
    carrier VARCHAR(128),
    note VARCHAR(255),
    shipping_load_id BIGINT,
    receiving_load_id BIGINT,
    shipped_at timestamp,
    received_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    CHECK (from_warehouse_id <> to_warehouse_id),
    FOREIGN KEY (from_warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (to_warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (shipping_load_id) REFERENCES loads(id),
    FOREIGN KEY (receiving_load_id) REFERENCES loads(id)
);
CREATE INDEX IF NOT EXISTS transfers_status_indx ON transfers(status, from_warehouse_id, to_warehouse_id);

CREATE TABLE IF NOT EXISTS transfer_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    transfer_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    -- base units
    qty BIGINT NOT NULL CHECK (qty > 0),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (transfer_id) REFERENCES transfers(id)
);

-- The transfer a shipping or receiving load belongs to.
ALTER TABLE loads ADD COLUMN transfer_id BIGINT REFERENCES transfers(id);

-- How long past its expected date a transfer may be in transit before TRANSFER_OVERDUE.
INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'transfer_overdue_grace_hours', '24');
