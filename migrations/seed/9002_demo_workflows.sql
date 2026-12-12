-- Demo data for the Phase 1 workflows (receiving, putaway, picking, the floor map).
-- Rows are found by name or scan code, never by fixed id, so this also applies cleanly to a
-- demo database that has been used since 9000 was loaded.

-- 9000 is loaded after the migrations, so its loads still carry the old statuses (TRANSIT,
-- DOCK). Map them as migration 0006 does.
UPDATE loads SET status = CASE
    WHEN status = 'TRANSIT' AND load_type = 'SHIPPING' THEN 'SCHEDULED'
    WHEN status = 'TRANSIT' THEN 'IN_TRANSIT'
    WHEN status = 'DOCK' AND load_type = 'SHIPPING' THEN 'LOADING'
    WHEN status = 'DOCK' THEN 'AT_DOCK'
    WHEN completed_at IS NOT NULL THEN 'COMPLETED'
    ELSE 'SCHEDULED'
END
WHERE status IS NULL
   OR status NOT IN ('SCHEDULED', 'IN_TRANSIT', 'PICKING', 'AT_DOCK', 'UNLOADING', 'LOADING', 'COMPLETED', 'CANCELLED');

-- Storage spaces get numeric temperatures (°F), room for 4 pallets, and a place on the map.
UPDATE storage_space SET temperture = 36.0, capacity = 4 WHERE name = 'Fresh Veggies';
UPDATE storage_space SET temperture = 10.0, capacity = 4 WHERE name = 'Frozen Veggies';
UPDATE storage_space SET temperture = 70.0, capacity = 6, storage_region = 'Dry' WHERE name = 'Dry Goods';
UPDATE storage_space SET map_x = 60,  map_y = 60, map_width = 240, map_height = 120 WHERE warehouse_id = 1 AND name = 'Fresh Veggies';
UPDATE storage_space SET map_x = 360, map_y = 60, map_width = 240, map_height = 120 WHERE warehouse_id = 1 AND name = 'Frozen Veggies';
UPDATE storage_space SET map_x = 660, map_y = 60, map_width = 300, map_height = 180 WHERE warehouse_id = 1 AND name = 'Dry Goods';

INSERT INTO warehouse_layouts (warehouse_id, layout_width, layout_height)
SELECT 1, 1200, 720 WHERE NOT EXISTS (SELECT 1 FROM warehouse_layouts WHERE warehouse_id = 1);

UPDATE docks SET map_x = 60,  map_y = 620, map_width = 160, map_height = 80 WHERE warehouse_id = 1 AND name = '#1';
UPDATE docks SET map_x = 300, map_y = 620, map_width = 160, map_height = 80 WHERE warehouse_id = 1 AND name = '#2';
UPDATE docks SET map_x = 540, map_y = 620, map_width = 160, map_height = 80 WHERE warehouse_id = 1 AND name = '#3';
UPDATE docks SET map_x = 900, map_y = 620, map_width = 240, map_height = 80 WHERE warehouse_id = 1 AND name = 'Door';

-- Berries keep cold (32-40°F) and go to Produce; a dry item has no temperature range.
-- (REAL literals: the API reads these DECIMAL columns as floating point.)
UPDATE items SET temperture_min = 32.0, temperture_max = 40.0, prefered_storage_region = 'Produce',
    default_uom_width = 20.0, default_uom_height = 12.0, default_uom_depth = 16.0
WHERE sku IN ('1000-1000-01', '1000-1000-02', '1000-1000-03', '1000-1002-01');
INSERT INTO items (prefered_warehouse_id, prefered_storage_region, sku, name, default_uom, default_uom_width, default_uom_height, default_uom_depth)
SELECT 1, 'Dry', '2000-0001-01', 'Rice 25lb', 'Bag', 18.0, 6.0, 12.0
WHERE NOT EXISTS (SELECT 1 FROM items WHERE sku = '2000-0001-01');

-- An inbound load arriving tomorrow at 09:00 with two pallets to receive and put away.
INSERT INTO loads (load_type, status, warehouse_id, dock_id, reference_number, expected_delivery)
SELECT 'RECEIVING', 'SCHEDULED', 1, (SELECT id FROM docks WHERE warehouse_id = 1 AND name = '#1'), 'DEMO-RECV-1',
       datetime(date('now', '+1 day'), '+9 hours')
WHERE NOT EXISTS (SELECT 1 FROM loads WHERE reference_number = 'DEMO-RECV-1');

INSERT INTO pallets (scan_code, warehouse_id, load_id)
SELECT v.column1, 1, (SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1')
FROM (VALUES ('DEMO-R-0001'), ('DEMO-R-0002'), ('DEMO-R-0003')) AS v
WHERE NOT EXISTS (SELECT 1 FROM pallets WHERE scan_code = v.column1);

INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, pallet_id)
SELECT 'INCOMING', 1, v.column2, datetime(date('now', '+' || v.column3 || ' days')), v.column4,
       (SELECT id FROM pallets WHERE scan_code = v.column1)
FROM (VALUES
    ('DEMO-R-0001', '1000-1000-01', 14, 40),
    ('DEMO-R-0002', '1000-1002-01', 10, 30),
    ('DEMO-R-0003', '2000-0001-01', 365, 50)
) AS v
WHERE NOT EXISTS (SELECT 1 FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = v.column1);

-- Strawberries already stored in Fresh Veggies, one lot expiring sooner than the other.
INSERT INTO pallets (scan_code, warehouse_id)
SELECT v.column1, 1 FROM (VALUES ('DEMO-S-0001'), ('DEMO-S-0002')) AS v
WHERE NOT EXISTS (SELECT 1 FROM pallets WHERE scan_code = v.column1);

INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, pallet_id, storage_id)
SELECT 'STORED', 1, '1000-1000-01', datetime(date('now', '+' || v.column2 || ' days')), v.column3,
       (SELECT id FROM pallets WHERE scan_code = v.column1),
       (SELECT id FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies')
FROM (VALUES ('DEMO-S-0001', 20, 50), ('DEMO-S-0002', 5, 60)) AS v
WHERE NOT EXISTS (SELECT 1 FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = v.column1);

-- An outbound load tomorrow at 14:00 for 80 cases of strawberries: picking takes the lot that
-- expires in 5 days first, then 20 from the other.
INSERT INTO loads (load_type, status, warehouse_id, dock_id, reference_number, expected_delivery)
SELECT 'SHIPPING', 'SCHEDULED', 1, (SELECT id FROM docks WHERE warehouse_id = 1 AND name = '#2'), 'DEMO-SHIP-1',
       datetime(date('now', '+1 day'), '+14 hours')
WHERE NOT EXISTS (SELECT 1 FROM loads WHERE reference_number = 'DEMO-SHIP-1');

INSERT INTO load_lines (load_id, sku, qty)
SELECT id, '1000-1000-01', 80 FROM loads
WHERE reference_number = 'DEMO-SHIP-1'
  AND NOT EXISTS (SELECT 1 FROM load_lines ll JOIN loads l ON l.id = ll.load_id WHERE l.reference_number = 'DEMO-SHIP-1');

-- A maintenance issue to triage.
INSERT INTO maintenance_issues (warehouse_id, issue_type, description, status, priority)
SELECT 1, 'EQUIPMENT', 'Dock #3 door sticks halfway', 'OPEN', 'HIGH'
WHERE NOT EXISTS (SELECT 1 FROM maintenance_issues WHERE description = 'Dock #3 door sticks halfway');
