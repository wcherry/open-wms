-- Demo receiving with discrepancies (design.md §19.2): a vendor, Valley Berry Farms, on the
-- inbound demo loads, and six past deliveries from it for the vendor accuracy report (two with
-- differences: four cases of strawberries short, two of blueberries crushed). Their stock has
-- long since shipped.

INSERT INTO companies (name, company_type, contact_name, contact_email, is_vendor)
SELECT 'Valley Berry Farms', 'Vendor', 'Vera Grower', 'orders@dev.null', true
WHERE NOT EXISTS (SELECT 1 FROM companies WHERE name = 'Valley Berry Farms');

UPDATE loads SET vendor_company_id = (SELECT id FROM companies WHERE name = 'Valley Berry Farms')
WHERE reference_number IN ('DEMO-RECV-1', 'DEMO-APPT-1', 'DEMO-APPT-2') AND vendor_company_id IS NULL;

CREATE TEMP TABLE demo_receipts AS
WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 6)
SELECT k, datetime('now', '-' || (k * 9) || ' days', 'start of day', '+17 hours') AS at,
    CASE k WHEN 2 THEN 36 ELSE 40 END AS straw,
    CASE k WHEN 5 THEN 28 ELSE 30 END AS blue,
    CASE k WHEN 5 THEN 2 ELSE 0 END AS crushed
FROM n
WHERE NOT EXISTS (SELECT 1 FROM loads WHERE reference_number = 'DEMO-VPO-1');

INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, actual_delivery, completed_at, vendor_company_id, carrier_company_id)
SELECT 'RECEIVING', 'COMPLETED', 1, 'DEMO-VPO-' || d.k, d.at, d.at, datetime(d.at, '+2 hours'),
    (SELECT id FROM companies WHERE name = 'Valley Berry Farms'), (SELECT id FROM companies WHERE name = 'Demo Freight Lines')
FROM demo_receipts d ORDER BY d.k DESC;

INSERT INTO pallets (scan_code, load_id, warehouse_id)
SELECT 'DEMO-VP-' || d.k, (SELECT id FROM loads WHERE reference_number = 'DEMO-VPO-' || d.k), 1 FROM demo_receipts d;

INSERT INTO lots (status, warehouse_id, sku, item_qty, pallet_id)
SELECT 'SHIPPED', 1, v.sku, v.qty, (SELECT id FROM pallets WHERE scan_code = 'DEMO-VP-' || d.k)
FROM demo_receipts d, (SELECT '1000-1000-01' AS sku, 0 AS qty UNION ALL SELECT '1000-1002-01', 0) v;

INSERT INTO receipt_lines (load_id, pallet_id, lot_id, warehouse_id, sku, qty_expected, qty_received, qty_damaged, damage_reason, note, received_at)
SELECT p.load_id, p.id, l.id, 1, l.sku, CASE l.sku WHEN '1000-1000-01' THEN 40 ELSE 30 END,
    CASE l.sku WHEN '1000-1000-01' THEN d.straw ELSE d.blue END,
    CASE l.sku WHEN '1000-1002-01' THEN d.crushed ELSE 0 END,
    CASE WHEN l.sku = '1000-1002-01' AND d.crushed > 0 THEN 'Crushed' END,
    CASE WHEN l.sku = '1000-1000-01' AND d.straw < 40 THEN 'Four cases missing' END,
    d.at
FROM demo_receipts d JOIN pallets p ON p.scan_code = 'DEMO-VP-' || d.k JOIN lots l ON l.pallet_id = p.id;

INSERT INTO receipt_reports (load_id, warehouse_id, vendor_company_id, lines, lines_as_expected, units_expected, units_received, units_damaged,
    units_short, units_over, units_extra, discrepancy, status, email_status, email_note, created_at, updated_at)
SELECT (SELECT id FROM loads WHERE reference_number = 'DEMO-VPO-' || d.k), 1, (SELECT id FROM companies WHERE name = 'Valley Berry Farms'),
    2, 2 - (d.straw < 40) - (d.crushed > 0), 70, d.straw + d.blue, d.crushed, 40 - d.straw, 0, 0, (d.straw < 40 OR d.crushed > 0),
    CASE WHEN d.straw < 40 OR d.crushed > 0 THEN 'ACKNOWLEDGED' ELSE 'OPEN' END,
    CASE WHEN d.straw < 40 OR d.crushed > 0 THEN 'SKIPPED' ELSE 'NONE' END,
    CASE WHEN d.straw < 40 OR d.crushed > 0 THEN 'Not emailed: Email isn''t set up (SMTP_URL)' END,
    datetime(d.at, '+2 hours'), datetime(d.at, '+2 hours')
FROM demo_receipts d;

DROP TABLE demo_receipts;
