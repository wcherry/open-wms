-- Holds, quarantine and QC (design.md §16.4, Group B step B4).

-- A hold stops the stock it covers from being allocated, picked, moved out of quarantine or
-- shipped until someone releases it. What it covers depends on its scope:
--   LOT           one lot (scope_id = lots.id)
--   PALLET        every lot on a pallet (scope_id = pallets.id)
--   LOCATION      every lot in a storage location (scope_id = storage_space.id)
--   SKU           every lot of an item (sku)
--   SKU_LOT_CODE  every lot of an item with that lot code (sku + lot_code = lots.scan_code), e.g. a recall
-- warehouse_id 0 means every warehouse (SKU and SKU_LOT_CODE only).
CREATE TABLE IF NOT EXISTS inventory_holds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scope_type VARCHAR(16) NOT NULL CHECK (scope_type IN ('LOT', 'PALLET', 'LOCATION', 'SKU', 'SKU_LOT_CODE')),
    scope_id BIGINT,
    sku VARCHAR(64),
    lot_code VARCHAR(64),
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    reason VARCHAR(16) NOT NULL CHECK (reason IN ('QC_PENDING', 'QC_FAILED', 'DAMAGE', 'RECALL', 'CUSTOMER', 'INVESTIGATION', 'TEMPERATURE')),
    note TEXT,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'RELEASED')),
    -- The QC rule that placed it on receipt
    qc_rule_id BIGINT,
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
        OR (scope_type = 'SKU_LOT_CODE' AND sku IS NOT NULL AND lot_code IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS inventory_holds_active_indx ON inventory_holds(status, scope_type);

-- Which lots each active hold covers. Everything that checks holds reads this one view.
CREATE VIEW IF NOT EXISTS lot_holds_v AS
SELECT l.id AS lot_id, h.id AS hold_id, h.reason, h.scope_type
FROM inventory_holds h
JOIN lots l ON h.status = 'ACTIVE' AND h.active
    AND (h.warehouse_id = 0 OR h.warehouse_id = l.warehouse_id)
    AND ((h.scope_type = 'LOT' AND l.id = h.scope_id)
      OR (h.scope_type = 'PALLET' AND l.pallet_id = h.scope_id)
      OR (h.scope_type = 'LOCATION' AND l.storage_id = h.scope_id)
      OR (h.scope_type = 'SKU' AND l.sku = h.sku)
      OR (h.scope_type = 'SKU_LOT_CODE' AND l.sku = h.sku AND l.scan_code = h.lot_code));

-- Which receipts are inspected. The most specific active rule wins: SKU, then VENDOR (the
-- item's preferred vendor), then ALL; a warehouse's rule before an all-warehouse one (0).
CREATE TABLE IF NOT EXISTS qc_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(128) NOT NULL,
    scope_type VARCHAR(16) NOT NULL CHECK (scope_type IN ('SKU', 'VENDOR', 'ALL')),
    sku VARCHAR(64),
    vendor_id BIGINT,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    -- How much to inspect: a fixed quantity, or a percentage of the lot (at least 1 unit)
    sample_qty BIGINT,
    sample_pct BIGINT,
    -- The checklist: a JSON array of strings
    checklist TEXT NOT NULL DEFAULT '[]',
    on_fail VARCHAR(16) NOT NULL DEFAULT 'HOLD' CHECK (on_fail IN ('HOLD', 'REJECT')),
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    CHECK ((scope_type = 'SKU' AND sku IS NOT NULL) OR (scope_type = 'VENDOR' AND vendor_id IS NOT NULL) OR scope_type = 'ALL')
);

CREATE TABLE IF NOT EXISTS qc_inspections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    lot_id BIGINT NOT NULL,
    hold_id BIGINT,
    qc_rule_id BIGINT,
    sample_qty BIGINT NOT NULL,
    -- JSON array of {item, passed, note?}
    results TEXT NOT NULL DEFAULT '[]',
    result VARCHAR(8) NOT NULL CHECK (result IN ('PASS', 'FAIL')),
    note TEXT,
    -- The QUALITY_REJECT adjustment a failed REJECT rule made
    adjustment_id BIGINT,
    inspected_by BIGINT NOT NULL,
    inspected_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    photo_content_type VARCHAR(32),
    photo_data BLOB,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (lot_id) REFERENCES lots(id)
);
CREATE INDEX IF NOT EXISTS qc_inspections_lot_indx ON qc_inspections(lot_id);

-- A QC_PENDING hold older than this raises QC_OVERDUE.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'qc_overdue_hours', '24'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'qc_overdue_hours');
