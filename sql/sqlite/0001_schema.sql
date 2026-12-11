--
-- The 0001_schema.sql file contains your schema building SQL statements
--
-- For Local Development:
--  Create a mariadb or mysql docker container.
--    Example MariaDB docker command
--      `docker run -p "3306:3306"  \ # open up the default mysql ports
--       --name {project_db}    \ # a friendly name to run the container as
--       --rm                       \ # [Optional] remove the database when you shutdown the container      
--       --env MARIADB_ROOT_PASSWORD={root_password} \ # root password (only for development)
--       --env MARIADB_DATABASE={database_name} \ # the same name as used in the .env file
--       -v ./sql/:/docker-entrypoint-initdb.d/  \ # the important part, runs all the files in the sql directory
--       mariadb:latest         \ # use mariadb or mysql, specify version if known
-- 

-- If you are using the auth module to host your own user authenication 
-- include the block below

--
-- Security and Authentication Section
--
CREATE TABLE addresses (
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
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE users(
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
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE workers(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT UNSIGNED NOT NULL UNIQUE,
    phone_number VARCHAR(64),
    address_id BIGINT UNSIGNED,
    default_shift_number INTEGER,
    default_warehouse_id BIGINT UNSIGNED,
    default_job VARCHAR(64),
    skills VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE user_devices(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT UNSIGNED NOT NULL,
    badge_code VARCHAR(64) default(uuid()),
    badge_pin VARCHAR(8),
    device_id VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE warehouses(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256),
    address_id BIGINT UNSIGNED,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (address_id) REFERENCES addresses(id)
);

CREATE TABLE warehouse_layouts(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    layout_width INTEGER NOT NULL, -- in inches
    layout_height INTEGER NOT NULL, -- in inches
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE docks(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(12) NOT NULL,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE storage_space (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256) NOT NULL,
    storage_region VARCHAR(64),
    space_type VARCHAR(16),   -- SHELF, BIN, PALLET, RACK, FLOOR
    scan_code VARCHAR(64) NOT NULL,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    shelf_width DECIMAL NOT NULL,
    shelf_height DECIMAL NOT NULL,
    shelf_depth DECIMAL NOT NULL,
    temperture DECIMAL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE loads(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_type VARCHAR(16),   -- RECEIVING, SHIPPING, TRANSFER
    status VARCHAR(16), -- TRANSENT, DOCK, LOADING, UNLOADING, 
    warehouse_id BIGINT UNSIGNED, -- sending warehouse if SHIPPING
    customer_address_id BIGINT UNSIGNED, -- address to ship to 
    dock_id BIGINT UNSIGNED,   -- the dock to receive to or send from
    reference_number VARCHAR(256),
    expected_delivery timestamp,
    actual_delivery timestamp,
    completed_at timestamp DEFAULT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);
CREATE INDEX completed_at_indx on loads(completed_at);


CREATE TABLE pallets(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scan_code VARCHAR(64), -- label barcode or RFID
    warehouse_id BIGINT UNSIGNED,
    load_id BIGINT UNSIGNED,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);

CREATE TABLE pallets_history SELECT * FROM pallets WHERE 1=0;
ALTER TABLE pallets_history ADD COLUMN version_id BIGINT PRIMARY KEY AUTO_INCREMENT FIRST,
	ADD COLUMN version_op TINYINT AFTER version_id;

-- DELIMITER $$
-- CREATE DEFINER=`root`@`%` TRIGGER pallets_ins_trg AFTER INSERT ON pallets
-- 	FOR EACH ROW 
--      	BEGIN
-- 			INSERT INTO pallets_history 
-- 				SELECT null,0,a.* FROM pallets a WHERE a.id=NEW.id;
--     	END$$

-- CREATE DEFINER=`root`@`%` TRIGGER pallets_upd_trg AFTER UPDATE ON pallets
-- 	FOR EACH ROW 
--      	BEGIN
-- 			INSERT INTO pallets_history 
-- 				SELECT null,1,a.* FROM pallets a WHERE a.id=NEW.id;
--     	END$$

-- CREATE DEFINER=`root`@`%` TRIGGER pallets_del_trg BEFORE DELETE ON pallets
-- 	FOR EACH ROW 
--      	BEGIN
-- 			INSERT INTO pallets_history 
-- 				SELECT null,2,a.* FROM pallets a WHERE a.id=OLD.id;
--     	END$$

-- DELIMTER ;





CREATE TABLE load_pallets(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT UNSIGNED,
    pallet_id BIGINT UNSIGNED,
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id)
);

CREATE TABLE items(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    prefered_warehouse_id BIGINT UNSIGNED,
    prefered_storage_region VARCHAR(64),
    sku VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(128) NOT NULL,
    default_uom VARCHAR(64),
    safety_stock_qty INTEGER,
    saftey_stock_reorder_qty INTEGER,
    prefered_vendor_id BIGINT UNSIGNED,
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
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (prefered_warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE lots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    status VARCHAR(16) NOT NULL DEFAULT 'INCOMING', -- INCOMING, RECEIVED, OUTGOING, EXPIRED
    warehouse_id BIGINT UNSIGNED,
    sku VARCHAR(64) NOT NULL,
    item_best_by_date TIMESTAMP,
    item_qty BIGINT UNSIGNED NOT NULL,
    scan_code VARCHAR(64), -- label barcode or RFID
    pallet_id BIGINT UNSIGNED,
    storage_id BIGINT UNSIGNED,
            -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id)
);

CREATE TABLE schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    shift_id VARCHAR(16) NOT NULL,
    worker_id BIGINT UNSIGNED NOT NULL,
    start_date timestamp NOT NULL,
    end_date timestamp NOT NULL,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (worker_id) REFERENCES workers(id)
);

CREATE TABLE schedule_pallets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    schedule_id BIGINT UNSIGNED NOT NULL,
    pallet_id BIGINT UNSIGNED NOT NULL,
    load_id BIGINT UNSIGNED NOT NULL,
    storage_id BIGINT UNSIGNED NOT NULL,
    dock_id BIGINT UNSIGNED NOT NULL,   -- this may not be needed - it is on the load
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (schedule_id) REFERENCES schedules(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id),
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);

CREATE TABLE exceptions(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    location_details VARCHAR(256),
    status VARCHAR(64) NOT NULL,
    level INTEGER,  -- 0=Critical, 1=Warn
    code INTEGER,
    ref_id BIGINT UNSIGNED,
    message VARCHAR(256),
    resolve_action_id INTEGER,
    resolve_ref_id BIGINT UNSIGNED,
    resolve_note VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

CREATE TABLE exception_resolve_actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    exception_id BIGINT UNSIGNED, 
    action_id BIGINT UNSIGNED, 
    text VARCHAR(256), 
    ref_id BIGINT UNSIGNED, 
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (exception_id) REFERENCES exceptions(id));

CREATE TABLE settings(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL DEFAULT 0,  -- 0 means global
    name VARCHAR(256) NOT NULL,
    value VARCHAR(256) NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE auth_events(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT UNSIGNED,
    type VARCHAR(64) NOT NULL,  -- LOGIN, LOGOUT, FAILED, PASSWORD_CHANGE, PASSWORD_RESET, ACCOUNT_LOCKED, ACCOUNT_UNLOCKED
    mobile_sign_in BOOL NOT NULL DEFAULT false,
    latitude DECIMAL,
    longitude DECIMAL,
    device_id VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);

CREATE TABLE shifts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    shift_id VARCHAR(16) NOT NULL,
    start_time timestamp NOT NULL,
    end_time timestamp NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE shift_workers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shift_id BIGINT UNSIGNED NOT NULL,
    worker_id BIGINT UNSIGNED NOT NULL,
    clock_in timestamp NOT NULL,
    clock_out timestamp NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (shift_id) REFERENCES shifts(id),
    FOREIGN KEY (worker_id) REFERENCES workers(id)
);

CREATE TABLE companies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(256) NOT NULL,
    company_type varchar(64) NOT NULL, -- Carrier, Vendor, Customer
    address_id BIGINT UNSIGNED,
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
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (address_id) REFERENCES addresses(id)
);

CREATE TABLE container_details (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    container_type VARCHAR(64) NOT NULL,    -- Trailer, Container
    plate_number VARCHAR(64),
    number_of_containers INTEGER,
    reference_number VARCHAR(256),
    carrier_name VARCHAR(256),
    carrier_reference_number VARCHAR(256),
    carrier_company_id BIGINT UNSIGNED,
    driver_name VARCHAR(256),
    driver_phone VARCHAR(64),
    driver_license VARCHAR(64),
    driver_license_state VARCHAR(2),
    driver_license_expiration timestamp    
    -- foreign key (load_id) references loads(id)
);

CREATE TABLE container_loads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    container_id BIGINT UNSIGNED NOT NULL,
    load_id BIGINT UNSIGNED NOT NULL,
    FOREIGN KEY (container_id) REFERENCES container_details(id),
    FOREIGN KEY (load_id) REFERENCES loads(id)
);

CREATE TABLE maintenance_issues (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT UNSIGNED NOT NULL,
    issue_type VARCHAR(64) NOT NULL, 
    description VARCHAR(256),
    status VARCHAR(64) DEFAULT NULL,
    priority VARCHAR(64),
    assigned_to BIGINT UNSIGNED DEFAULT NULL,
    assigned_by BIGINT UNSIGNED DEFAULT NULL,
    assigned_at timestamp DEFAULT NULL,
    resolved_by BIGINT UNSIGNED DEFAULT NULL,
    resolved_at timestamp DEFAULT NULL,
    resolved_notes VARCHAR(256) DEFAULT NULL,
        -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP, -- ON UPDATE CURRENT_TIMESTAMP,
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (assigned_to) REFERENCES workers(id),
    FOREIGN KEY (assigned_by) REFERENCES workers(id),
    FOREIGN KEY (resolved_by) REFERENCES workers(id)
);

CREATE TABLE timeclock (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT UNSIGNED NOT NULL,
    clock_in timestamp NOT NULL,
    clock_out timestamp DEFAULT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id)
);
