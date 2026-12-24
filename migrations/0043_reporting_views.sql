-- Group H step H3: documented reporting views for BI tools (agent_docs/design.md §22.3,
-- agent_docs/reporting-views.md). Names and columns are stable: columns may be added, never
-- renamed or removed without a new view name. A REPORTING API key reads them through
-- GET /api/reporting/{view}; `updated_at` (or `created_at`) serves incremental reads (`since`).

-- Lots on hand (received, stored or picked), with item, location, holds and cost.
CREATE VIEW IF NOT EXISTS rpt_inventory AS
SELECT l.id AS lot_id, l.warehouse_id, w.name AS warehouse, l.sku, i.name AS item_name, l.status,
       l.item_qty AS qty, i.default_uom AS uom, l.scan_code AS lot_code, date(l.item_best_by_date) AS best_by,
       l.pallet_id, p.scan_code AS pallet_lpn, l.storage_id, s.name AS location, s.storage_region AS region, s.space_type,
       (SELECT group_concat(DISTINCT h.reason) FROM lot_holds_v h WHERE h.lot_id = l.id) AS holds,
       COALESCE(l.unit_cost, i.unit_cost) AS unit_cost,
       ROUND(l.item_qty * COALESCE(l.unit_cost, i.unit_cost), 4) AS value,
       datetime(l.created_at) AS created_at, datetime(l.updated_at) AS updated_at
FROM lots l
LEFT JOIN items i ON i.sku = l.sku
LEFT JOIN warehouses w ON w.id = l.warehouse_id
LEFT JOIN pallets p ON p.id = l.pallet_id
LEFT JOIN storage_space s ON s.id = l.storage_id
WHERE l.active AND l.item_qty > 0 AND l.status IN ('RECEIVED', 'STORED', 'PICKED');

-- The inventory ledger, with names.
CREATE VIEW IF NOT EXISTS rpt_ledger AS
SELECT t.id AS transaction_id, t.warehouse_id, w.name AS warehouse, t.txn_type, t.sku, t.lot_id, t.qty, t.qty_delta,
       t.from_storage_id, fs.name AS from_location, t.to_storage_id, ts.name AS to_location, t.from_status, t.to_status,
       t.reason_code, t.ref_type, t.ref_id, t.note, t.unit_cost, t.extended_cost,
       datetime(t.created_at) AS created_at, t.created_by, NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS created_by_name
FROM inventory_transactions t
LEFT JOIN warehouses w ON w.id = t.warehouse_id
LEFT JOIN storage_space fs ON fs.id = t.from_storage_id
LEFT JOIN storage_space ts ON ts.id = t.to_storage_id
LEFT JOIN users u ON u.id = t.created_by;

-- Customer orders, with the time the last of their stock shipped.
CREATE VIEW IF NOT EXISTS rpt_orders AS
SELECT o.id AS order_id, o.warehouse_id, w.name AS warehouse, o.order_number, o.customer_company_id AS customer_id, c.name AS customer,
       o.customer_po, o.status, o.priority, date(o.requested_ship_date) AS requested_ship_date, date(o.requested_delivery_date) AS requested_delivery_date,
       o.ship_method, o.ship_to_name, o.ship_to_city, o.ship_to_state, o.ship_to_country,
       (SELECT datetime(MAX(l.completed_at)) FROM order_lines ol JOIN picks pk ON pk.order_line_id = ol.id AND pk.status = 'PICKED' AND pk.active
          JOIN loads l ON l.id = pk.load_id AND l.load_type = 'SHIPPING' AND l.status = 'COMPLETED' WHERE ol.order_id = o.id) AS shipped_at,
       datetime(o.created_at) AS created_at, datetime(o.updated_at) AS updated_at
FROM orders o
LEFT JOIN warehouses w ON w.id = o.warehouse_id
LEFT JOIN companies c ON c.id = o.customer_company_id
WHERE o.active;

-- Order lines: ordered, picked and shipped.
CREATE VIEW IF NOT EXISTS rpt_order_lines AS
SELECT ol.id AS order_line_id, ol.order_id, o.order_number, o.warehouse_id, ol.line_number, ol.sku, i.name AS item_name, ol.qty_ordered,
       COALESCE((SELECT SUM(pk.qty) FROM picks pk WHERE pk.order_line_id = ol.id AND pk.status = 'PICKED' AND pk.active), 0) AS qty_picked,
       COALESCE((SELECT SUM(pk.qty) FROM picks pk JOIN loads l ON l.id = pk.load_id AND l.load_type = 'SHIPPING' AND l.status = 'COMPLETED'
          WHERE pk.order_line_id = ol.id AND pk.status = 'PICKED' AND pk.active), 0) AS qty_shipped,
       datetime(ol.created_at) AS created_at, datetime(ol.updated_at) AS updated_at
