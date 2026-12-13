-- Demo carton types for the packing station (design.md §17.4). Sizes and weights are in the
-- items' units (centimetres and kilograms in the demo data).
INSERT INTO carton_types (warehouse_id, name, length, width, height, max_weight, tare_weight)
SELECT 0, name, length, width, height, max_weight, tare_weight FROM (
    SELECT 'Small' AS name, 30 AS length, 20 AS width, 15 AS height, 10 AS max_weight, 0.3 AS tare_weight
    UNION ALL SELECT 'Medium', 40, 30, 30, 20, 0.6
    UNION ALL SELECT 'Large', 60, 40, 40, 30, 1.0
) AS demo
WHERE NOT EXISTS (SELECT 1 FROM carton_types c WHERE c.warehouse_id = 0 AND c.name = demo.name AND c.active);
