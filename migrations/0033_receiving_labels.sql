-- Receiving labels on arrival (agent_docs/design.md §19.4). No new tables: a pallet labelled at
-- the dock gets an SSCC LPN as its scan_code, and pallets_history keeps the code it replaced.
--   receiving_label_format: GS1_128 (an SSCC and contents label) or CODE128 (the LPN only)
--   receiving_label_printer: a ZPL printer for Group I's printing; blank prints from the browser
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'receiving_label_format' AS n, 'GS1_128' AS v
    UNION ALL SELECT 'receiving_label_printer', ''
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
