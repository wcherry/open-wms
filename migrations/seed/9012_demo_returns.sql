-- Group C demo data (agent_docs/design.md §18): a returns cage (chilled, as returns are checked
-- for temperature like putaway, KI-126) and a refurbish bench in
-- warehouse 1, a return checklist, Valley Berry Farms as the strawberries' vendor, and a graded
-- item for restocking opened returns. (Shipped orders, RMAs, vendor returns and recalls are made
-- in the app: the demo has nothing shipped yet.)

INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
SELECT 'Returns cage', 'DOCK', 'RETURNS', 'RET-1', 1, 6, 48, 60, 48, '36'
WHERE NOT EXISTS (SELECT 1 FROM storage_space WHERE scan_code = 'RET-1');
INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth)
SELECT 'Refurbish bench', 'DOCK', 'REFURBISH', 'RFB-1', 1, 4, 48, 60, 48
WHERE NOT EXISTS (SELECT 1 FROM storage_space WHERE scan_code = 'RFB-1');

INSERT INTO qc_rules (name, scope_type, warehouse_id, sample_pct, checklist, on_fail, context, created_by, updated_by)
SELECT 'Returned goods check', 'ALL', 1, 100, '["Packaging intact","Product undamaged","Within best-by date"]', 'HOLD', 'RETURN', 1, 1
WHERE NOT EXISTS (SELECT 1 FROM qc_rules WHERE name = 'Returned goods check');

UPDATE items SET prefered_vendor_id = (SELECT id FROM companies WHERE name = 'Valley Berry Farms')
WHERE sku IN ('1000-1000-01', '1000-1002-01') AND prefered_vendor_id IS NULL;

INSERT INTO items (prefered_warehouse_id, sku, name, default_uom, graded_from_sku, prefered_vendor_id)
SELECT 1, '1000-1000-01-B', 'Strawberries (returned, grade B)', i.default_uom, '1000-1000-01', i.prefered_vendor_id
FROM items i WHERE i.sku = '1000-1000-01' AND NOT EXISTS (SELECT 1 FROM items WHERE sku = '1000-1000-01-B');
