-- Group A step A9: parcel shipping through a provider such as EasyPost (agent_docs/design.md §17.9).

-- A carton's parcel shipment: rated (the provider's shipment and its quotes), then labeled,
-- and then voided, manifested (closed out for the day) or delivered.
CREATE TABLE IF NOT EXISTS parcel_shipments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    carton_id BIGINT NOT NULL,
    order_id BIGINT NOT NULL,
    load_id BIGINT,
    -- EASYPOST, and the provider's id for the shipment
    provider VARCHAR(32) NOT NULL,
    provider_shipment_id VARCHAR(128) NOT NULL,
    -- RATED, LABELED, VOIDED, MANIFESTED or DELIVERED
    status VARCHAR(16) NOT NULL DEFAULT 'RATED',
    -- The quotes, as JSON, so a label can only be bought at a quoted rate
    rates TEXT NOT NULL DEFAULT '[]',
    rate_id VARCHAR(128),
    carrier VARCHAR(64),
    service VARCHAR(64),
    rate DECIMAL,
    currency VARCHAR(8),
    delivery_date timestamp,
    tracking_number VARCHAR(64),
    -- The label as bought (PDF), kept like maintenance photos
    label_content_type VARCHAR(64),
    label_data BLOB,
    -- The provider's latest tracking status (e.g. in_transit, delivered)
    tracking_status VARCHAR(32),
    manifest_id VARCHAR(128),
    manifest_url VARCHAR(1024),
    manifested_at timestamp,
    delivered_at timestamp,
    voided_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (carton_id) REFERENCES cartons(id),
    FOREIGN KEY (order_id) REFERENCES orders(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);
-- At most one live label per carton
CREATE UNIQUE INDEX IF NOT EXISTS parcel_shipments_label_uindx ON parcel_shipments(carton_id) WHERE status IN ('LABELED', 'MANIFESTED', 'DELIVERED');
CREATE INDEX IF NOT EXISTS parcel_shipments_carton_indx ON parcel_shipments(carton_id, status);
CREATE INDEX IF NOT EXISTS parcel_shipments_tracking_indx ON parcel_shipments(tracking_number);
CREATE INDEX IF NOT EXISTS parcel_shipments_manifest_indx ON parcel_shipments(warehouse_id, status, carrier);

-- The units carton weights and sizes are in (the items' units), converted for the provider.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'parcel_weight_unit', 'LB'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'parcel_weight_unit');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'parcel_length_unit', 'IN'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'parcel_length_unit');
