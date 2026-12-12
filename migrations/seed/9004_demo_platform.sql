-- Phase 3 demo data (agent_docs/design.md §15).

-- Seed 9003's count is "due today" by the UTC date; with warehouse time zones (§15.9) today can
-- still be yesterday locally, so date it yesterday: due in every zone.
UPDATE cycle_counts SET scheduled_for = date('now', '-1 day')
WHERE status = 'PENDING' AND scheduled_for = date('now') AND created_by = 1;

-- A carrier, hauling the demo receiving load.
INSERT INTO companies (name, company_type, contact_name, contact_phone, is_carrier)
SELECT 'Demo Freight Lines', 'Carrier', 'Dispatch', '555-555-0199', true
WHERE NOT EXISTS (SELECT 1 FROM companies WHERE name = 'Demo Freight Lines');

UPDATE loads SET carrier_company_id = (SELECT id FROM companies WHERE name = 'Demo Freight Lines')
WHERE reference_number = 'DEMO-RECV-1' AND carrier_company_id IS NULL;
