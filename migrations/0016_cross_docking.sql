-- Group A step A8: cross-docking (agent_docs/design.md §17.8).
-- A cross-dock lane is a storage location with space_type 'CROSS_DOCK'.

-- A pick made from stock that went straight from receiving to a cross-dock lane.
ALTER TABLE picks ADD COLUMN cross_docked BOOLEAN NOT NULL DEFAULT false;

-- Stock moved into a cross-dock lane, for CROSS_DOCK_STALE (exception 16).
CREATE TABLE cross_docks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id INTEGER NOT NULL REFERENCES warehouses(id),
    pallet_id INTEGER NOT NULL REFERENCES pallets(id),   -- the inbound pallet
    lot_id INTEGER NOT NULL REFERENCES lots(id),         -- the lot now in the lane
    storage_id INTEGER NOT NULL REFERENCES storage_space(id),
    load_id INTEGER NOT NULL REFERENCES loads(id),       -- the outbound load
    order_line_id INTEGER REFERENCES order_lines(id),
    pick_id INTEGER REFERENCES picks(id),
    qty INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by INTEGER
);
CREATE INDEX idx_cross_docks_lot ON cross_docks(lot_id);
CREATE INDEX idx_cross_docks_load ON cross_docks(load_id);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'cross_dock_enabled', 'false'
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = 'cross_dock_enabled');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'cross_dock_window_hours', '24'
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = 'cross_dock_window_hours');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'cross_dock_stale_hours', '4'
WHERE NOT EXISTS (SELECT 1 FROM settings s WHERE s.warehouse_id = 0 AND s.name = 'cross_dock_stale_hours');
