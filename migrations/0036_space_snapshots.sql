-- Group E step E3: space utilization (agent_docs/design.md §20.2).
--
-- A daily snapshot of how full each warehouse is, by storage region and space type: positions
-- (outermost containers against capacity, as occupancy is counted), cube (stock volume against
-- shelf volume) and weight. Stock or locations whose size isn't known are counted apart, never
-- as zero.
CREATE TABLE IF NOT EXISTS space_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    snapshot_on DATE NOT NULL,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    -- '' when not set
    storage_region VARCHAR(64) NOT NULL DEFAULT '',
    space_type VARCHAR(16) NOT NULL DEFAULT '',
    locations BIGINT NOT NULL DEFAULT 0,
    locations_empty BIGINT NOT NULL DEFAULT 0,
    -- locations without a shelf size, left out of cube_capacity
    locations_unknown_size BIGINT NOT NULL DEFAULT 0,
    positions_capacity BIGINT NOT NULL DEFAULT 0,
    positions_used BIGINT NOT NULL DEFAULT 0,
    cube_capacity REAL NOT NULL DEFAULT 0,
    cube_used REAL NOT NULL DEFAULT 0,
    -- base units of stock whose size isn't known, left out of cube_used
    cube_unknown_units BIGINT NOT NULL DEFAULT 0,
    weight_used REAL NOT NULL DEFAULT 0,
    weight_unknown_units BIGINT NOT NULL DEFAULT 0,
    taken_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX IF NOT EXISTS space_snapshots_uindx ON space_snapshots(snapshot_on, warehouse_id, storage_region, space_type);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'space_alert_pct' AS n, '90' AS v
    UNION ALL SELECT 'space_snapshot_days', '730'
    UNION ALL SELECT 'space_snapshot_hour', '1'
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
