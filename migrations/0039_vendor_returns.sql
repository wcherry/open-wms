-- Group C step C3: return to vendor (agent_docs/design.md §18.3).
-- (The serial status RETURNED_TO_VENDOR came with migration 0037's rebuild of serials.)

-- Stock sent back to a supplier: DRAFT → PICKING (a shipping load picks exactly the named lots)
-- → SHIPPED (it left: RTV ledger rows) → CLOSED (the vendor's credit confirmed), or CANCELLED
-- before it ships.
CREATE TABLE IF NOT EXISTS vendor_returns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    rtv_number VARCHAR(32) NOT NULL,
    vendor_id BIGINT NOT NULL REFERENCES companies(id),
    -- The vendor's own authorization, often required
    vendor_rma_number VARCHAR(64),
    carrier_id BIGINT REFERENCES companies(id),
    ship_date timestamp,
    status VARCHAR(12) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'PICKING', 'SHIPPED', 'CLOSED', 'CANCELLED')),
    load_id BIGINT REFERENCES loads(id),
    shipped_at timestamp,
    closed_at timestamp,
    credit_amount REAL,
    note VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS vendor_returns_number_uindx ON vendor_returns(warehouse_id, rtv_number);
CREATE INDEX IF NOT EXISTS vendor_returns_status_indx ON vendor_returns(warehouse_id, status);

-- Always a named lot: a vendor return is about specific stock.
CREATE TABLE IF NOT EXISTS vendor_return_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vendor_return_id BIGINT NOT NULL REFERENCES vendor_returns(id),
    lot_id BIGINT NOT NULL REFERENCES lots(id),
    sku VARCHAR(64) NOT NULL,
    -- Base units
    qty BIGINT NOT NULL CHECK (qty > 0),
    reason VARCHAR(12) NOT NULL CHECK (reason IN ('RETURN', 'QC_FAILED', 'RECALL', 'DAMAGE', 'EXPIRED', 'OTHER')),
    -- What it came from: an RMA, a QC inspection or a recall, for people
    source_ref VARCHAR(64),
    note VARCHAR(255),
    -- The pick that takes it, once picking starts
    pick_id BIGINT REFERENCES picks(id),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS vendor_return_lines_rtv_indx ON vendor_return_lines(vendor_return_id);
CREATE INDEX IF NOT EXISTS vendor_return_lines_lot_indx ON vendor_return_lines(lot_id);

-- The vendor return a shipping load ships (the one path where held stock is picked and shipped).
ALTER TABLE loads ADD COLUMN vendor_return_id BIGINT REFERENCES vendor_returns(id);

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'rtv_pending_days', '14'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'rtv_pending_days');
