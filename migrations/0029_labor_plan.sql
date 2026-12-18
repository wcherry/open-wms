-- Labor planning (design.md §21.3, Group F's F3). The plan is worked out on each request from
-- loads, orders, counts, shifts and the labor standards (§21.2), so it needs no table; only
-- its settings.
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'labor_forecast_days', '7'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'labor_forecast_days');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'labor_plan_utilization', '85'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'labor_plan_utilization');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'shift_break_minutes', '30'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'shift_break_minutes');
