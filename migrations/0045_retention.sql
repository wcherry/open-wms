-- Retention and archiving (design.md §24.3; KI-48, KI-56, KI-62, KI-84).

-- KI-84: migration 0001's pallet history triggers still fired beside 0007's (rewritten in 0022),
-- so every pallet change wrote two history rows. Keep one set.
DROP TRIGGER IF EXISTS pallets_ins_trg;
DROP TRIGGER IF EXISTS pallets_upd_trg;
DROP TRIGGER IF EXISTS pallets_del_trg;

-- The ledger stays append-only, except for the archiver: it opens the gate inside its own
-- transaction (never committed), moves rows it has copied and checked, and closes it again.
CREATE TABLE IF NOT EXISTS archive_gate (opened_by VARCHAR(32) NOT NULL);
DROP TRIGGER IF EXISTS inventory_transactions_no_delete;
CREATE TRIGGER inventory_transactions_no_delete
BEFORE DELETE ON inventory_transactions
WHEN NOT EXISTS (SELECT 1 FROM archive_gate)
BEGIN
    SELECT RAISE(ABORT, 'inventory_transactions is append-only');
END;

-- What each archive or clean-up run did.
CREATE TABLE IF NOT EXISTS retention_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    table_name VARCHAR(64) NOT NULL,
    -- ARCHIVE or DELETE
    action VARCHAR(8) NOT NULL,
    rows_moved BIGINT NOT NULL DEFAULT 0,
    -- The archive files written (years), for ARCHIVE
    years VARCHAR(255),
    error VARCHAR(500),
    started_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    finished_at timestamp
);
CREATE INDEX IF NOT EXISTS idx_retention_runs_table ON retention_runs (table_name, id);
CREATE INDEX IF NOT EXISTS idx_lots_history_version_at ON lots_history (version_at);
CREATE INDEX IF NOT EXISTS idx_pallets_history_version_at ON pallets_history (version_at);
CREATE INDEX IF NOT EXISTS idx_loads_history_version_at ON loads_history (version_at);
CREATE INDEX IF NOT EXISTS idx_orders_history_version_at ON orders_history (version_at);
CREATE INDEX IF NOT EXISTS idx_integration_deliveries_created ON integration_deliveries (created_at);
CREATE INDEX IF NOT EXISTS idx_notification_deliveries_created ON notification_deliveries (created_at);

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'history_retention_days', '730'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'history_retention_days');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'ledger_retention_days', '730'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'ledger_retention_days');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'delivery_retention_days', '90'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'delivery_retention_days');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'outbox_retention_days', '30'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'outbox_retention_days');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'report_run_retention_days', '90'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'report_run_retention_days');
-- The hour (UTC) the archive job runs each day.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'archive_run_hour', '3'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'archive_run_hour');
