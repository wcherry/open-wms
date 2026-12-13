-- Group A steps A1 and A2: customer orders, and planning them onto shipping loads
-- (agent_docs/design.md §17.1, §17.2).
--
-- An order is what a customer wants; a load is what leaves the dock. Planning an order line
-- onto a load adds a load_lines row with order_line_id, so allocation, picking and shipping
-- work as before. How much of a line is planned, allocated, picked and shipped is computed
-- from load_lines and picks (src/orders/service.rs), never stored, so it can't drift.

CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    order_number VARCHAR(64) NOT NULL,
    customer_company_id BIGINT,
    customer_po VARCHAR(64),
    -- Ship-to, kept on the order: a customer ships to many places
    ship_to_name VARCHAR(256),
    ship_to_address1 VARCHAR(256),
    ship_to_address2 VARCHAR(256),
    ship_to_city VARCHAR(128),
    ship_to_state VARCHAR(64),
    ship_to_postal_code VARCHAR(32),
    ship_to_country VARCHAR(64),
    ship_to_phone VARCHAR(64),
    ship_to_email VARCHAR(256),
    requested_ship_date timestamp,
    requested_delivery_date timestamp,
    priority TINYINT NOT NULL DEFAULT 3 CHECK (priority BETWEEN 1 AND 5),
    ship_method VARCHAR(16) CHECK (ship_method IN ('LTL', 'FTL', 'PARCEL', 'PICKUP')),
    carrier_company_id BIGINT,
    service_level VARCHAR(64),
    -- NEW, ALLOCATED, PICKING, PICKED, PARTIALLY_SHIPPED, SHIPPED, ON_HOLD, CANCELLED
    status VARCHAR(20) NOT NULL DEFAULT 'NEW',
    hold_reason VARCHAR(256),
    notes VARCHAR(1024),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (customer_company_id) REFERENCES companies(id),
    FOREIGN KEY (carrier_company_id) REFERENCES companies(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS orders_number_uindx ON orders(warehouse_id, order_number) WHERE active;
CREATE INDEX IF NOT EXISTS orders_status_indx ON orders(warehouse_id, status, requested_ship_date);

CREATE TABLE IF NOT EXISTS order_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id BIGINT NOT NULL,
    line_number INTEGER NOT NULL,
    sku VARCHAR(64) NOT NULL,
    -- In the item's base unit (design.md §16.2)
    qty_ordered BIGINT NOT NULL CHECK (qty_ordered > 0),
    -- Lot requirement: a specific lot (scan code), and/or a minimum shelf life left at picking
    lot_scan_code VARCHAR(64),
    min_days_to_expiry INTEGER CHECK (min_days_to_expiry >= 0),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (order_id) REFERENCES orders(id)
);
CREATE INDEX IF NOT EXISTS order_lines_order_indx ON order_lines(order_id);

ALTER TABLE load_lines ADD COLUMN order_line_id BIGINT REFERENCES order_lines(id);
CREATE INDEX IF NOT EXISTS load_lines_order_line_indx ON load_lines(order_line_id);
ALTER TABLE picks ADD COLUMN order_line_id BIGINT REFERENCES order_lines(id);
CREATE INDEX IF NOT EXISTS picks_order_line_indx ON picks(order_line_id, status);

-- Audit history, as for pallets, lots and loads (migration 0007).
CREATE TABLE IF NOT EXISTS orders_history (
    version_id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_op TINYINT NOT NULL,
    version_at timestamp DEFAULT CURRENT_TIMESTAMP,
    id BIGINT,
    warehouse_id BIGINT,
    order_number VARCHAR(64),
    status VARCHAR(20),
    priority TINYINT,
    requested_ship_date timestamp,
    hold_reason VARCHAR(256),
    created_at timestamp,
    updated_at timestamp,
    created_by BIGINT,
    updated_by BIGINT,
    active BOOL
);
CREATE INDEX IF NOT EXISTS orders_history_id_indx ON orders_history(id);

CREATE TRIGGER IF NOT EXISTS orders_history_insert AFTER INSERT ON orders BEGIN
    INSERT INTO orders_history (version_op, id, warehouse_id, order_number, status, priority, requested_ship_date, hold_reason, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.warehouse_id, NEW.order_number, NEW.status, NEW.priority, NEW.requested_ship_date, NEW.hold_reason, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS orders_history_update AFTER UPDATE ON orders BEGIN
    INSERT INTO orders_history (version_op, id, warehouse_id, order_number, status, priority, requested_ship_date, hold_reason, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, NEW.id, NEW.warehouse_id, NEW.order_number, NEW.status, NEW.priority, NEW.requested_ship_date, NEW.hold_reason, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS orders_history_delete AFTER DELETE ON orders BEGIN
    INSERT INTO orders_history (version_op, id, warehouse_id, order_number, status, priority, requested_ship_date, hold_reason, created_at, updated_at, created_by, updated_by, active)
    VALUES (3, OLD.id, OLD.warehouse_id, OLD.order_number, OLD.status, OLD.priority, OLD.requested_ship_date, OLD.hold_reason, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;
