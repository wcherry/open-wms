-- Group A steps A5 and A6: packing and ship confirmation (agent_docs/design.md §17.4, §17.5).

-- The boxes a warehouse packs into. Inner sizes and weights are in the same units as the
-- items' (item_uoms / items.default_uom_*). warehouse_id 0 means every warehouse.
CREATE TABLE IF NOT EXISTS carton_types (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    name VARCHAR(64) NOT NULL,
    length DECIMAL NOT NULL CHECK (length > 0),
    width DECIMAL NOT NULL CHECK (width > 0),
    height DECIMAL NOT NULL CHECK (height > 0),
    max_weight DECIMAL NOT NULL CHECK (max_weight > 0),
    tare_weight DECIMAL NOT NULL DEFAULT 0 CHECK (tare_weight >= 0),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS carton_types_name_uindx ON carton_types(warehouse_id, name) WHERE active;

-- A packed box of one order: OPEN → CLOSED → LOADED (when its load ships), or CANCELLED.
CREATE TABLE IF NOT EXISTS cartons (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    order_id BIGINT NOT NULL,
    -- Set by the first item packed: every item in a carton ships on the same load
    load_id BIGINT,
    carton_type_id BIGINT,
    -- SSCC-18, from the carton's id and the gs1_company_prefix setting
    scan_code VARCHAR(18),
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN',
    -- Measured when closed, and what the items and box should weigh
    weight DECIMAL,
    expected_weight DECIMAL,
    weight_override_note VARCHAR(256),
    length DECIMAL,
    width DECIMAL,
    height DECIMAL,
    -- The parcel carrier's tracking number (A9)
    tracking_number VARCHAR(64),
    packed_by BIGINT,
    closed_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (order_id) REFERENCES orders(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (carton_type_id) REFERENCES carton_types(id),
    FOREIGN KEY (packed_by) REFERENCES users(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS cartons_scan_code_uindx ON cartons(scan_code);
CREATE INDEX IF NOT EXISTS cartons_order_indx ON cartons(order_id, status);
CREATE INDEX IF NOT EXISTS cartons_load_indx ON cartons(load_id, status);

-- What is in a carton: picked stock of one pick (so of one order line and lot).
CREATE TABLE IF NOT EXISTS carton_contents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    carton_id BIGINT NOT NULL,
    pick_id BIGINT NOT NULL,
    order_line_id BIGINT NOT NULL,
    lot_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    qty BIGINT NOT NULL CHECK (qty > 0),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (carton_id) REFERENCES cartons(id),
    FOREIGN KEY (pick_id) REFERENCES picks(id),
    FOREIGN KEY (order_line_id) REFERENCES order_lines(id),
    FOREIGN KEY (lot_id) REFERENCES lots(id)
);
CREATE INDEX IF NOT EXISTS carton_contents_carton_indx ON carton_contents(carton_id);
CREATE INDEX IF NOT EXISTS carton_contents_pick_indx ON carton_contents(pick_id);

-- Webhook deliveries waiting to be sent or retried (KI-56). Each attempt is still logged in
-- integration_deliveries. PENDING → SENT, or DEAD after webhook_max_attempts.
CREATE TABLE IF NOT EXISTS integration_outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    webhook_id BIGINT NOT NULL,
    event VARCHAR(64) NOT NULL,
    body TEXT NOT NULL,
    status VARCHAR(8) NOT NULL DEFAULT 'PENDING',
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at timestamp DEFAULT CURRENT_TIMESTAMP,
    last_error VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (webhook_id) REFERENCES integration_webhooks(id)
);
CREATE INDEX IF NOT EXISTS integration_outbox_due_indx ON integration_outbox(status, next_attempt_at);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, name, value FROM (
    SELECT 'carton_fill_pct' AS name, '80' AS value
    UNION ALL SELECT 'pack_weight_tolerance_pct', '10'
    UNION ALL SELECT 'gs1_company_prefix', '0000000'
    UNION ALL SELECT 'webhook_max_attempts', '6'
) AS defaults
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = defaults.name);
