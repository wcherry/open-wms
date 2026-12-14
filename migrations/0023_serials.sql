-- Group B step B8: serial number tracking (agent_docs/design.md §16.8).

-- NONE: no serials. OUTBOUND: serials are captured when picked. FULL: every unit has a serial
-- from receipt (registered on the incoming lot), through moves, to the customer.
ALTER TABLE items ADD COLUMN serial_tracking VARCHAR(8) NOT NULL DEFAULT 'NONE'
    CHECK (serial_tracking IN ('NONE', 'OUTBOUND', 'FULL'));

-- One row per unit. EXPECTED: registered on a lot not yet received. The lot says where it is.
CREATE TABLE IF NOT EXISTS serials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sku VARCHAR(64) NOT NULL,
    serial VARCHAR(64) NOT NULL,
    lot_id BIGINT REFERENCES lots(id),
    status VARCHAR(10) NOT NULL DEFAULT 'IN_STOCK'
        CHECK (status IN ('EXPECTED', 'IN_STOCK', 'PICKED', 'SHIPPED', 'RETURNED', 'SCRAPPED')),
    received_at timestamp,
    shipped_at timestamp,
    order_id BIGINT,
    load_id BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT
);
CREATE UNIQUE INDEX IF NOT EXISTS serials_sku_serial_uindx ON serials(sku, serial);
CREATE INDEX IF NOT EXISTS serials_lot_indx ON serials(lot_id, status);

-- What happened to each serial, and what did it (a pick, load, move or lot).
CREATE TABLE IF NOT EXISTS serial_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    serial_id BIGINT NOT NULL REFERENCES serials(id),
    event VARCHAR(12) NOT NULL,
    lot_id BIGINT,
    ref_type VARCHAR(24),
    ref_id BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT
);
CREATE INDEX IF NOT EXISTS serial_events_serial_indx ON serial_events(serial_id);
