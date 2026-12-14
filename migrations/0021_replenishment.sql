-- Group B step B6: replenishment of pick faces (agent_docs/design.md §16.6).

-- A pick face is a location that holds one SKU for picking, refilled from reserve between
-- `min_qty` and `max_qty` (base units). A location is a pick face because it has an active row
-- here (decision D1, as built: roles are derived, not a zone_type column): QUARANTINE and
-- CROSS_DOCK stay space types, and everything else is reserve. `replenish_uom` rounds the
-- quantity moved (e.g. whole cases); empty means base units.
CREATE TABLE IF NOT EXISTS pick_faces (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    storage_id BIGINT NOT NULL REFERENCES storage_space(id),
    sku VARCHAR(64) NOT NULL,
    min_qty BIGINT NOT NULL CHECK (min_qty >= 0),
    max_qty BIGINT NOT NULL CHECK (max_qty > 0),
    replenish_uom VARCHAR(16),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT,
    CHECK (max_qty >= min_qty)
);
-- One SKU per face (a SKU may have several faces).
CREATE UNIQUE INDEX IF NOT EXISTS pick_faces_storage_uindx ON pick_faces(storage_id) WHERE active;
CREATE INDEX IF NOT EXISTS pick_faces_sku_indx ON pick_faces(warehouse_id, sku);

-- An order line of at least this many base units is picked from reserve first (full cases or
-- pallets) rather than from the pick face; 0 = always prefer the face.
INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'pick_from_reserve_threshold', '0');
