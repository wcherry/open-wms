-- Group A demo data (agent_docs/design.md §17): customers and open orders in warehouse 1, due
-- to ship tomorrow and the day after, not yet planned onto loads.

INSERT INTO companies (name, company_type, contact_name, contact_phone, is_customer)
SELECT 'Fresh Mart', 'Customer', 'Receiving', '555-555-0142', true
WHERE NOT EXISTS (SELECT 1 FROM companies WHERE name = 'Fresh Mart');
INSERT INTO companies (name, company_type, contact_name, contact_phone, is_customer)
SELECT 'Corner Grocer', 'Customer', 'Store manager', '555-555-0177', true
WHERE NOT EXISTS (SELECT 1 FROM companies WHERE name = 'Corner Grocer');

INSERT INTO orders (warehouse_id, order_number, customer_company_id, customer_po, ship_to_name, ship_to_address1, ship_to_city,
    ship_to_state, ship_to_postal_code, ship_to_country, requested_ship_date, priority, ship_method, carrier_company_id, created_by, updated_by)
SELECT 1, 'SO-1001', (SELECT id FROM companies WHERE name = 'Fresh Mart'), 'FM-55120', 'Fresh Mart #12', '400 Market St', 'Springfield',
    'IL', '62701', 'US', datetime('now', '+1 day'), 2, 'LTL', (SELECT id FROM companies WHERE name = 'Demo Freight Lines'), 1, 1
WHERE NOT EXISTS (SELECT 1 FROM orders WHERE order_number = 'SO-1001');
INSERT INTO orders (warehouse_id, order_number, customer_company_id, customer_po, ship_to_name, ship_to_address1, ship_to_city,
    ship_to_state, ship_to_postal_code, ship_to_country, requested_ship_date, priority, ship_method, created_by, updated_by)
SELECT 1, 'SO-1002', (SELECT id FROM companies WHERE name = 'Corner Grocer'), NULL, 'Corner Grocer', '12 Elm Ave', 'Springfield',
    'IL', '62702', 'US', datetime('now', '+1 day'), 3, 'LTL', 1, 1
WHERE NOT EXISTS (SELECT 1 FROM orders WHERE order_number = 'SO-1002');
INSERT INTO orders (warehouse_id, order_number, customer_company_id, ship_to_name, ship_to_address1, ship_to_city, ship_to_state,
    ship_to_postal_code, ship_to_country, requested_ship_date, priority, ship_method, created_by, updated_by)
SELECT 1, 'SO-1003', (SELECT id FROM companies WHERE name = 'Fresh Mart'), 'Fresh Mart #7', '88 Lake Rd', 'Decatur', 'IL',
    '62521', 'US', datetime('now', '+2 days'), 3, 'PARCEL', 1, 1
WHERE NOT EXISTS (SELECT 1 FROM orders WHERE order_number = 'SO-1003');

INSERT INTO order_lines (order_id, line_number, sku, qty_ordered, created_by, updated_by)
SELECT o.id, l.line_number, l.sku, l.qty, 1, 1
FROM orders o JOIN (
    SELECT 'SO-1001' AS order_number, 1 AS line_number, '1000-1000-01' AS sku, 20 AS qty
    UNION ALL SELECT 'SO-1001', 2, '1000-1002-01', 5
    UNION ALL SELECT 'SO-1002', 1, '1000-1000-02', 10
    UNION ALL SELECT 'SO-1003', 1, '1000-1000-01', 3
) l ON l.order_number = o.order_number
WHERE NOT EXISTS (SELECT 1 FROM order_lines x WHERE x.order_id = o.id);
