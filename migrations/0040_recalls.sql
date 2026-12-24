-- Group C step C4: recalls (agent_docs/design.md §18.4).
-- (The hold scope SKU_DATE_RANGE and inventory_holds.recall_id came with migration 0037.)

-- DRAFT → ACTIVE (holds placed; nothing shipped) or RECOVERING (stock is out with customers)
-- → CLOSED. Closing never releases the holds.
CREATE TABLE IF NOT EXISTS recalls (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recall_number VARCHAR(32) NOT NULL UNIQUE,
    sku VARCHAR(64) NOT NULL,
    -- 0 for every warehouse
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    source VARCHAR(10) NOT NULL CHECK (source IN ('VENDOR', 'REGULATOR', 'INTERNAL')),
    severity VARCHAR(10) NOT NULL CHECK (severity IN ('CLASS_I', 'CLASS_II', 'CLASS_III', 'WITHDRAWAL')),
    reason VARCHAR(512) NOT NULL,
    -- What returns and stock should become: QUARANTINE, RETURN_TO_VENDOR or DISPOSE (never RESTOCK)
    disposition VARCHAR(16) NOT NULL DEFAULT 'QUARANTINE' CHECK (disposition IN ('QUARANTINE', 'RETURN_TO_VENDOR', 'DISPOSE')),
    -- The supplier's or regulator's reference
    external_ref VARCHAR(64),
    status VARCHAR(10) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ACTIVE', 'RECOVERING', 'CLOSED')),
    opened_by BIGINT,
    opened_at timestamp,
    closed_by BIGINT,
    closed_at timestamp,
    note VARCHAR(512),
    close_note VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE INDEX IF NOT EXISTS recalls_status_indx ON recalls(status, sku);

-- What a recall covers, one or more per recall: lot codes, a best-by range, a receipt date
-- range, or serial numbers.
CREATE TABLE IF NOT EXISTS recall_scopes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recall_id BIGINT NOT NULL REFERENCES recalls(id),
    scope_type VARCHAR(10) NOT NULL CHECK (scope_type IN ('LOT_CODES', 'BEST_BY', 'RECEIVED', 'SERIALS')),
    -- LOT_CODES and SERIALS: a JSON array of strings
    vals TEXT,
    date_from DATE,
    date_to DATE,
    CHECK ((scope_type IN ('LOT_CODES', 'SERIALS') AND vals IS NOT NULL)
        OR (scope_type IN ('BEST_BY', 'RECEIVED') AND date_from IS NOT NULL AND date_to IS NOT NULL AND date_from <= date_to))
);
CREATE INDEX IF NOT EXISTS recall_scopes_recall_indx ON recall_scopes(recall_id);

-- Who received recalled stock: worked out on activation from the shipped picks, then tracked.
CREATE TABLE IF NOT EXISTS recall_customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recall_id BIGINT NOT NULL REFERENCES recalls(id),
    customer_id BIGINT REFERENCES companies(id),
    order_id BIGINT REFERENCES orders(id),
    order_line_id BIGINT REFERENCES order_lines(id),
    customer_name VARCHAR(256),
    qty_shipped BIGINT NOT NULL DEFAULT 0,
    qty_recovered BIGINT NOT NULL DEFAULT 0,
    -- The RECALL RMA opened for it (recall_auto_rma)
    rma_id BIGINT REFERENCES rmas(id),
    notified_at timestamp,
    notified_by BIGINT,
    status VARCHAR(12) NOT NULL DEFAULT 'TO_NOTIFY' CHECK (status IN ('TO_NOTIFY', 'NOTIFIED', 'RECOVERED', 'WRITTEN_OFF')),
    note VARCHAR(255),
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS recall_customers_recall_indx ON recall_customers(recall_id);
CREATE UNIQUE INDEX IF NOT EXISTS recall_customers_line_uindx ON recall_customers(recall_id, order_line_id);

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'recall_auto_rma', 'false'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'recall_auto_rma');
