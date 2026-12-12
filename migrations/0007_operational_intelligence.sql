-- Phase 2: operational intelligence (agent_docs/design.md §14).

-- ---------------------------------------------------------------- Rules
-- Thresholds for the new rules; each can be overridden per warehouse.
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, name, value FROM (
    SELECT 'putaway_overdue_min' AS name, '120' AS value
    UNION ALL SELECT 'dock_idle_min', '60'
    UNION ALL SELECT 'empty_load_warning_hours', '24'
    UNION ALL SELECT 'cycle_count_interval_days', '30'
) AS defaults
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = defaults.name);

CREATE INDEX IF NOT EXISTS exceptions_open_indx ON exceptions(status, warehouse_id, code);
CREATE INDEX IF NOT EXISTS timeclock_shift_worker_indx ON timeclock(shift_worker_id);

-- ---------------------------------------------------------------- Inventory valuation
-- What one unit of an item is worth, for the valuation report.
ALTER TABLE items ADD COLUMN unit_cost DECIMAL;

-- ---------------------------------------------------------------- Notifications
-- A user's subscription to exceptions in one warehouse (0 = all of them), by level:
-- max_level 0 = errors only, 1 = errors and warnings.
CREATE TABLE IF NOT EXISTS notification_subscriptions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    max_level INTEGER NOT NULL DEFAULT 0 CHECK (max_level IN (0, 1)),
    channel VARCHAR(16) NOT NULL CHECK (channel IN ('IN_APP', 'EMAIL', 'WEBHOOK')),
    -- The email address or webhook URL; NULL for IN_APP.
    target VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (user_id) REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS notification_subscriptions_user_indx ON notification_subscriptions(user_id, active);

-- The in-app feed (the web page and the mobile app read it).
CREATE TABLE IF NOT EXISTS notifications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id BIGINT NOT NULL,
    exception_id BIGINT NOT NULL,
    warehouse_id BIGINT NOT NULL,
    level INTEGER NOT NULL,
    code INTEGER NOT NULL,
    message VARCHAR(256) NOT NULL,
    read_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (exception_id) REFERENCES exceptions(id)
);
CREATE INDEX IF NOT EXISTS notifications_user_indx ON notifications(user_id, read_at);

-- Each email or webhook delivery attempt.
CREATE TABLE IF NOT EXISTS notification_deliveries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    subscription_id BIGINT NOT NULL,
    exception_id BIGINT,
    status VARCHAR(16) NOT NULL CHECK (status IN ('SENT', 'FAILED')),
    detail VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (subscription_id) REFERENCES notification_subscriptions(id)
);

-- ---------------------------------------------------------------- Cycle counting
CREATE TABLE IF NOT EXISTS cycle_counts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    storage_id BIGINT NOT NULL,
    scheduled_for DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'COUNTED', 'CANCELLED')),
    counted_by BIGINT,
    counted_at timestamp,
    notes VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id)
);
CREATE INDEX IF NOT EXISTS cycle_counts_storage_indx ON cycle_counts(storage_id, status);
CREATE INDEX IF NOT EXISTS cycle_counts_warehouse_indx ON cycle_counts(warehouse_id, status, scheduled_for);

-- What the system expected and what was counted, per lot, saved when the count is submitted.
CREATE TABLE IF NOT EXISTS cycle_count_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cycle_count_id BIGINT NOT NULL,
    lot_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    expected_qty BIGINT NOT NULL,
    counted_qty BIGINT NOT NULL CHECK (counted_qty >= 0),
    FOREIGN KEY (cycle_count_id) REFERENCES cycle_counts(id),
    FOREIGN KEY (lot_id) REFERENCES lots(id)
);
CREATE INDEX IF NOT EXISTS cycle_count_lines_count_indx ON cycle_count_lines(cycle_count_id);

-- ---------------------------------------------------------------- Audit history
-- Every insert, update and delete of a pallet, lot or load is copied to its history table.
-- version_op: 1 = insert, 2 = update, 3 = delete. updated_by on the copied row says who.
DROP TABLE IF EXISTS pallets_history;
CREATE TABLE pallets_history (
    version_id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_op TINYINT NOT NULL,
    version_at timestamp DEFAULT CURRENT_TIMESTAMP,
    id BIGINT,
    scan_code VARCHAR(64),
    warehouse_id BIGINT,
    load_id BIGINT,
    created_at timestamp,
    updated_at timestamp,
    created_by BIGINT,
    updated_by BIGINT,
    active BOOL
);
CREATE INDEX pallets_history_id_indx ON pallets_history(id);

