-- Phase 3: platform and integration (agent_docs/design.md §15).

-- ---------------------------------------------------------------- API keys (§15.5)
-- Only the SHA-256 hash of a key is stored; the key is shown once when created.
CREATE TABLE IF NOT EXISTS api_keys (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(64) NOT NULL,
    key_prefix VARCHAR(16) NOT NULL,
    key_hash VARCHAR(64) NOT NULL UNIQUE,
    role VARCHAR(64) NOT NULL,
    last_used_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

-- ---------------------------------------------------------------- Integration webhooks (§15.6)
-- Events are sent to `url` as JSON, signed with HMAC-SHA256 of the body using `secret`.
CREATE TABLE IF NOT EXISTS integration_webhooks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(64) NOT NULL,
    url VARCHAR(1024) NOT NULL,
    -- Comma-separated event names, or '*' for all
    events VARCHAR(512) NOT NULL DEFAULT '*',
    secret VARCHAR(128) NOT NULL,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS integration_deliveries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    webhook_id BIGINT NOT NULL,
    event VARCHAR(64) NOT NULL,
    status VARCHAR(8) NOT NULL CHECK (status IN ('SENT', 'FAILED')),
    detail VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (webhook_id) REFERENCES integration_webhooks(id)
);
CREATE INDEX IF NOT EXISTS integration_deliveries_webhook_indx ON integration_deliveries(webhook_id, id);

-- ---------------------------------------------------------------- Carriers (§15.6)
ALTER TABLE loads ADD COLUMN carrier_company_id BIGINT REFERENCES companies(id);

-- ---------------------------------------------------------------- Gate check-in (§15.7)
-- container_details becomes a gate visit: a trailer or container that arrived at a
-- warehouse, its driver and carrier, linked to its loads by container_loads.
ALTER TABLE container_details ADD COLUMN warehouse_id BIGINT REFERENCES warehouses(id);
ALTER TABLE container_details ADD COLUMN trailer_number VARCHAR(64);
ALTER TABLE container_details ADD COLUMN seal_number VARCHAR(64);
ALTER TABLE container_details ADD COLUMN status VARCHAR(16) NOT NULL DEFAULT 'CHECKED_IN';
ALTER TABLE container_details ADD COLUMN checked_in_at timestamp;
ALTER TABLE container_details ADD COLUMN checked_out_at timestamp;
ALTER TABLE container_details ADD COLUMN notes VARCHAR(512);
ALTER TABLE container_details ADD COLUMN created_at timestamp;
ALTER TABLE container_details ADD COLUMN updated_at timestamp;
ALTER TABLE container_details ADD COLUMN created_by BIGINT NOT NULL DEFAULT 0;
ALTER TABLE container_details ADD COLUMN updated_by BIGINT NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS container_details_gate_indx ON container_details(warehouse_id, status);
CREATE INDEX IF NOT EXISTS container_loads_load_indx ON container_loads(load_id);

-- ---------------------------------------------------------------- SSO (§15.3)
-- The OpenID Connect subject (issuer + sub) a user signed in with.
ALTER TABLE users ADD COLUMN sso_subject VARCHAR(512);
CREATE UNIQUE INDEX IF NOT EXISTS users_sso_subject_indx ON users(sso_subject) WHERE sso_subject IS NOT NULL;

-- ---------------------------------------------------------------- Mobile offline queue (§15.8)
-- A request replayed from a device's offline queue is applied once: the same
-- (device, request id) returns the saved answer.
CREATE TABLE IF NOT EXISTS mobile_requests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id VARCHAR(256) NOT NULL,
    client_request_id VARCHAR(64) NOT NULL,
    user_id BIGINT NOT NULL,
    status_code INTEGER NOT NULL,
    response TEXT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (device_id, client_request_id)
);

-- ---------------------------------------------------------------- Time zones (§15.9)
-- time_zone is now an IANA name; country_code is a locale for formatting.
UPDATE settings SET value = 'America/Los_Angeles' WHERE name = 'time_zone' AND value IN ('PST', 'PDT', 'PST8PDT', 'US/Pacific');
UPDATE settings SET value = 'America/New_York' WHERE name = 'time_zone' AND value IN ('EST', 'EDT', 'EST5EDT', 'US/Eastern');
UPDATE settings SET value = 'America/Chicago' WHERE name = 'time_zone' AND value IN ('CST', 'CDT', 'CST6CDT', 'US/Central');
UPDATE settings SET value = 'America/Denver' WHERE name = 'time_zone' AND value IN ('MST', 'MDT', 'MST7MDT', 'US/Mountain');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'time_zone', 'UTC' WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'time_zone');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'country_code', 'en-US' WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'country_code');
