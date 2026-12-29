-- Mobile push through Firebase Cloud Messaging (design.md §24.5; KI-45). Off unless the server
-- has FCM_CREDENTIALS; the in-app feed works either way.

-- A handheld or phone's push token, sent by the app after sign-in (PUT /api/me/device). Its own
-- table, not user_devices: that holds one badge per worker, and a supervisor's phone signed in
-- with a password has no badge. One token per device: a new sign-in on it takes the token over.
CREATE TABLE IF NOT EXISTS push_devices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    device_id VARCHAR(256) NOT NULL,
    push_token VARCHAR(4096),
    push_platform VARCHAR(16) NOT NULL CHECK (push_platform IN ('ANDROID', 'IOS')),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (user_id, device_id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS push_devices_token_indx ON push_devices(push_token);

-- What each user wants pushed; no row means everything.
CREATE TABLE IF NOT EXISTS push_preferences (
    user_id BIGINT PRIMARY KEY,
    exceptions BOOL NOT NULL DEFAULT true,
    tasks BOOL NOT NULL DEFAULT true,
    print_jobs BOOL NOT NULL DEFAULT true,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (user_id) REFERENCES users(id)
);

-- Pushes waiting to go, with retries (like integration_outbox, design.md §17.5). Only a title, a
-- short body and a link: no warehouse data leaves in a push.
CREATE TABLE IF NOT EXISTS push_outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id BIGINT NOT NULL,
    kind VARCHAR(16) NOT NULL,
    title VARCHAR(128) NOT NULL,
    body VARCHAR(256) NOT NULL,
    link VARCHAR(256) NOT NULL,
    status VARCHAR(8) NOT NULL DEFAULT 'PENDING',
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at timestamp DEFAULT CURRENT_TIMESTAMP,
    last_error VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (device_id) REFERENCES push_devices(id)
);
CREATE INDEX IF NOT EXISTS push_outbox_due_indx ON push_outbox(status, next_attempt_at);
CREATE INDEX IF NOT EXISTS push_outbox_created_indx ON push_outbox(created_at);

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'push_max_attempts', '5'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'push_max_attempts');
