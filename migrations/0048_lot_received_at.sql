-- KI-124: a lot split off another (part of a move, a partial pick, a return's split) keeps the
-- time its stock was received, so a recall or hold scoped by RECEIVED date still covers it.
-- Lots split before this migration keep the old answer (their split time).
ALTER TABLE lots ADD COLUMN received_at timestamp;

DROP VIEW IF EXISTS lot_received_v;
CREATE VIEW lot_received_v AS
SELECT l.id AS lot_id,
    COALESCE(l.received_at,
             (SELECT MIN(t.created_at) FROM inventory_transactions t
              WHERE t.lot_id = l.id AND t.txn_type IN ('RECEIVE', 'TRANSFER_IN', 'RETURN', 'KIT_BUILD', 'KIT_BREAK')),
             l.created_at) AS received_at
FROM lots l;
