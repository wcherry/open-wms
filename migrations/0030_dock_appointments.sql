-- Dock appointments and carrier accounts (design.md §19.1, Group D's D1).
--
-- An appointment reserves a dock for a window for one or more loads, and decides their dock and
-- expected time. Docks get a direction, opening hours and closures. Carrier users belong to a
-- carrier company and book their own company's loads.

-- INBOUND, OUTBOUND or BOTH (existing docks keep taking both)
ALTER TABLE docks ADD COLUMN direction VARCHAR(8) NOT NULL DEFAULT 'BOTH';

-- Opening hours per dock and weekday (0 = Monday), in the warehouse's time zone, 'HH:MM'. A dock
-- with no rows is open around the clock; a weekday without a row is closed that day.
CREATE TABLE IF NOT EXISTS dock_hours (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    dock_id BIGINT NOT NULL,
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    opens VARCHAR(5) NOT NULL,
    closes VARCHAR(5) NOT NULL,
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS dock_hours_uindx ON dock_hours(dock_id, weekday);

-- Holidays and repairs: one dock, or every dock of the warehouse (dock_id 0)
CREATE TABLE IF NOT EXISTS dock_closures (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    dock_id BIGINT NOT NULL DEFAULT 0,
    starts_at timestamp NOT NULL,
    ends_at timestamp NOT NULL,
    reason VARCHAR(256),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE INDEX IF NOT EXISTS dock_closures_indx ON dock_closures(warehouse_id, starts_at);

CREATE TABLE IF NOT EXISTS dock_appointments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    dock_id BIGINT NOT NULL,
    -- INBOUND or OUTBOUND, from its loads
    direction VARCHAR(8) NOT NULL,
    starts_at timestamp NOT NULL,
    ends_at timestamp NOT NULL,
    carrier_company_id BIGINT,
    vendor_company_id BIGINT,
    customer_company_id BIGINT,
    -- PO, BOL or ASN
    reference VARCHAR(64),
    contact_email VARCHAR(256),
    note VARCHAR(512),
    -- BOOKED, ARRIVED, AT_DOCK, DONE, NO_SHOW, CANCELLED
    status VARCHAR(16) NOT NULL DEFAULT 'BOOKED',
    arrived_at timestamp,
    -- Negative early, positive late
    arrival_minutes INTEGER,
    booked_by BIGINT NOT NULL,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);
CREATE INDEX IF NOT EXISTS dock_appointments_dock_indx ON dock_appointments(dock_id, starts_at);
CREATE INDEX IF NOT EXISTS dock_appointments_wh_indx ON dock_appointments(warehouse_id, starts_at);
CREATE INDEX IF NOT EXISTS dock_appointments_carrier_indx ON dock_appointments(carrier_company_id, starts_at);

-- The loads an appointment covers. A load is in at most one live appointment (enforced by the code).
CREATE TABLE IF NOT EXISTS appointment_loads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    appointment_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    FOREIGN KEY (appointment_id) REFERENCES dock_appointments(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS appointment_loads_uindx ON appointment_loads(appointment_id, load_id);
CREATE INDEX IF NOT EXISTS appointment_loads_load_indx ON appointment_loads(load_id);

-- The company a carrier user belongs to (only users with the carrier role have one)
ALTER TABLE users ADD COLUMN company_id BIGINT REFERENCES companies(id);

-- One-time links to set a password; the token is stored hashed (SHA-256)
CREATE TABLE IF NOT EXISTS user_invitations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    token_hash VARCHAR(64) NOT NULL UNIQUE,
    expires_at timestamp NOT NULL,
    -- Used: replaced by a newer link, or accepted
    used_at timestamp,
    -- The password was set with it
    accepted_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    FOREIGN KEY (user_id) REFERENCES users(id)
);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'appointment_slot_min' AS n, '30' AS v
    UNION ALL SELECT 'appointment_grace_min', '15'
    UNION ALL SELECT 'appointment_no_show_min', '120'
    UNION ALL SELECT 'appointment_booking_days', '14'
    UNION ALL SELECT 'appointment_min_notice_hours', '2'
    UNION ALL SELECT 'max_inbound_appointments_per_slot', '0'
    UNION ALL SELECT 'carrier_booking_enabled', 'true'
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
