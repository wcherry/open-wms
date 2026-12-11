-- Data correctness (T22, T27). See agent_docs/fix-tasks.md Phase 4.

-- T22: a pallet's load is pallets.load_id. load_pallets duplicated it, was never written by
-- the app, and disagreed with pallets in the demo data.
DROP TABLE IF EXISTS load_pallets;
CREATE INDEX IF NOT EXISTS pallets_load_indx ON pallets(load_id);

-- T27: "no dock available" exceptions get their own code (3); they used to reuse code 1
-- (lot expiry). Codes: 1 lot expiry, 2 load overdue, 3 no dock available.
UPDATE exceptions SET code = 3 WHERE code = 1 AND message LIKE 'No dock available%';

-- T27: the de-duplication lookup for new exceptions.
CREATE INDEX IF NOT EXISTS exceptions_dedupe_indx ON exceptions(status, warehouse_id, code, ref_id);
