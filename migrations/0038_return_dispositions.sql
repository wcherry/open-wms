-- Group C step C2: returns inspection and disposition (agent_docs/design.md §18.2).
-- (The hold reasons RTV_PENDING and REFURBISH came with migration 0037's rebuild of inventory_holds.)

-- What was decided for returned units. A lot's quantities may be split across dispositions; the
-- part decided is split off as its own lot (`lot_id`). `followup` marks the outcome of a
-- refurbish (it doesn't count as a second decision on the units).
CREATE TABLE IF NOT EXISTS return_dispositions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rma_receipt_id BIGINT NOT NULL REFERENCES rma_receipts(id),
    lot_id BIGINT NOT NULL REFERENCES lots(id),
    qty BIGINT NOT NULL CHECK (qty > 0),
    disposition VARCHAR(16) NOT NULL CHECK (disposition IN ('RESTOCK', 'QUARANTINE', 'REFURBISH', 'RETURN_TO_VENDOR', 'DISPOSE')),
    -- RESTOCK as a graded item (decision D3)
    graded_sku VARCHAR(64),
    -- RETURN_TO_VENDOR: who it goes back to
    vendor_id BIGINT REFERENCES companies(id),
    -- The hold the units are on after it (none for RESTOCK)
    hold_reason VARCHAR(16),
    -- The return rule's checklist answers (JSON array of {item, passed, note?})
    checklist_result TEXT,
    note VARCHAR(512),
    followup BOOL NOT NULL DEFAULT false,
    -- The units' value at the lot's cost when decided
    value REAL,
    adjustment_id BIGINT REFERENCES adjustments(id),
    move_task_id BIGINT REFERENCES work_tasks(id),
    decided_by BIGINT NOT NULL,
    decided_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    photo_content_type VARCHAR(32),
    photo_data BLOB
);
CREATE INDEX IF NOT EXISTS return_dispositions_receipt_indx ON return_dispositions(rma_receipt_id);
CREATE INDEX IF NOT EXISTS return_dispositions_lot_indx ON return_dispositions(lot_id);

-- QC rules for receipts (as before) or for returns: the return inspection's checklist.
ALTER TABLE qc_rules ADD COLUMN context VARCHAR(8) NOT NULL DEFAULT 'RECEIPT' CHECK (context IN ('RECEIPT', 'RETURN'));

-- The graded version of another item (open box, B-grade): a RESTOCK may re-SKU to it.
ALTER TABLE items ADD COLUMN graded_from_sku VARCHAR(64);

INSERT INTO adjustment_reasons (code, description, direction) SELECT 'RETURN_SCRAP', 'A customer return scrapped', 'OUT'
    WHERE NOT EXISTS (SELECT 1 FROM adjustment_reasons WHERE code = 'RETURN_SCRAP');

INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'return_disposition_overdue_hours', '48'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'return_disposition_overdue_hours');
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'returns_auto_close', 'true'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'returns_auto_close');
