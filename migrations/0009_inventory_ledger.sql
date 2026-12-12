-- Group B step B1: the inventory ledger (agent_docs/design.md §16.1).
--
-- One row for every change to a lot's quantity, location or status, written in the same
-- database transaction as the change. `qty_delta` is the change in on-hand stock: a lot is on
-- hand while it is RECEIVED, STORED or PICKED, so per lot SUM(qty_delta) equals its quantity
-- while on hand and 0 otherwise (INCOMING, SHIPPED, EXPIRED, REMOVED). `qty` is how much the
-- row is about (the lot's quantity for a move, the size of the change otherwise).
--
-- Existing stock gets its opening balance at startup (inventory::ledger::backfill), not here,
-- because demo data is loaded after the schema migrations.
CREATE TABLE IF NOT EXISTS inventory_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    txn_type VARCHAR(24) NOT NULL,
    sku VARCHAR(64) NOT NULL,
    lot_id BIGINT NOT NULL,
    qty BIGINT NOT NULL,
    qty_delta BIGINT NOT NULL,
    from_storage_id BIGINT,
    to_storage_id BIGINT,
    from_status VARCHAR(16),
    to_status VARCHAR(16),
    reason_code VARCHAR(32),
    ref_type VARCHAR(24),
    ref_id BIGINT,
    note VARCHAR(255),
    created_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS inventory_txn_sku_indx ON inventory_transactions(warehouse_id, sku, created_at);
CREATE INDEX IF NOT EXISTS inventory_txn_lot_indx ON inventory_transactions(lot_id);
CREATE INDEX IF NOT EXISTS inventory_txn_ref_indx ON inventory_transactions(ref_type, ref_id);

-- The ledger is the audit trail: rows are never changed or removed.
CREATE TRIGGER IF NOT EXISTS inventory_transactions_no_update
BEFORE UPDATE ON inventory_transactions
BEGIN
    SELECT RAISE(ABORT, 'inventory_transactions is append-only');
END;

CREATE TRIGGER IF NOT EXISTS inventory_transactions_no_delete
BEFORE DELETE ON inventory_transactions
BEGIN
    SELECT RAISE(ABORT, 'inventory_transactions is append-only');
END;