CREATE TABLE IF NOT EXISTS lots_history (
    version_id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_op TINYINT NOT NULL,
    version_at timestamp DEFAULT CURRENT_TIMESTAMP,
    id BIGINT,
    status VARCHAR(16),
    warehouse_id BIGINT,
    sku VARCHAR(64),
    item_best_by_date timestamp,
    item_qty BIGINT,
    scan_code VARCHAR(64),
    pallet_id BIGINT,
    storage_id BIGINT,
    created_at timestamp,
    updated_at timestamp,
    created_by BIGINT,
    updated_by BIGINT,
    active BOOL
);
CREATE INDEX IF NOT EXISTS lots_history_id_indx ON lots_history(id);

CREATE TABLE IF NOT EXISTS loads_history (
    version_id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_op TINYINT NOT NULL,
    version_at timestamp DEFAULT CURRENT_TIMESTAMP,
    id BIGINT,
    load_type VARCHAR(16),
    status VARCHAR(16),
    warehouse_id BIGINT,
    dock_id BIGINT,
    reference_number VARCHAR(256),
    expected_delivery timestamp,
    actual_delivery timestamp,
    completed_at timestamp,
    created_at timestamp,
    updated_at timestamp,
    created_by BIGINT,
    updated_by BIGINT,
    active BOOL
);
CREATE INDEX IF NOT EXISTS loads_history_id_indx ON loads_history(id);

CREATE TRIGGER IF NOT EXISTS pallets_history_insert AFTER INSERT ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS pallets_history_update AFTER UPDATE ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, NEW.id, NEW.scan_code, NEW.warehouse_id, NEW.load_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS pallets_history_delete AFTER DELETE ON pallets BEGIN
    INSERT INTO pallets_history (version_op, id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (3, OLD.id, OLD.scan_code, OLD.warehouse_id, OLD.load_id, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;

CREATE TRIGGER IF NOT EXISTS lots_history_insert AFTER INSERT ON lots BEGIN
    INSERT INTO lots_history (version_op, id, status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.status, NEW.warehouse_id, NEW.sku, NEW.item_best_by_date, NEW.item_qty, NEW.scan_code, NEW.pallet_id, NEW.storage_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS lots_history_update AFTER UPDATE ON lots BEGIN
    INSERT INTO lots_history (version_op, id, status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, NEW.id, NEW.status, NEW.warehouse_id, NEW.sku, NEW.item_best_by_date, NEW.item_qty, NEW.scan_code, NEW.pallet_id, NEW.storage_id, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS lots_history_delete AFTER DELETE ON lots BEGIN
    INSERT INTO lots_history (version_op, id, status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_at, updated_at, created_by, updated_by, active)
    VALUES (3, OLD.id, OLD.status, OLD.warehouse_id, OLD.sku, OLD.item_best_by_date, OLD.item_qty, OLD.scan_code, OLD.pallet_id, OLD.storage_id, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;

CREATE TRIGGER IF NOT EXISTS loads_history_insert AFTER INSERT ON loads BEGIN
    INSERT INTO loads_history (version_op, id, load_type, status, warehouse_id, dock_id, reference_number, expected_delivery, actual_delivery, completed_at, created_at, updated_at, created_by, updated_by, active)
    VALUES (1, NEW.id, NEW.load_type, NEW.status, NEW.warehouse_id, NEW.dock_id, NEW.reference_number, NEW.expected_delivery, NEW.actual_delivery, NEW.completed_at, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS loads_history_update AFTER UPDATE ON loads BEGIN
    INSERT INTO loads_history (version_op, id, load_type, status, warehouse_id, dock_id, reference_number, expected_delivery, actual_delivery, completed_at, created_at, updated_at, created_by, updated_by, active)
    VALUES (2, NEW.id, NEW.load_type, NEW.status, NEW.warehouse_id, NEW.dock_id, NEW.reference_number, NEW.expected_delivery, NEW.actual_delivery, NEW.completed_at, NEW.created_at, NEW.updated_at, NEW.created_by, NEW.updated_by, NEW.active);
END;
CREATE TRIGGER IF NOT EXISTS loads_history_delete AFTER DELETE ON loads BEGIN
    INSERT INTO loads_history (version_op, id, load_type, status, warehouse_id, dock_id, reference_number, expected_delivery, actual_delivery, completed_at, created_at, updated_at, created_by, updated_by, active)
    VALUES (3, OLD.id, OLD.load_type, OLD.status, OLD.warehouse_id, OLD.dock_id, OLD.reference_number, OLD.expected_delivery, OLD.actual_delivery, OLD.completed_at, OLD.created_at, OLD.updated_at, OLD.created_by, OLD.updated_by, OLD.active);
END;
