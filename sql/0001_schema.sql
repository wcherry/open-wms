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
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    name VARCHAR(256) NOT NULL UNIQUE,
    email_address VARCHAR(256) NOT NULL UNIQUE,
    password VARCHAR(256) NOT NULL, --  COMMENT 'hashed password'
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by INTEGER NOT NULL DEFAULT 0,
    updated_by INTEGER NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true);

CREATE TABLE warehouses(
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    name VARCHAR(256),
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by INTEGER NOT NULL DEFAULT 0,
    updated_by INTEGER NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true);

CREATE TABLE loads(
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    type VARCHAR(16),   -- RECEIVING, SHIPPING, TRANSFER
    status VARCHAR(16), -- TRANSENT, DOCK, LOADING, UNLOADING, 
    warehouse_id BIGINT, -- sending warehouse if SHIPPING
    customer_address_id BIGINT, -- address to ship to 
    dock VARCHAR(12),   -- the dock to receive to or send from
    reference_number VARCHAR(256),
    expected_delivery DATE,
    actual_delivery DATE,
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by INTEGER NOT NULL DEFAULT 0,
    updated_by INTEGER NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

CREATE TABLE pallets(
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    scan_code VARCHAR(64) -- label barcode or RFID
);

CREATE TABLE load_pallets(
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    load_id BIGINT,
    pallet_id BIGINT,
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id)
);

CREATE TABLE exceptions(
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    warehouse_id BIGINT NOT NULL,
    location_details VARCHAR(256),
    status VARCHAR(64) NOT NULL,
    message VARCHAR(4096) NOT NULL,
    -- metadata
    created_at timestamp DEFAULT now(),
    updated_at timestamp DEFAULT now(),
    created_by INTEGER NOT NULL DEFAULT 0,
    updated_by INTEGER NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id));

