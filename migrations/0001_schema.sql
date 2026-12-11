--
-- Migration 0001: SQLite schema for Open WMS.
--
-- Applied automatically at startup (sqlx::migrate!), or with `sqlx migrate run`.
-- Statements use IF NOT EXISTS so a database that was built by hand before
-- migrations existed (e.g. the old temp.db) is adopted without errors.
--
-- Only portable SQLite syntax is used (no MySQL types or functions), so the
-- schema works with any SQLite build, including the one bundled into sqlx.
-- The legacy MySQL/MariaDB schema is sql/0001_schema.sql.
--

--
-- Security and Authentication Section
--
CREATE TABLE IF NOT EXISTS addresses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    street1 VARCHAR(256) NOT NULL,
    street2 VARCHAR(256),
    city VARCHAR(256) NOT NULL,
    state VARCHAR(2) NOT NULL,
    region VARCHAR(64),
    country VARCHAR(64) NOT NULL,
    postal_code VARCHAR(10) NOT NULL,
    latitude DECIMAL,
    longitude DECIMAL,
    contact_name VARCHAR(256),
    contact_phone VARCHAR(64),
    contact_email VARCHAR(256),
    contact_fax VARCHAR(64),
    contact_url VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS users(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username VARCHAR(256) NOT NULL UNIQUE,
    password VARCHAR(256) NOT NULL, --  COMMENT 'hashed password'
    email_address VARCHAR(256) NOT NULL UNIQUE,
    first_name VARCHAR(128) NOT NULL,
    last_name VARCHAR(128) NOT NULL,
    role VARCHAR(64) NOT NULL DEFAULT 'user', -- COMMENT 'user, admin, super'
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS workers(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL UNIQUE,
    phone_number VARCHAR(64),
    address_id BIGINT,
    default_shift_number INTEGER,
    default_warehouse_id BIGINT,
    default_job VARCHAR(64),
    skills VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS user_devices(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    badge_code VARCHAR(64) DEFAULT (lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2) || '-' || substr('89ab', 1 + (abs(random()) % 4), 1) || substr(hex(randomblob(2)), 2) || '-' || hex(randomblob(6)))),  -- random UUID v4
    badge_pin VARCHAR(8),
    device_id VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE IF NOT EXISTS warehouses(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256),
    address_id BIGINT,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (address_id) REFERENCES addresses(id)
);

CREATE TABLE IF NOT EXISTS warehouse_layouts(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    layout_width INTEGER NOT NULL, -- in inches
    layout_height INTEGER NOT NULL, -- in inches
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE IF NOT EXISTS docks(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(12) NOT NULL,
    warehouse_id BIGINT NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE IF NOT EXISTS storage_space (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256) NOT NULL,
    storage_region VARCHAR(64),
    space_type VARCHAR(16),   -- SHELF, BIN, PALLET, RACK, FLOOR
    scan_code VARCHAR(64) NOT NULL,
    warehouse_id BIGINT NOT NULL,
    shelf_width DECIMAL NOT NULL,
    shelf_height DECIMAL NOT NULL,
    shelf_depth DECIMAL NOT NULL,
    temperture DECIMAL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE IF NOT EXISTS loads(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_type VARCHAR(16),   -- RECEIVING, SHIPPING, TRANSFER
    status VARCHAR(16), -- TRANSENT, DOCK, LOADING, UNLOADING, 
    warehouse_id BIGINT, -- sending warehouse if SHIPPING
    customer_address_id BIGINT, -- address to ship to 
    dock_id BIGINT,   -- the dock to receive to or send from
    reference_number VARCHAR(256),
    expected_delivery timestamp,
    actual_delivery timestamp,
    completed_at timestamp DEFAULT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);
CREATE INDEX IF NOT EXISTS completed_at_indx on loads(completed_at);


CREATE TABLE IF NOT EXISTS pallets(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scan_code VARCHAR(64), -- label barcode or RFID
    warehouse_id BIGINT,
    load_id BIGINT,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);

-- Audit trail of every change to a pallet. version_op: 0 = insert, 1 = update, 2 = delete.
CREATE TABLE IF NOT EXISTS pallets_history(
    version_id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_op TINYINT NOT NULL,
    id BIGINT,
    scan_code VARCHAR(64),
    warehouse_id BIGINT,
    load_id BIGINT,
    -- metadata
    created_at timestamp,
    updated_at timestamp,
    created_by BIGINT,
    updated_by BIGINT,
    active BOOL
);

CREATE TRIGGER IF NOT EXISTS pallets_ins_trg AFTER INSERT ON pallets
BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (0, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;

CREATE TRIGGER IF NOT EXISTS pallets_upd_trg AFTER UPDATE ON pallets
BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;

CREATE TRIGGER IF NOT EXISTS pallets_del_trg BEFORE DELETE ON pallets
BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, OLD.id, OLD.scan_code, OLD.warehouse_id, OLD.load_id, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;

CREATE TABLE IF NOT EXISTS load_pallets(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT,
    pallet_id BIGINT,
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id)
);

CREATE TABLE IF NOT EXISTS items(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    prefered_warehouse_id BIGINT,
    prefered_storage_region VARCHAR(64),
    sku VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(128) NOT NULL,
    default_uom VARCHAR(64),
    safety_stock_qty INTEGER,
    saftey_stock_reorder_qty INTEGER,
    prefered_vendor_id BIGINT,
    default_uom_weight DECIMAL, 
    default_uom_height DECIMAL,
    default_uom_width DECIMAL,
    default_uom_depth DECIMAL,
    temperture_max DECIMAL,
    temperture_min DECIMAL,
    image_id VARCHAR(64),
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (prefered_warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE IF NOT EXISTS lots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    status VARCHAR(16) NOT NULL DEFAULT 'INCOMING', -- INCOMING, RECEIVED, OUTGOING, EXPIRED
    warehouse_id BIGINT,
    sku VARCHAR(64) NOT NULL,
    item_best_by_date TIMESTAMP,
    item_qty BIGINT NOT NULL,
    scan_code VARCHAR(64), -- label barcode or RFID
    pallet_id BIGINT,
    storage_id BIGINT,
            -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id)
);

CREATE TABLE IF NOT EXISTS schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    shift_id VARCHAR(16) NOT NULL,
    worker_id BIGINT NOT NULL,
    start_date timestamp NOT NULL,
    end_date timestamp NOT NULL,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (worker_id) REFERENCES workers(id)
);

CREATE TABLE IF NOT EXISTS schedule_pallets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    schedule_id BIGINT NOT NULL,
    pallet_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    storage_id BIGINT NOT NULL,
    dock_id BIGINT NOT NULL,   -- this may not be needed - it is on the load
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (schedule_id) REFERENCES schedules(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id),
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);

