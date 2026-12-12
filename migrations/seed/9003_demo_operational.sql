-- Demo data for the Phase 2 operational features (agent_docs/design.md §14).
-- Unit costs for the valuation report, safety stock so the low-stock rule has something to
-- report, an in-app subscription for the admin, and a cycle count for Fresh Veggies.

UPDATE items SET unit_cost = 24.50 WHERE sku = '1000-1000-01' AND unit_cost IS NULL;
UPDATE items SET unit_cost = 27.00 WHERE sku = '1000-1000-02' AND unit_cost IS NULL;
UPDATE items SET unit_cost = 21.75 WHERE sku = '1000-1000-03' AND unit_cost IS NULL;
UPDATE items SET unit_cost = 32.00 WHERE sku = '1000-1002-01' AND unit_cost IS NULL;
UPDATE items SET unit_cost = 18.25 WHERE sku = '2000-0001-01' AND unit_cost IS NULL;

-- 110 strawberries are stored, so a safety stock of 200 raises a low-stock warning.
UPDATE items SET safety_stock_qty = 200, saftey_stock_reorder_qty = 150
WHERE sku = '1000-1000-01' AND safety_stock_qty IS NULL;

-- The admin sees errors and warnings from every warehouse in the app.
INSERT INTO notification_subscriptions (user_id, warehouse_id, max_level, channel, created_by, updated_by)
SELECT 1, 0, 1, 'IN_APP', 1, 1
WHERE NOT EXISTS (SELECT 1 FROM notification_subscriptions WHERE user_id = 1 AND channel = 'IN_APP');

-- A count of Fresh Veggies in warehouse 1, due today.
INSERT INTO cycle_counts (warehouse_id, storage_id, scheduled_for, created_by, updated_by)
SELECT ss.warehouse_id, ss.id, date('now'), 1, 1 FROM storage_space ss
WHERE ss.name = 'Fresh Veggies' AND ss.warehouse_id = 1
  AND NOT EXISTS (SELECT 1 FROM cycle_counts c WHERE c.storage_id = ss.id AND c.status = 'PENDING');

-- Seed 9000's exceptions used code 9 for everything; code 9 is now DOCK_IDLE. Give them the
-- codes they describe (0 = other, resolved manually).
UPDATE exceptions SET code = 3 WHERE code = 9 AND ref_id IS NULL AND message LIKE '%has no aviable dock%';
UPDATE exceptions SET code = 4 WHERE code = 9 AND ref_id IS NULL AND message LIKE 'Item requires temperature range%';
UPDATE exceptions SET code = 0 WHERE code = 9 AND ref_id IS NULL AND message LIKE 'Warehouse transfer of load%';
