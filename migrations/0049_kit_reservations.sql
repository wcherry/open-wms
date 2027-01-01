-- KI-86: a live kit work order (PICKING or BUILDING) reserves what it needs from the stock at its
-- assembly location, so an order's allocation or a move can't take it before the kit is built.
--
-- Per assembly location and SKU, the work orders' needs (oldest order first) are laid end to end
-- against the unheld stored lots there (first to expire first), and each order reserves the part of
-- each lot its stretch of need overlaps. A BREAK order with a named kit lot reserves that lot.
DROP VIEW IF EXISTS kit_reserved_v;
CREATE VIEW kit_reserved_v AS
WITH needs AS (
    SELECT w.id AS work_order_id, w.assembly_storage_id AS storage_id, b.component_sku AS sku, b.qty * w.qty AS qty
    FROM kit_work_orders w JOIN kit_bom_lines b ON b.bom_id = w.bom_id
    WHERE w.active AND w.status IN ('PICKING', 'BUILDING') AND w.direction = 'BUILD'
    UNION ALL
    SELECT w.id, w.assembly_storage_id, w.kit_sku, w.qty
    FROM kit_work_orders w
    WHERE w.active AND w.status IN ('PICKING', 'BUILDING') AND w.direction = 'BREAK' AND w.source_lot_id IS NULL
),
need_spans AS (
    SELECT work_order_id, storage_id, sku,
        SUM(qty) OVER (PARTITION BY storage_id, sku ORDER BY work_order_id ROWS UNBOUNDED PRECEDING) - qty AS start_at,
        SUM(qty) OVER (PARTITION BY storage_id, sku ORDER BY work_order_id ROWS UNBOUNDED PRECEDING) AS end_at
    FROM needs
),
pool AS (
    SELECT l.id AS lot_id, l.storage_id, l.sku, l.item_qty AS qty, l.item_best_by_date AS best_by
    FROM lots l
    WHERE l.status = 'STORED' AND l.active AND l.item_qty > 0
      AND EXISTS (SELECT 1 FROM needs n WHERE n.storage_id = l.storage_id AND n.sku = l.sku)
      AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id)
      -- a lot named by a live BREAK order is that order's alone
      AND NOT EXISTS (SELECT 1 FROM kit_work_orders w WHERE w.source_lot_id = l.id AND w.active AND w.status IN ('PICKING', 'BUILDING'))
),
lot_spans AS (
    SELECT lot_id, storage_id, sku,
        SUM(qty) OVER (PARTITION BY storage_id, sku ORDER BY best_by IS NULL, best_by, lot_id ROWS UNBOUNDED PRECEDING) - qty AS start_at,
        SUM(qty) OVER (PARTITION BY storage_id, sku ORDER BY best_by IS NULL, best_by, lot_id ROWS UNBOUNDED PRECEDING) AS end_at
    FROM pool
)
SELECT n.work_order_id, s.lot_id,
    CASE WHEN n.end_at < s.end_at THEN n.end_at ELSE s.end_at END
        - CASE WHEN n.start_at > s.start_at THEN n.start_at ELSE s.start_at END AS qty
FROM need_spans n JOIN lot_spans s ON s.storage_id = n.storage_id AND s.sku = n.sku
WHERE n.end_at > s.start_at AND s.end_at > n.start_at
UNION ALL
SELECT w.id, l.id, CASE WHEN w.qty < l.item_qty THEN w.qty ELSE l.item_qty END
FROM kit_work_orders w JOIN lots l ON l.id = w.source_lot_id
WHERE w.active AND w.status IN ('PICKING', 'BUILDING') AND w.direction = 'BREAK'
  AND l.active AND l.status = 'STORED' AND l.storage_id = w.assembly_storage_id AND l.item_qty > 0;
