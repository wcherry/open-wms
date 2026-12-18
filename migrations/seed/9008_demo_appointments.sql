-- Demo dock appointments (design.md §19.1): Fresno's docks take appointments 06:00 to 18:00 on
-- weekdays, #1 inbound only; a week of past appointments for the on-time report; tomorrow's
-- inbound demo load booked; and a carrier portal user for Demo Freight Lines (password as the
-- other demo users). Fresno is on Pacific time, so 08:00 there is 16:00 UTC (in winter).

UPDATE docks SET direction = 'INBOUND' WHERE id = 1;

INSERT INTO dock_hours (dock_id, weekday, opens, closes)
SELECT d.id, w.value, '06:00', '18:00'
FROM docks d, json_each('[0,1,2,3,4]') w
WHERE d.warehouse_id = 1 AND d.id IN (1, 2, 3);

INSERT INTO users (username, email_address, first_name, last_name, role, password, company_id)
SELECT 'carrier', 'dispatch@dev.null', 'Dana', 'Dispatch', 'carrier',
    (SELECT password FROM users WHERE id = 1), (SELECT id FROM companies WHERE name = 'Demo Freight Lines')
WHERE NOT EXISTS (SELECT 1 FROM users WHERE username = 'carrier');

-- The past week: arrivals from 20 minutes early to 35 late, and one no-show
CREATE TEMP TABLE demo_appts AS
WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 10)
SELECT k,
    datetime('now', '-' || k || ' days', 'start of day', '+' || (16 + k % 5) || ' hours') AS starts,
    CASE k WHEN 1 THEN -20 WHEN 2 THEN 5 WHEN 3 THEN 35 WHEN 4 THEN 0 WHEN 5 THEN 12 WHEN 6 THEN -5 WHEN 7 THEN 22 WHEN 8 THEN 3 WHEN 9 THEN NULL ELSE -10 END AS arrival
FROM n;

INSERT INTO dock_appointments (warehouse_id, dock_id, direction, starts_at, ends_at, carrier_company_id, reference, status,
    arrived_at, arrival_minutes, booked_by, updated_by)
SELECT 1, CASE WHEN d.k % 2 = 0 THEN 1 ELSE 3 END, 'INBOUND', d.starts, datetime(d.starts, '+60 minutes'),
    (SELECT id FROM companies WHERE name = 'Demo Freight Lines'), 'DEMO-PO-' || d.k,
    CASE WHEN d.arrival IS NULL THEN 'NO_SHOW' ELSE 'DONE' END,
    CASE WHEN d.arrival IS NOT NULL THEN datetime(d.starts, '+' || d.arrival || ' minutes') END, d.arrival, 1, 1
FROM demo_appts d ORDER BY d.k DESC;

DROP TABLE demo_appts;

-- A delivery booked for tomorrow at 10:00, and one for the carrier to book in the portal
INSERT INTO loads (load_type, status, warehouse_id, dock_id, reference_number, expected_delivery, carrier_company_id)
SELECT 'RECEIVING', 'SCHEDULED', 1, 1, v.column1, datetime(date('now', '+1 day'), v.column2), (SELECT id FROM companies WHERE name = 'Demo Freight Lines')
FROM (VALUES ('DEMO-APPT-1', '+18 hours'), ('DEMO-APPT-2', '+21 hours')) v
WHERE NOT EXISTS (SELECT 1 FROM loads WHERE reference_number = v.column1);

-- Four pallets each: an hour at the dock
INSERT INTO pallets (warehouse_id, load_id)
SELECT 1, l.id FROM loads l, (VALUES (1), (2), (3), (4)) n WHERE l.reference_number IN ('DEMO-APPT-1', 'DEMO-APPT-2');

INSERT INTO dock_appointments (warehouse_id, dock_id, direction, starts_at, ends_at, carrier_company_id, reference, status, booked_by, updated_by)
SELECT l.warehouse_id, l.dock_id, 'INBOUND', l.expected_delivery, datetime(l.expected_delivery, '+60 minutes'), l.carrier_company_id,
    l.reference_number, 'BOOKED', 1, 1
FROM loads l WHERE l.reference_number = 'DEMO-APPT-1';

INSERT INTO appointment_loads (appointment_id, load_id)
SELECT a.id, l.id FROM dock_appointments a JOIN loads l ON l.reference_number = a.reference
WHERE a.reference = 'DEMO-APPT-1';

UPDATE loads SET dock_id = NULL WHERE reference_number = 'DEMO-APPT-2';
