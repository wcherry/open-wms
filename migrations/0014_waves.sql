-- Group A step A4: waves; batch, cluster and zone picking (agent_docs/design.md §17.6).

-- Saved rules for choosing a wave's orders.
CREATE TABLE IF NOT EXISTS wave_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    name VARCHAR(64) NOT NULL,
    -- DISCRETE, BATCH, CLUSTER or ZONE
    strategy VARCHAR(16) NOT NULL DEFAULT 'DISCRETE',
    carrier_company_id BIGINT,
    ship_method VARCHAR(16),
    -- Orders due to ship by this many days from the wave's day (0: today)
    ship_within_days INTEGER,
    -- Orders of this priority or more urgent (1 is most urgent)
    max_priority INTEGER,
    max_orders INTEGER,
    max_lines INTEGER,
    -- Time of day the wave must be picked by, HH:MM
    cutoff_time VARCHAR(5),
    -- Totes per picker for CLUSTER
    cluster_size INTEGER,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (carrier_company_id) REFERENCES companies(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS wave_templates_name_uindx ON wave_templates(warehouse_id, name) WHERE active;

-- PLANNED → RELEASED → PICKING → DONE, or CANCELLED.
CREATE TABLE IF NOT EXISTS waves (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL,
    name VARCHAR(64) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'PLANNED',
    strategy VARCHAR(16) NOT NULL DEFAULT 'DISCRETE',
    template_id BIGINT,
    cutoff_at timestamp,
    cluster_size INTEGER NOT NULL DEFAULT 4,
    released_at timestamp,
    released_by BIGINT,
    finished_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id),
    FOREIGN KEY (template_id) REFERENCES wave_templates(id),
    FOREIGN KEY (released_by) REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS waves_status_indx ON waves(warehouse_id, status);

-- A wave's orders. An order is in at most one wave that isn't DONE or CANCELLED.
CREATE TABLE IF NOT EXISTS wave_orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    wave_id BIGINT NOT NULL,
    order_id BIGINT NOT NULL,
    FOREIGN KEY (wave_id) REFERENCES waves(id),
    FOREIGN KEY (order_id) REFERENCES orders(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS wave_orders_uindx ON wave_orders(wave_id, order_id);
CREATE INDEX IF NOT EXISTS wave_orders_order_indx ON wave_orders(order_id);

-- Pick tasks learn their order and wave; BATCH tasks share a group (the lead task's id);
-- CLUSTER tasks name the tote their order goes into.
ALTER TABLE work_tasks ADD COLUMN order_id BIGINT REFERENCES orders(id);
ALTER TABLE work_tasks ADD COLUMN wave_id BIGINT REFERENCES waves(id);
ALTER TABLE work_tasks ADD COLUMN group_id BIGINT;
ALTER TABLE work_tasks ADD COLUMN tote_scan_code VARCHAR(64);
CREATE INDEX IF NOT EXISTS work_tasks_wave_indx ON work_tasks(wave_id, status);
CREATE INDEX IF NOT EXISTS work_tasks_group_indx ON work_tasks(group_id);

UPDATE work_tasks SET order_id = (
    SELECT ol.order_id FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id WHERE p.id = work_tasks.pick_id
) WHERE kind = 'PICK' AND order_id IS NULL;

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'wave_risk_margin_min', '60'
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = 'wave_risk_margin_min');
