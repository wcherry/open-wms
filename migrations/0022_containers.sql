-- Group B step B7: license plates and nested containers (agent_docs/design.md §16.7).

-- `pallets` stays the container table (as built: no separate `containers` table, so every
-- endpoint, the mobile app and the ledger keep working). A container has a type and may sit in
-- one other container: cases, totes and cartons on a pallet. Nesting is two levels deep.
-- Its LPN is its `scan_code`; new ones are SSCC-18 codes (extension 1, `gs1_company_prefix`).
ALTER TABLE pallets ADD COLUMN container_type VARCHAR(8) NOT NULL DEFAULT 'PALLET'
    CHECK (container_type IN ('PALLET', 'CASE', 'TOTE', 'CARTON'));
ALTER TABLE pallets ADD COLUMN parent_id BIGINT REFERENCES pallets(id);
CREATE INDEX IF NOT EXISTS pallets_parent_indx ON pallets(parent_id);
CREATE INDEX IF NOT EXISTS pallets_scan_code_indx ON pallets(scan_code);

-- Every container with the containers in it: (root, itself) and (parent, child).
CREATE VIEW IF NOT EXISTS pallet_tree_v AS
SELECT id AS root_id, id AS pallet_id FROM pallets
UNION ALL
SELECT parent_id AS root_id, id AS pallet_id FROM pallets WHERE parent_id IS NOT NULL;

-- A PALLET hold covers the containers in it.
DROP VIEW IF EXISTS lot_holds_v;
CREATE VIEW lot_holds_v AS
SELECT l.id AS lot_id, h.id AS hold_id, h.reason, h.scope_type
FROM inventory_holds h
JOIN lots l ON h.status = 'ACTIVE' AND h.active
    AND (h.warehouse_id = 0 OR h.warehouse_id = l.warehouse_id)
    AND ((h.scope_type = 'LOT' AND l.id = h.scope_id)
      OR (h.scope_type = 'PALLET' AND l.pallet_id IN (SELECT t.pallet_id FROM pallet_tree_v t WHERE t.root_id = h.scope_id))
      OR (h.scope_type = 'LOCATION' AND l.storage_id = h.scope_id)
      OR (h.scope_type = 'SKU' AND l.sku = h.sku)
      OR (h.scope_type = 'SKU_LOT_CODE' AND l.sku = h.sku AND l.scan_code = h.lot_code));

-- History keeps the new columns.
ALTER TABLE pallets_history ADD COLUMN container_type VARCHAR(8);
ALTER TABLE pallets_history ADD COLUMN parent_id BIGINT;
DROP TRIGGER IF EXISTS pallets_history_insert;
DROP TRIGGER IF EXISTS pallets_history_update;
DROP TRIGGER IF EXISTS pallets_history_delete;
CREATE TRIGGER pallets_history_insert AFTER INSERT ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, container_type, parent_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.container_type, NEW.parent_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER pallets_history_update AFTER UPDATE ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, container_type, parent_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.container_type, NEW.parent_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER pallets_history_delete AFTER DELETE ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, container_type, parent_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (3, OLD.id, OLD.scan_code, OLD.warehouse_id, OLD.load_id, OLD.container_type, OLD.parent_id, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;
