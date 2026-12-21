-- Demo data for yard management (design.md §19.3): spots outside the Fresno building, below
-- its docks on the map, and two trailers in the yard: one dropped empty and one loaded that
-- has waited past its carrier's free time, so the yard and the detention rule have something to show.

INSERT INTO yard_spots (warehouse_id, name, spot_type, map_x, map_y, map_width, map_height)
SELECT 1, v.name, v.kind, v.x, 820, 110, 200
FROM (SELECT 'S1' AS name, 'STAGING' AS kind, 60 AS x UNION ALL SELECT 'S2', 'STAGING', 190
      UNION ALL SELECT 'P1', 'PARKING', 400 UNION ALL SELECT 'P2', 'PARKING', 530
      UNION ALL SELECT 'D1', 'DROP', 800 UNION ALL SELECT 'D2', 'DROP', 930) v
WHERE NOT EXISTS (SELECT 1 FROM yard_spots WHERE warehouse_id = 1);

INSERT INTO yard_trailers (warehouse_id, trailer_number, carrier_company_id, carrier_name, state, yard_spot_id, arrived_at, note)
SELECT 1, 'DFL-5310', c.id, c.name, 'EMPTY', s.id, datetime('now', '-26 hours'), 'Dropped empty for outbound'
FROM companies c, yard_spots s
WHERE c.name = 'Demo Freight Lines' AND s.warehouse_id = 1 AND s.name = 'D1'
  AND NOT EXISTS (SELECT 1 FROM yard_trailers WHERE trailer_number = 'DFL-5310');

INSERT INTO yard_trailers (warehouse_id, trailer_number, carrier_company_id, carrier_name, seal_number, state, yard_spot_id, arrived_at)
SELECT 1, 'DFL-7702', c.id, c.name, 'SL-44821', 'LOADED', s.id, datetime('now', '-4 hours')
FROM companies c, yard_spots s
WHERE c.name = 'Demo Freight Lines' AND s.warehouse_id = 1 AND s.name = 'S1'
  AND NOT EXISTS (SELECT 1 FROM yard_trailers WHERE trailer_number = 'DFL-7702');

-- Its load: the first receiving load still to come at Fresno
INSERT INTO yard_trailer_loads (trailer_id, load_id)
SELECT t.id, (SELECT id FROM loads WHERE warehouse_id = 1 AND load_type = 'RECEIVING' AND status = 'SCHEDULED' AND active ORDER BY id LIMIT 1)
FROM yard_trailers t
WHERE t.trailer_number = 'DFL-7702'
  AND EXISTS (SELECT 1 FROM loads WHERE warehouse_id = 1 AND load_type = 'RECEIVING' AND status = 'SCHEDULED' AND active)
  AND NOT EXISTS (SELECT 1 FROM yard_trailer_loads WHERE trailer_id = t.id);
