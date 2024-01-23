--
-- This is the primary database bootstrap file. It is run in order after 
-- the script the builds the database. This file contains required data
-- for the application to function. The data in this file should be static
-- and not changed by the application.
--
INSERT INTO settings (name, value) VALUES
  ('shift_1_start_time', '08:00'),
  ('shift_1_end_time', '16:00'),
  ('shift_2_start_time', '16:00'),
  ('shift_2_end_time', '24:00'),
  ('shift_3_start_time', '24:00'),
  ('shift_3_end_time', '08:00'),
  ('max_early_clock_in_min', '10'),
  ('max_late_clock_in_min', '10'),
  ('max_early_clock_out_min', '10'),
  ('max_late_clock_out_min', '10'),
  ('best_by_date_warning_days', '7')
  ('pallet_unload_time_min', '10'),
  ('pallet_load_time_min', '10'),
  ('max_load_unload_time_min', '240'),
  ('max_load_load_time_min', '240'),
  ('time_zone', 'PST'),
  ('country_code', 'en-US');