CREATE TABLE IF NOT EXISTS exceptions(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    location_details VARCHAR(256),
    status VARCHAR(64) NOT NULL,
    level INTEGER,  -- 0=Critical, 1=Warn
    code INTEGER,
    ref_id BIGINT,
    message VARCHAR(256),
    resolve_action_id INTEGER,
    resolve_ref_id BIGINT,
    resolve_note VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

CREATE TABLE IF NOT EXISTS exception_resolve_actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    exception_id BIGINT, 
    action_id BIGINT, 
    text VARCHAR(256), 
    ref_id BIGINT, 
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (exception_id) REFERENCES exceptions(id));

CREATE TABLE IF NOT EXISTS settings(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL DEFAULT 0,  -- 0 means global
    name VARCHAR(256) NOT NULL,
    value VARCHAR(256) NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS auth_events(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT,
    type VARCHAR(64) NOT NULL,  -- LOGIN, LOGOUT, FAILED, PASSWORD_CHANGE, PASSWORD_RESET, ACCOUNT_LOCKED, ACCOUNT_UNLOCKED
    mobile_sign_in BOOL NOT NULL DEFAULT false,
    latitude DECIMAL,
    longitude DECIMAL,
    device_id VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS shifts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    shift_id VARCHAR(16) NOT NULL,
    start_time timestamp NOT NULL,
    end_time timestamp NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE IF NOT EXISTS shift_workers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shift_id BIGINT NOT NULL,
    worker_id BIGINT NOT NULL,
    clock_in timestamp NOT NULL,
    clock_out timestamp NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (shift_id) REFERENCES shifts(id),
    FOREIGN KEY (worker_id) REFERENCES workers(id)
);

CREATE TABLE IF NOT EXISTS companies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256) NOT NULL,
    company_type varchar(64) NOT NULL, -- Carrier, Vendor, Customer
    address_id BIGINT,
    contact_name VARCHAR(256),
    contact_phone VARCHAR(64),
    contact_email VARCHAR(256),
    contact_fax VARCHAR(64),
    contact_url VARCHAR(256),
    is_carrier BOOL NOT NULL DEFAULT false,
    is_vendor BOOL NOT NULL DEFAULT false,
    is_customer BOOL NOT NULL DEFAULT false,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (address_id) REFERENCES addresses(id)
);

CREATE TABLE IF NOT EXISTS container_details (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    container_type VARCHAR(64) NOT NULL,    -- Trailer, Container
    plate_number VARCHAR(64),
    number_of_containers INTEGER,
    reference_number VARCHAR(256),
    carrier_name VARCHAR(256),
    carrier_reference_number VARCHAR(256),
    carrier_company_id BIGINT,
    driver_name VARCHAR(256),
    driver_phone VARCHAR(64),
    driver_license VARCHAR(64),
    driver_license_state VARCHAR(2),
    driver_license_expiration timestamp    
    -- foreign key (load_id) references loads(id)
);

CREATE TABLE IF NOT EXISTS container_loads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    container_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    FOREIGN KEY (container_id) REFERENCES container_details(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);

CREATE TABLE IF NOT EXISTS maintenance_issues (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    issue_type VARCHAR(64) NOT NULL, 
    description VARCHAR(256),
    status VARCHAR(64) DEFAULT NULL,
    priority VARCHAR(64),
    assigned_to BIGINT DEFAULT NULL,
    assigned_by BIGINT DEFAULT NULL,
    assigned_at timestamp DEFAULT NULL,
    resolved_by BIGINT DEFAULT NULL,
    resolved_at timestamp DEFAULT NULL,
    resolved_notes VARCHAR(256) DEFAULT NULL,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (assigned_to) REFERENCES workers(id),
    FOREIGN KEY (assigned_by) REFERENCES workers(id),
    FOREIGN KEY (resolved_by) REFERENCES workers(id)
);

CREATE TABLE IF NOT EXISTS timeclock (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    clock_in timestamp NOT NULL,
    clock_out timestamp DEFAULT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id)
);
