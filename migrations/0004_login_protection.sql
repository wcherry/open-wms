-- Login protection settings (T21). See src/auth/events.rs.
-- Badge PINs in user_devices.badge_pin are now Argon2 hashes; the app hashes any plain-text
-- PINs at startup, so this migration doesn't touch them.
INSERT INTO settings (warehouse_id, name, value)
SELECT v.column1, v.column2, v.column3
FROM (VALUES
  (0, 'max_failed_login_attempts', '5'),
  (0, 'failed_login_window_min', '15'),
  (0, 'login_lockout_min', '15'),
  (0, 'max_failed_pin_attempts_per_device', '10')
) AS v
WHERE NOT EXISTS (
  SELECT 1 FROM settings s WHERE s.warehouse_id = v.column1 AND s.name = v.column2
);

CREATE INDEX IF NOT EXISTS auth_events_user_indx ON auth_events(user_id, type, created_at);
CREATE INDEX IF NOT EXISTS auth_events_device_indx ON auth_events(device_id, type, created_at);
