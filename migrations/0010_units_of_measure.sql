-- Group B step B5: units of measure and packaging (agent_docs/design.md §16.2).
--
-- Every stored quantity stays in the item's base unit (the smallest unit handled). An item's
-- other units (inner, case, pallet...) say how many base units they hold, and are converted at
-- the API edge. A unit can carry its own GTIN, so scanning a case barcode means "12 of these".
-- The base unit's weight and size are the item's own `default_uom_*` columns.
CREATE TABLE IF NOT EXISTS item_uoms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    item_id BIGINT NOT NULL,
    uom_code VARCHAR(16) NOT NULL,
    name VARCHAR(64),
    qty_in_base BIGINT NOT NULL CHECK (qty_in_base > 0),
    is_base BOOL NOT NULL DEFAULT false,
    gtin VARCHAR(14),
    weight DECIMAL,
    height DECIMAL,
    width DECIMAL,
    depth DECIMAL,
    is_receiving_default BOOL NOT NULL DEFAULT false,
    is_picking_default BOOL NOT NULL DEFAULT false,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (item_id) REFERENCES items(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS item_uoms_code_uindx ON item_uoms(item_id, uom_code) WHERE active;
CREATE UNIQUE INDEX IF NOT EXISTS item_uoms_base_uindx ON item_uoms(item_id) WHERE active AND is_base;
CREATE UNIQUE INDEX IF NOT EXISTS item_uoms_gtin_uindx ON item_uoms(gtin) WHERE active AND gtin IS NOT NULL;

-- Items get their base unit from inventory::uom::ensure_base_units: at startup (after the demo
-- data, which is loaded after these migrations) and whenever items are created.
