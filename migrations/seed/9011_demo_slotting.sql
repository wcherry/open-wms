-- Demo data for slotting and space (design.md §20), in Bakersfield (warehouse 2, so the tests
-- that count Fresno's stock and locations are left alone): a dry pick aisle in pick-sequence order, six dry items with sizes and weights, a pick face for each
-- (the fastest movers placed far from the docks and high, so slotting has something to fix),
-- three months of picks so the ABC analysis has something to rank, and two weeks of space
-- snapshots for the trend. The pick history is ledger rows only (qty_delta 0), with ref ids
-- from 900001 so they don't meet real picks.

-- Shelf heights and weight limits on the existing rooms
UPDATE storage_space SET level_height = 0, max_weight = 4000 WHERE warehouse_id = 2 AND name IN ('Fresh Veggies', 'Frozen Veggies', 'Dry Goods') AND level_height IS NULL;

INSERT INTO items (prefered_warehouse_id, prefered_storage_region, sku, name, default_uom, default_uom_width, default_uom_height, default_uom_depth, default_uom_weight, unit_cost)
SELECT 2, 'Dry', v.sku, v.name, 'Each', v.w, v.h, v.d, v.kg, v.cost
FROM (SELECT 'DRY-0001' AS sku, 'Pasta 1lb' AS name, 8.0 AS w, 3.0 AS h, 2.0 AS d, 1.0 AS kg, 1.2 AS cost
      UNION ALL SELECT 'DRY-0002', 'Canned tomatoes', 4.0, 5.0, 4.0, 1.8, 0.9
      UNION ALL SELECT 'DRY-0003', 'Olive oil 1l', 4.0, 12.0, 4.0, 2.2, 6.5
      UNION ALL SELECT 'DRY-0004', 'Flour 10lb', 10.0, 14.0, 4.0, 10.0, 4.0
      UNION ALL SELECT 'DRY-0005', 'Sugar 4lb', 6.0, 9.0, 3.0, 4.0, 2.5
      UNION ALL SELECT 'DRY-0006', 'Spice jar', 2.0, 4.0, 2.0, 0.2, 3.1) v
WHERE NOT EXISTS (SELECT 1 FROM items i WHERE i.sku = v.sku);

-- Aisle A: seven locations in a row, A-01 first in the pick path; the even ones high on the rack
INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture, capacity,
    map_x, map_y, map_width, map_height, pick_sequence, level_height, max_weight)
SELECT v.name, 'Dry', 'SHELF', 'BAK-' || v.name, 2, 48.0, 24.0, 24.0, 70.0, 1, v.x, 380, 80, 60, v.seq, v.level, 500
FROM (SELECT 'A-01' AS name, 60 AS x, 1 AS seq, 30.0 AS level UNION ALL SELECT 'A-02', 160, 2, 72.0
      UNION ALL SELECT 'A-03', 260, 3, 30.0 UNION ALL SELECT 'A-04', 360, 4, 72.0
      UNION ALL SELECT 'A-05', 460, 5, 30.0 UNION ALL SELECT 'A-06', 560, 6, 72.0
      UNION ALL SELECT 'A-07', 660, 7, 30.0) v
WHERE NOT EXISTS (SELECT 1 FROM storage_space s WHERE s.warehouse_id = 2 AND s.name = v.name);

-- Stock and a face for each item; A-07 stays empty (somewhere to swap through)
INSERT INTO pallets (scan_code, warehouse_id)
SELECT 'DEMO-SLOT-' || v.sku, 2
FROM (SELECT 'DRY-0001' AS sku UNION ALL SELECT 'DRY-0002' UNION ALL SELECT 'DRY-0003' UNION ALL SELECT 'DRY-0004' UNION ALL SELECT 'DRY-0005' UNION ALL SELECT 'DRY-0006') v
WHERE NOT EXISTS (SELECT 1 FROM pallets p WHERE p.scan_code = 'DEMO-SLOT-' || v.sku);

INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id, pallet_id, unit_cost)
SELECT 'STORED', 2, v.sku, v.qty, s.id, p.id, i.unit_cost
FROM (SELECT 'DRY-0001' AS sku, 'A-06' AS loc, 60 AS qty UNION ALL SELECT 'DRY-0002', 'A-05', 48
      UNION ALL SELECT 'DRY-0003', 'A-04', 24 UNION ALL SELECT 'DRY-0004', 'A-01', 12
      UNION ALL SELECT 'DRY-0005', 'A-02', 20 UNION ALL SELECT 'DRY-0006', 'A-03', 40) v
