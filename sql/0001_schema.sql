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
CREATE TABLE auth_users(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    name VARCHAR(256) NOT NULL UNIQUE,
    email_address VARCHAR(256) NOT NULL UNIQUE,
    password VARCHAR(256) NOT NULL, --  COMMENT 'hashed password'
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true);

CREATE TABLE warehouses(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    name VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true);

CREATE TABLE loads(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    load_type VARCHAR(16),   -- RECEIVING, SHIPPING, TRANSFER
    status VARCHAR(16), -- TRANSENT, DOCK, LOADING, UNLOADING, 
    warehouse_id BIGINT UNSIGNED, -- sending warehouse if SHIPPING
    customer_address_id BIGINT UNSIGNED, -- address to ship to 
    dock VARCHAR(12),   -- the dock to receive to or send from
    reference_number VARCHAR(256),
    expected_delivery timestamp,
    actual_delivery timestamp,
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

CREATE TABLE pallets(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    scan_code VARCHAR(64) -- label barcode or RFID
    warehouse_id BIGINT UNSIGNED,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE load_pallets(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    load_id BIGINT UNSIGNED,
    pallet_id BIGINT UNSIGNED,
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id)
);

CREATE TABLE items(
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    prefered_warehouse_id BIGINT UNSIGNED,
    sku VARCHAR(64) NOT NULL,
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
    FOREIGN KEY (prefered_warehouse_id) REFERENCES warehouses(id)
);

CREATE TABLE lots (
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,
    warehouse_id BIGINT UNSIGNED,
    item_code BIGINT UNSIGNED NOT NULL,
    item_best_by_date TIMESTAMP,
    item_qty BIGINT UNSIGNED NOT NULL,
    scan_code VARCHAR(64), -- label barcode or RFID
    pallet_id BIGINT UNSIGNED,
    shelf_space_id BIGINT UNSIGNED,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id)
);

CREATE TABLE exceptions(
    id BIGINT UNSIGNED  PRIMARY KEY AUTO_INCREMENT,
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
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by BIGINT UNSIGNED NULL DEFAULT 0,
    updated_by BIGINT UNSIGNED NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

