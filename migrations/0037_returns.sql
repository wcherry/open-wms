-- Group C step C1: return authorizations (RMA) and returns receiving (agent_docs/design.md §18.1).
--
-- This migration also widens the hold and serial CHECK constraints for every Group C step, so
-- the two tables are rebuilt once: the hold reasons RETURN_PENDING (C1), RTV_PENDING and
-- REFURBISH (C2), the hold scope SKU_DATE_RANGE (C4, decision D4) and the serial status
-- RETURNED_TO_VENDOR (C3). SQLite can't alter a CHECK, so each table is copied into a new one.

-- ------------------------------------------------------------------------------ holds

DROP VIEW IF EXISTS lot_holds_v;

CREATE TABLE inventory_holds_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scope_type VARCHAR(16) NOT NULL CHECK (scope_type IN ('LOT', 'PALLET', 'LOCATION', 'SKU', 'SKU_LOT_CODE', 'SKU_DATE_RANGE')),
    scope_id BIGINT,
    sku VARCHAR(64),
    lot_code VARCHAR(64),
    -- SKU_DATE_RANGE: BEST_BY (the lot's best-by date) or RECEIVED (when the lot was received),
    -- from and to inclusive, YYYY-MM-DD
    date_field VARCHAR(8) CHECK (date_field IS NULL OR date_field IN ('BEST_BY', 'RECEIVED')),
    date_from DATE,
    date_to DATE,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    reason VARCHAR(16) NOT NULL CHECK (reason IN ('QC_PENDING', 'QC_FAILED', 'DAMAGE', 'RECALL', 'CUSTOMER', 'INVESTIGATION', 'TEMPERATURE',
        'RETURN_PENDING', 'RTV_PENDING', 'REFURBISH')),
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'RELEASED')),
    -- The QC rule that placed it on receipt
    qc_rule_id BIGINT,
    -- The recall that placed it (C4)
    recall_id BIGINT,
    placed_by BIGINT NOT NULL DEFAULT 0,
    placed_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    released_by BIGINT,
    released_at TIMESTAMP,
    release_note TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    CHECK ((scope_type IN ('LOT', 'PALLET', 'LOCATION') AND scope_id IS NOT NULL)
        OR (scope_type = 'SKU' AND sku IS NOT NULL)
        OR (scope_type = 'SKU_LOT_CODE' AND sku IS NOT NULL AND lot_code IS NOT NULL)
        OR (scope_type = 'SKU_DATE_RANGE' AND sku IS NOT NULL AND date_field IS NOT NULL AND date_from IS NOT NULL AND date_to IS NOT NULL))
);
INSERT INTO inventory_holds_new (id, scope_type, scope_id, sku, lot_code, warehouse_id, reason, note, status, qc_rule_id, placed_by, placed_at,
        released_by, released_at, release_note, created_at, updated_at, created_by, updated_by, active)
    SELECT id, scope_type, scope_id, sku, lot_code, warehouse_id, reason, note, status, qc_rule_id, placed_by, placed_at,
        released_by, released_at, release_note, created_at, updated_at, created_by, updated_by, active
    FROM inventory_holds;
DROP TABLE inventory_holds;
ALTER TABLE inventory_holds_new RENAME TO inventory_holds;
CREATE INDEX IF NOT EXISTS inventory_holds_active_indx ON inventory_holds(status, scope_type);
CREATE INDEX IF NOT EXISTS inventory_holds_recall_indx ON inventory_holds(recall_id);

-- When each lot came into stock: its first receipt in the ledger, else when it was made.
CREATE VIEW IF NOT EXISTS lot_received_v AS
SELECT l.id AS lot_id,
    COALESCE((SELECT MIN(t.created_at) FROM inventory_transactions t
              WHERE t.lot_id = l.id AND t.txn_type IN ('RECEIVE', 'TRANSFER_IN', 'RETURN', 'KIT_BUILD', 'KIT_BREAK')), l.created_at) AS received_at
FROM lots l;

