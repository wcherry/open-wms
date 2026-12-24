-- Group H step H1: standard warehouse KPIs (agent_docs/design.md §22.1).
-- KPIs are computed live from the records (decision D2); only the targets are stored.

-- A KPI's target and warning threshold for a warehouse (0 = every warehouse, the default for
-- those without their own). A day worse than `warning` raises exception 34 KPI_BELOW_TARGET.
CREATE TABLE IF NOT EXISTS kpi_targets (
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    kpi VARCHAR(40) NOT NULL,
    target REAL,
    warning REAL,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (warehouse_id, kpi)
);

-- The indexes the KPI queries read by.
CREATE INDEX IF NOT EXISTS idx_loads_wh_delivery ON loads (warehouse_id, actual_delivery);
CREATE INDEX IF NOT EXISTS idx_loads_wh_completed ON loads (warehouse_id, load_type, completed_at);
CREATE INDEX IF NOT EXISTS idx_txn_type_ref ON inventory_transactions (txn_type, ref_type, ref_id);
CREATE INDEX IF NOT EXISTS idx_cycle_counts_wh_counted ON cycle_counts (warehouse_id, counted_at);
CREATE INDEX IF NOT EXISTS idx_receipt_reports_wh_created ON receipt_reports (warehouse_id, created_at);
CREATE INDEX IF NOT EXISTS idx_work_tasks_kind_finished ON work_tasks (warehouse_id, kind, finished_at);
CREATE INDEX IF NOT EXISTS idx_picks_order_line ON picks (order_line_id);
CREATE INDEX IF NOT EXISTS idx_appointments_wh_arrived ON dock_appointments (warehouse_id, arrived_at);

-- Seconds a KPI answer is kept in memory (0 = always recompute).
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'kpi_cache_seconds', '60'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'kpi_cache_seconds');
