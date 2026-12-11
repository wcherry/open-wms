-- Demo badges and shifts (T7, T8).

-- One badge per demo user, all registered to the device id the mobile app sends.
-- PIN 1234 for everyone: demo data only.
INSERT INTO user_devices (user_id, badge_code, badge_pin, device_id) VALUES
  (1, '00000000-0000-4000-8000-000000000001', '1234', '1111-2222-3333-4444'),
  (2, '00000000-0000-4000-8000-000000000002', '1234', '1111-2222-3333-4444'),
  (3, '00000000-0000-4000-8000-000000000003', '1234', '1111-2222-3333-4444'),
  (4, '00000000-0000-4000-8000-000000000004', '1234', '1111-2222-3333-4444'),
  (5, '00000000-0000-4000-8000-000000000005', '1234', '1111-2222-3333-4444');

-- Shifts 1-3 in warehouse 1 for the seven days starting on the day the demo data is loaded,
-- using the default shift times (shift N runs from 8N to 8N+8 hours after midnight, UTC).
INSERT INTO shifts (warehouse_id, shift_id, start_time, end_time)
WITH RECURSIVE days(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM days WHERE n < 6),
     numbers(k) AS (VALUES (1), (2), (3))
SELECT 1,
       date('now', '+' || n || ' days') || '-' || k,
       datetime(date('now', '+' || n || ' days'), '+' || (8 * k) || ' hours'),
       datetime(date('now', '+' || n || ' days'), '+' || (8 * k + 8) || ' hours')
FROM days, numbers;

-- Each worker works their default shift in their default warehouse.
INSERT INTO shift_workers (shift_id, worker_id)
SELECT s.id, w.id
FROM shifts s
JOIN workers w
  ON w.default_warehouse_id = s.warehouse_id
 AND w.default_shift_number = CAST(substr(s.shift_id, 12) AS INTEGER);