-- Which lots each active hold covers. Everything that checks holds reads this one view.
CREATE VIEW lot_holds_v AS
SELECT l.id AS lot_id, h.id AS hold_id, h.reason, h.scope_type
FROM inventory_holds h
JOIN lots l ON h.status = 'ACTIVE' AND h.active
    AND (h.warehouse_id = 0 OR h.warehouse_id = l.warehouse_id)
    AND ((h.scope_type = 'LOT' AND l.id = h.scope_id)
      OR (h.scope_type = 'PALLET' AND l.pallet_id IN (SELECT t.pallet_id FROM pallet_tree_v t WHERE t.root_id = h.scope_id))
      OR (h.scope_type = 'LOCATION' AND l.storage_id = h.scope_id)
      OR (h.scope_type = 'SKU' AND l.sku = h.sku)
      OR (h.scope_type = 'SKU_LOT_CODE' AND l.sku = h.sku AND l.scan_code = h.lot_code)
      OR (h.scope_type = 'SKU_DATE_RANGE' AND l.sku = h.sku AND h.date_field = 'BEST_BY' AND l.item_best_by_date IS NOT NULL
          AND date(l.item_best_by_date) BETWEEN h.date_from AND h.date_to)
      OR (h.scope_type = 'SKU_DATE_RANGE' AND l.sku = h.sku AND h.date_field = 'RECEIVED'
          AND date((SELECT r.received_at FROM lot_received_v r WHERE r.lot_id = l.id)) BETWEEN h.date_from AND h.date_to));

-- ------------------------------------------------------------------------------ serials

-- serial_events points at serials, so it is rebuilt too: the new events table points at the new
-- serials table, whose rename then carries the reference over (dropping a referenced table would
-- break the foreign key).
CREATE TABLE serials_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sku VARCHAR(64) NOT NULL,
    serial VARCHAR(64) NOT NULL,
    lot_id BIGINT REFERENCES lots(id),
    status VARCHAR(20) NOT NULL DEFAULT 'IN_STOCK'
        CHECK (status IN ('EXPECTED', 'IN_STOCK', 'PICKED', 'SHIPPED', 'RETURNED', 'SCRAPPED', 'RETURNED_TO_VENDOR')),
    received_at timestamp,
    shipped_at timestamp,
    order_id BIGINT,
    load_id BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT,
    -- Why a returned serial was let in although it shipped elsewhere or was unknown (C1)
    note VARCHAR(255)
);
INSERT INTO serials_new (id, sku, serial, lot_id, status, received_at, shipped_at, order_id, load_id, created_at, created_by, updated_at, updated_by)
    SELECT id, sku, serial, lot_id, status, received_at, shipped_at, order_id, load_id, created_at, created_by, updated_at, updated_by FROM serials;
CREATE TABLE serial_events_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    serial_id BIGINT NOT NULL REFERENCES serials_new(id),
    event VARCHAR(20) NOT NULL,
    lot_id BIGINT,
    ref_type VARCHAR(24),
    ref_id BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT
);
INSERT INTO serial_events_new (id, serial_id, event, lot_id, ref_type, ref_id, created_at, created_by)
    SELECT id, serial_id, event, lot_id, ref_type, ref_id, created_at, created_by FROM serial_events;
DROP TABLE serial_events;
DROP TABLE serials;
ALTER TABLE serials_new RENAME TO serials;
ALTER TABLE serial_events_new RENAME TO serial_events;
CREATE UNIQUE INDEX IF NOT EXISTS serials_sku_serial_uindx ON serials(sku, serial);
CREATE INDEX IF NOT EXISTS serials_lot_indx ON serials(lot_id, status);
CREATE INDEX IF NOT EXISTS serial_events_serial_indx ON serial_events(serial_id);

-- ------------------------------------------------------------------------------ RMAs

