-- Group B step B10: costing by lot (agent_docs/design.md §16.10).

-- What one base unit of the lot cost at receipt; NULL means the item's standard cost.
ALTER TABLE lots ADD COLUMN unit_cost REAL;

-- The value of each ledger row: the unit cost used and qty_delta x unit cost (signed).
ALTER TABLE inventory_transactions ADD COLUMN unit_cost REAL;
ALTER TABLE inventory_transactions ADD COLUMN extended_cost REAL;

-- AVERAGE costing: the running average cost per SKU and warehouse, updated on each receipt.
CREATE TABLE IF NOT EXISTS average_costs (
    warehouse_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    avg_cost REAL NOT NULL,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (warehouse_id, sku)
);

-- STANDARD (the item's unit cost, as before), FIFO (each lot's own cost: specific
-- identification, decision D3) or AVERAGE. Per warehouse, or 0 for all.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'costing_method', 'STANDARD'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'costing_method');

-- The cost per base unit of each lot under its warehouse's costing method.
CREATE VIEW IF NOT EXISTS lot_costs_v AS
SELECT l.id AS lot_id, l.warehouse_id, l.sku,
    COALESCE((SELECT s.value FROM settings s WHERE s.name = 'costing_method' AND s.active AND s.warehouse_id IN (COALESCE(l.warehouse_id, 0), 0)
              ORDER BY s.warehouse_id DESC LIMIT 1), 'STANDARD') AS method,
    CASE COALESCE((SELECT s.value FROM settings s WHERE s.name = 'costing_method' AND s.active AND s.warehouse_id IN (COALESCE(l.warehouse_id, 0), 0)
                   ORDER BY s.warehouse_id DESC LIMIT 1), 'STANDARD')
        WHEN 'FIFO' THEN COALESCE(l.unit_cost, CAST(i.unit_cost AS REAL))
        WHEN 'AVERAGE' THEN COALESCE((SELECT a.avg_cost FROM average_costs a WHERE a.warehouse_id = l.warehouse_id AND a.sku = l.sku),
                                     l.unit_cost, CAST(i.unit_cost AS REAL))
        ELSE CAST(i.unit_cost AS REAL)
    END AS unit_cost,
    -- What the lot cost when it came in (FIFO and AVERAGE); STANDARD uses the item's cost
    CASE COALESCE((SELECT s.value FROM settings s WHERE s.name = 'costing_method' AND s.active AND s.warehouse_id IN (COALESCE(l.warehouse_id, 0), 0)
                   ORDER BY s.warehouse_id DESC LIMIT 1), 'STANDARD')
        WHEN 'STANDARD' THEN CAST(i.unit_cost AS REAL)
        ELSE COALESCE(l.unit_cost, CAST(i.unit_cost AS REAL))
    END AS receipt_cost
FROM lots l LEFT JOIN items i ON i.sku = l.sku;