JOIN storage_space s ON s.warehouse_id = 2 AND s.name = v.loc
JOIN pallets p ON p.scan_code = 'DEMO-SLOT-' || v.sku
JOIN items i ON i.sku = v.sku
WHERE NOT EXISTS (SELECT 1 FROM lots l WHERE l.pallet_id = p.id);

INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty)
SELECT 2, s.id, l.sku, 4, 12
FROM lots l JOIN storage_space s ON s.id = l.storage_id
WHERE l.warehouse_id = 2 AND l.sku LIKE 'DRY-000%' AND l.active
  AND NOT EXISTS (SELECT 1 FROM pick_faces f WHERE f.storage_id = s.id AND f.active)
  AND NOT EXISTS (SELECT 1 FROM pick_faces f WHERE f.sku = l.sku AND f.warehouse_id = 2 AND f.active);

-- Their opening balances (the startup backfill skips lots with ledger rows, as these get below)
INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, to_storage_id, to_status, reason_code, note, created_by, created_at)
SELECT 2, 'RECEIVE', l.sku, l.id, l.item_qty, l.item_qty, l.storage_id, l.status, 'OPENING_BALANCE', 'Stock on hand when the ledger started', 0, datetime('now', '-91 days')
FROM lots l JOIN pallets p ON p.id = l.pallet_id
WHERE p.scan_code LIKE 'DEMO-SLOT-%' AND NOT EXISTS (SELECT 1 FROM inventory_transactions t WHERE t.lot_id = l.id);

-- 90 days of picks: per day, DRY-0001 6 lines, DRY-0002 3, DRY-0003 1, DRY-0004 and DRY-0005 a
-- line every 3 days, DRY-0006 every 10
INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_status, to_status, ref_type, ref_id, unit_cost, note, created_at)
WITH RECURSIVE days(d) AS (SELECT 1 UNION ALL SELECT d + 1 FROM days WHERE d < 90),
rates(sku, per_day, every, qty) AS (
    SELECT 'DRY-0001', 6, 1, 2 UNION ALL SELECT 'DRY-0002', 3, 1, 1 UNION ALL SELECT 'DRY-0003', 1, 1, 1
    UNION ALL SELECT 'DRY-0004', 1, 3, 1 UNION ALL SELECT 'DRY-0005', 1, 3, 2 UNION ALL SELECT 'DRY-0006', 1, 10, 1),
n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 6),
rows AS (
    SELECT r.sku, r.qty, d.d, n.k, ROW_NUMBER() OVER (ORDER BY d.d, r.sku, n.k) AS rn
    FROM days d JOIN rates r ON d.d % r.every = 0 JOIN n ON n.k <= r.per_day)
SELECT 2, 'PICK', x.sku, l.id, x.qty, 0, 'STORED', 'PICKED', 'PICK', 900000 + x.rn, i.unit_cost, 'Demo pick history',
    datetime('now', '-' || x.d || ' days', '+' || (8 + x.k) || ' hours')
FROM rows x JOIN items i ON i.sku = x.sku JOIN lots l ON l.warehouse_id = 2 AND l.sku = x.sku AND l.pallet_id = (SELECT id FROM pallets WHERE scan_code = 'DEMO-SLOT-' || x.sku)
WHERE NOT EXISTS (SELECT 1 FROM inventory_transactions WHERE note = 'Demo pick history');

-- Two weeks of space snapshots, filling slowly
INSERT INTO space_snapshots (snapshot_on, warehouse_id, storage_region, space_type, locations, locations_empty, positions_capacity, positions_used, cube_capacity, cube_used)
WITH RECURSIVE days(d) AS (SELECT 1 UNION ALL SELECT d + 1 FROM days WHERE d < 14)
SELECT date('now', '-' || d || ' days'), 2, 'Dry', 'SHELF', 8, 2, 12, 9 - d / 5, 220000, 150000 - d * 2500 FROM days
WHERE NOT EXISTS (SELECT 1 FROM space_snapshots WHERE warehouse_id = 2)
UNION ALL
SELECT date('now', '-' || d || ' days'), 2, 'Produce', 'SHELF', 2, 0, 8, 7 - d / 7, 221184, 120000 - d * 1500 FROM days
WHERE NOT EXISTS (SELECT 1 FROM space_snapshots WHERE warehouse_id = 2);

-- The aisle was counted last week
INSERT INTO cycle_counts (warehouse_id, storage_id, scheduled_for, status, counted_at)
SELECT 2, s.id, date('now', '-5 days'), 'COUNTED', datetime('now', '-5 days')
FROM storage_space s
WHERE s.warehouse_id = 2 AND s.name LIKE 'A-0%' AND NOT EXISTS (SELECT 1 FROM cycle_counts c WHERE c.storage_id = s.id);