FROM order_lines ol
JOIN orders o ON o.id = ol.order_id
LEFT JOIN items i ON i.sku = ol.sku
WHERE ol.active AND o.active;

-- Shipping loads and what they carried.
CREATE VIEW IF NOT EXISTS rpt_shipments AS
SELECT l.id AS load_id, l.warehouse_id, w.name AS warehouse, l.reference_number, l.status, l.carrier_company_id AS carrier_id, c.name AS carrier,
       l.dock_id, datetime(l.expected_delivery) AS scheduled_at, datetime(l.completed_at) AS completed_at,
       (SELECT COUNT(DISTINCT pk.order_line_id) FROM picks pk WHERE pk.load_id = l.id AND pk.status = 'PICKED' AND pk.active) AS order_lines,
       COALESCE((SELECT SUM(pk.qty) FROM picks pk WHERE pk.load_id = l.id AND pk.status = 'PICKED' AND pk.active), 0) AS units,
       l.transfer_id, l.vendor_return_id,
       datetime(l.created_at) AS created_at, datetime(l.updated_at) AS updated_at
FROM loads l
LEFT JOIN warehouses w ON w.id = l.warehouse_id
LEFT JOIN companies c ON c.id = l.carrier_company_id
WHERE l.active AND l.load_type = 'SHIPPING';

-- Receipt lines: expected against received, per lot of a receiving load.
CREATE VIEW IF NOT EXISTS rpt_receipts AS
SELECT r.id AS receipt_line_id, r.load_id, l.reference_number, r.warehouse_id, l.vendor_company_id AS vendor_id, v.name AS vendor,
       r.sku, r.lot_code, r.qty_expected, r.qty_received, r.qty_damaged, r.damage_reason, r.never_arrived,
       datetime(l.actual_delivery) AS arrived_at, datetime(r.received_at) AS received_at
FROM receipt_lines r
JOIN loads l ON l.id = r.load_id
LEFT JOIN companies v ON v.id = l.vendor_company_id;

-- Floor tasks (Group F): who did what, how long it took and its standard.
CREATE VIEW IF NOT EXISTS rpt_tasks AS
SELECT t.id AS task_id, t.warehouse_id, t.kind, t.status, t.priority, t.order_id, t.load_id, t.lot_id, t.from_storage_id, t.to_storage_id,
       t.zone, t.done_by, NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS done_by_name,
       t.units, t.lines, t.short_qty, t.distance_m, t.standard_seconds, t.actual_seconds,
       datetime(t.started_at) AS started_at, datetime(t.finished_at) AS finished_at,
       datetime(t.created_at) AS created_at, datetime(t.updated_at) AS updated_at
FROM work_tasks t
LEFT JOIN users u ON u.id = t.done_by
WHERE t.active;

-- The item catalog.
CREATE VIEW IF NOT EXISTS rpt_items AS
SELECT i.id AS item_id, i.sku, i.name, i.default_uom AS uom, i.unit_cost, i.safety_stock_qty, i.prefered_vendor_id AS vendor_id, v.name AS vendor,
       i.temperture_min AS temperature_min, i.temperture_max AS temperature_max, i.hazmat, i.serial_tracking, i.graded_from_sku,
       datetime(i.created_at) AS created_at, datetime(i.updated_at) AS updated_at
FROM items i
LEFT JOIN companies v ON v.id = i.prefered_vendor_id
WHERE i.active;

-- Storage locations.
CREATE VIEW IF NOT EXISTS rpt_locations AS
SELECT s.id AS location_id, s.warehouse_id, w.name AS warehouse, s.name, s.scan_code, s.storage_region AS region, s.space_type,
       s.capacity, s.temperture AS temperature, s.pick_sequence, s.shelf_width, s.shelf_height, s.shelf_depth, s.max_weight, s.slottable,
       datetime(s.created_at) AS created_at, datetime(s.updated_at) AS updated_at
FROM storage_space s
LEFT JOIN warehouses w ON w.id = s.warehouse_id
WHERE s.active;

-- Requests a reporting key may make per minute.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'reporting_requests_per_minute', '60'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'reporting_requests_per_minute');
