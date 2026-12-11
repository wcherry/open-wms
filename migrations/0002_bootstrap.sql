--
-- Migration 0002: required bootstrap data, applied after the schema migration.
-- The application needs this data to function. It should be static and not
-- changed by the application.
--
-- Only add settings that don't exist yet, so this is safe on a database that
-- already has them (e.g. one created before migrations were adopted).
INSERT INTO settings (warehouse_id, name, value)
SELECT v.column1, v.column2, v.column3
FROM (VALUES
  (0, 'shift_1_start_time', '08:00'),
  (0, 'shift_1_end_time', '16:00'),
  (0, 'shift_2_start_time', '16:00'),
  (0, 'shift_2_end_time', '24:00'),
  (0, 'shift_3_start_time', '24:00'),
  (0, 'shift_3_end_time', '08:00'),
  (0, 'max_early_clock_in_min', '10'),
  (0, 'max_late_clock_in_min', '10'),
  (0, 'max_early_clock_out_min', '10'),
  (0, 'max_late_clock_out_min', '10'),
  (0, 'best_by_date_warning_days', '7'),
  (0, 'pallet_unload_time_min', '10'),
  (0, 'pallet_load_time_min', '10'),
  (0, 'max_load_unload_time_min', '240'),
  (0, 'max_load_load_time_min', '240'),
  (0, 'time_zone', 'PST'),
  (0, 'country_code', 'en-US')
) AS v
WHERE NOT EXISTS (
  SELECT 1 FROM settings s WHERE s.warehouse_id = v.column1 AND s.name = v.column2
);

  -- needs a default warehouse, and a default user

  -- needs some default storage locations