-- Why a customer sends something back. Edited like adjustment reasons; the ones in use stay.
CREATE TABLE IF NOT EXISTS return_reasons (
    code VARCHAR(32) PRIMARY KEY,
    description VARCHAR(256) NOT NULL,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
INSERT INTO return_reasons (code, description) VALUES
    ('DAMAGED_IN_TRANSIT', 'Damaged in transit'),
    ('DEFECTIVE', 'Defective'),
    ('WRONG_ITEM', 'Wrong item sent'),
    ('NOT_NEEDED', 'No longer needed'),
    ('EXPIRED', 'Expired or short-dated'),
    ('RECALL', 'Recalled'),
    ('OTHER', 'Other');

-- A return authorization: what a customer may send back. CUSTOMER RMAs are made by customer
-- service (or at the dock for a return that came without one: `unauthorized`); RECALL RMAs by
-- a recall (C4). OPEN → PARTIALLY_RECEIVED → RECEIVED → CLOSED, or CANCELLED (nothing received)
-- or EXPIRED (past expires_at with nothing received).
CREATE TABLE IF NOT EXISTS rmas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    rma_number VARCHAR(32) NOT NULL,
    customer_id BIGINT REFERENCES companies(id),
    order_id BIGINT REFERENCES orders(id),
    rma_type VARCHAR(8) NOT NULL DEFAULT 'CUSTOMER' CHECK (rma_type IN ('CUSTOMER', 'RECALL')),
    recall_id BIGINT,
    unauthorized BOOL NOT NULL DEFAULT false,
    status VARCHAR(20) NOT NULL DEFAULT 'OPEN'
        CHECK (status IN ('OPEN', 'PARTIALLY_RECEIVED', 'RECEIVED', 'CLOSED', 'CANCELLED', 'EXPIRED')),
    expires_at timestamp,
    customer_reference VARCHAR(64),
    note VARCHAR(512),
    -- A bulk return arriving on a truck (decision D1)
    load_id BIGINT REFERENCES loads(id),
    closed_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS rmas_number_uindx ON rmas(warehouse_id, rma_number);
CREATE INDEX IF NOT EXISTS rmas_status_indx ON rmas(warehouse_id, status);
CREATE INDEX IF NOT EXISTS rmas_order_indx ON rmas(order_id);

CREATE TABLE IF NOT EXISTS rma_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rma_id BIGINT NOT NULL REFERENCES rmas(id),
    line_number INTEGER NOT NULL,
    sku VARCHAR(64) NOT NULL,
    -- Base units
    qty_authorized BIGINT NOT NULL CHECK (qty_authorized > 0),
    order_line_id BIGINT REFERENCES order_lines(id),
    return_reason VARCHAR(32) NOT NULL,
    expected_lot_code VARCHAR(64),
    -- JSON array of the serials expected back, for tracked items
    serials TEXT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS rma_lines_rma_indx ON rma_lines(rma_id);
CREATE INDEX IF NOT EXISTS rma_lines_order_line_indx ON rma_lines(order_line_id);

-- One row per group of units received against a line: the new lot they became.
CREATE TABLE IF NOT EXISTS rma_receipts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rma_line_id BIGINT NOT NULL REFERENCES rma_lines(id),
    lot_id BIGINT NOT NULL REFERENCES lots(id),
    qty BIGINT NOT NULL CHECK (qty > 0),
    -- As the receiver saw it
    condition VARCHAR(8) NOT NULL CHECK (condition IN ('SEALED', 'OPENED', 'DAMAGED')),
    -- The lot the units shipped from, when known (else the origin is unknown)
    original_lot_id BIGINT REFERENCES lots(id),
    -- More than the line authorized (returns_allow_over_receipt)
    over_receipt BOOL NOT NULL DEFAULT false,
    received_by BIGINT NOT NULL,
    received_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    photo_content_type VARCHAR(32),
    photo_data BLOB
);
CREATE INDEX IF NOT EXISTS rma_receipts_line_indx ON rma_receipts(rma_line_id);
CREATE INDEX IF NOT EXISTS rma_receipts_lot_indx ON rma_receipts(lot_id);

-- A return that came to the dock without an RMA (decision D2): refused, or an RMA made there.
CREATE TABLE IF NOT EXISTS return_arrivals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    customer_id BIGINT REFERENCES companies(id),
    order_number VARCHAR(64),
    tracking_number VARCHAR(64),
    note VARCHAR(512),
    decision VARCHAR(12) NOT NULL CHECK (decision IN ('REFUSED', 'RMA_CREATED')),
    rma_id BIGINT REFERENCES rmas(id),
    recorded_by BIGINT NOT NULL,
    recorded_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    photo_content_type VARCHAR(32),
    photo_data BLOB
);
CREATE INDEX IF NOT EXISTS return_arrivals_warehouse_indx ON return_arrivals(warehouse_id, recorded_at);

-- The return receipt a lot came from; a lot split off it keeps it (disposition, moves).
ALTER TABLE lots ADD COLUMN rma_receipt_id BIGINT REFERENCES rma_receipts(id);

-- A receiving load bringing a bulk return (decision D1).
ALTER TABLE loads ADD COLUMN rma_id BIGINT REFERENCES rmas(id);

-- Picks by the lot they took, for tracing returns and recalls back to what shipped.
CREATE INDEX IF NOT EXISTS picks_picked_lot_indx ON picks(picked_lot_id);
CREATE INDEX IF NOT EXISTS lots_sku_scan_code_indx ON lots(sku, scan_code);

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'rma_valid_days', '30'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'rma_valid_days');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'returns_allow_over_receipt', 'false'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'returns_allow_over_receipt');
