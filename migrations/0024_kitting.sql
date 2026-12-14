-- Group B step B9: kitting and light assembly (agent_docs/design.md §16.9).

-- A kit's bill of materials, versioned: the latest active version effective now is used.
CREATE TABLE IF NOT EXISTS kit_boms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kit_sku VARCHAR(64) NOT NULL,
    effective_from timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT
);
CREATE INDEX IF NOT EXISTS kit_boms_sku_indx ON kit_boms(kit_sku, effective_from);

CREATE TABLE IF NOT EXISTS kit_bom_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bom_id BIGINT NOT NULL REFERENCES kit_boms(id),
    component_sku VARCHAR(64) NOT NULL,
    -- Base units of the component in one kit
    qty BIGINT NOT NULL CHECK (qty > 0)
);
CREATE INDEX IF NOT EXISTS kit_bom_lines_bom_indx ON kit_bom_lines(bom_id);

-- Building kits (BUILD) or breaking them back into components (BREAK) at an assembly location:
-- PLANNED → PICKING (MOVE tasks bring the stock to the assembly location) → BUILDING (all of it
-- is there) → DONE, or CANCELLED before it is done.
CREATE TABLE IF NOT EXISTS kit_work_orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    direction VARCHAR(5) NOT NULL DEFAULT 'BUILD' CHECK (direction IN ('BUILD', 'BREAK')),
    kit_sku VARCHAR(64) NOT NULL,
    bom_id BIGINT NOT NULL REFERENCES kit_boms(id),
    qty BIGINT NOT NULL CHECK (qty > 0),
    status VARCHAR(10) NOT NULL DEFAULT 'PLANNED' CHECK (status IN ('PLANNED', 'PICKING', 'BUILDING', 'DONE', 'CANCELLED')),
    assembly_storage_id BIGINT NOT NULL REFERENCES storage_space(id),
    -- BREAK: the kit lot broken
    source_lot_id BIGINT REFERENCES lots(id),
    -- BUILD: the kit lot made
    result_lot_id BIGINT REFERENCES lots(id),
    due_at timestamp,
    note VARCHAR(255),
    finished_at timestamp,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT
);
CREATE INDEX IF NOT EXISTS kit_work_orders_status_indx ON kit_work_orders(warehouse_id, status);
