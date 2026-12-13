-- Group B step B3: adjustments with reason codes and approval (agent_docs/design.md §16.3).

-- Why stock was adjusted. direction: IN (gains only), OUT (losses only) or BOTH.
CREATE TABLE IF NOT EXISTS adjustment_reasons (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code VARCHAR(32) NOT NULL,
    description VARCHAR(256) NOT NULL,
    direction VARCHAR(8) NOT NULL DEFAULT 'BOTH' CHECK (direction IN ('IN', 'OUT', 'BOTH')),
    -- Every adjustment with this reason waits for approval, whatever its size
    requires_approval BOOL NOT NULL DEFAULT false,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS adjustment_reasons_code_uindx ON adjustment_reasons(code);

INSERT INTO adjustment_reasons (code, description, direction) SELECT 'DAMAGED', 'Damaged in the warehouse', 'OUT' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'DAMAGED');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'LOST', 'Lost or stolen', 'OUT' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'LOST');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'FOUND', 'Found stock', 'IN' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'FOUND');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'EXPIRED', 'Expired and disposed of', 'OUT' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'EXPIRED');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'QUALITY_REJECT', 'Failed a quality check', 'OUT' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'QUALITY_REJECT');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'SAMPLE', 'Taken as a sample', 'OUT' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'SAMPLE');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'CORRECTION', 'Correcting a mistake', 'BOTH' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'CORRECTION');
INSERT INTO adjustment_reasons (code, description, direction) SELECT 'COUNT_VARIANCE', 'A cycle count''s variance was accepted', 'BOTH' WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'COUNT_VARIANCE');

-- A change to a lot's quantity with a reason: posted at once, or waiting for a second person.
-- PENDING_APPROVAL → POSTED or REJECTED. Count variances and disposals are recorded here too.
CREATE TABLE IF NOT EXISTS adjustments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    lot_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    storage_id BIGINT,
    -- In base units: the lot before the request, the change, and the lot once posted
    qty_before BIGINT NOT NULL,
    qty_delta BIGINT NOT NULL CHECK (qty_delta <> 0),
    qty_after BIGINT,
    -- The item's unit cost when requested, for the value threshold and the report
    unit_cost DECIMAL,
    reason_code VARCHAR(32) NOT NULL,
    note VARCHAR(512),
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING_APPROVAL',
    -- What it came from, when not a request: CYCLE_COUNT or EXCEPTION
    ref_type VARCHAR(32),
    ref_id BIGINT,
    requested_by BIGINT NOT NULL,
    decided_by BIGINT,
    decided_at timestamp,
    decision_note VARCHAR(512),
    posted_at timestamp,
    photo_content_type VARCHAR(64),
    photo_data BLOB,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (lot_id) REFERENCES lots(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id),
    FOREIGN KEY (requested_by) REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS adjustments_status_indx ON adjustments(warehouse_id, status);
CREATE INDEX IF NOT EXISTS adjustments_lot_indx ON adjustments(lot_id);
CREATE INDEX IF NOT EXISTS adjustments_posted_indx ON adjustments(posted_at);

-- An adjustment larger than this many base units, or this value (units × unit cost), waits
-- for approval. 0 turns the check off.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'adjustment_approval_units', '100'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'adjustment_approval_units');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'adjustment_approval_value', '1000'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'adjustment_approval_value');
