-- Group D step D2: receiving with discrepancies (agent_docs/design.md §19.2).

-- The vendor sending a receiving load (from the ASN's vendorCompanyId, or set on the load).
ALTER TABLE loads ADD COLUMN vendor_company_id BIGINT REFERENCES companies(id);
-- Where a vendor wants receipt reports (a returns or claims desk); else its contact_email.
ALTER TABLE companies ADD COLUMN receiving_report_email VARCHAR(256);

-- One row per expected lot as received: what the ASN said and what was counted.
CREATE TABLE IF NOT EXISTS receipt_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT NOT NULL REFERENCES loads(id),
    pallet_id BIGINT NOT NULL REFERENCES pallets(id),
    lot_id BIGINT NOT NULL REFERENCES lots(id),
    warehouse_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    lot_code VARCHAR(64),
    qty_expected BIGINT NOT NULL,
    -- Good units received (the lot's quantity now)
    qty_received BIGINT NOT NULL,
    qty_damaged BIGINT NOT NULL DEFAULT 0,
    damage_reason VARCHAR(64),
    -- The lot the damaged units were split onto, on a DAMAGE hold
    damaged_lot_id BIGINT REFERENCES lots(id),
    note VARCHAR(512),
    -- The pallet never arrived (recorded when the load was completed)
    never_arrived BOOL NOT NULL DEFAULT false,
    received_by BIGINT,
    received_at timestamp DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX IF NOT EXISTS receipt_lines_lot_uindx ON receipt_lines(lot_id);
CREATE INDEX IF NOT EXISTS receipt_lines_load_indx ON receipt_lines(load_id);

-- Stock that arrived but wasn't on the ASN, received onto a new pallet.
CREATE TABLE IF NOT EXISTS receipt_extras (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT NOT NULL REFERENCES loads(id),
    pallet_id BIGINT NOT NULL REFERENCES pallets(id),
    lot_id BIGINT NOT NULL REFERENCES lots(id),
    warehouse_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL,
    qty BIGINT NOT NULL CHECK (qty > 0),
    lot_code VARCHAR(64),
    best_by timestamp,
    note VARCHAR(512),
    created_by BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS receipt_extras_load_indx ON receipt_extras(load_id);

-- A photo per received pallet (damage, a broken wrap): the latest replaces the earlier one.
CREATE TABLE IF NOT EXISTS receipt_photos (
    pallet_id BIGINT PRIMARY KEY REFERENCES pallets(id),
    load_id BIGINT NOT NULL REFERENCES loads(id),
    content_type VARCHAR(32) NOT NULL,
    data BLOB NOT NULL,
    created_by BIGINT,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP
);

-- One per completed receiving load: the totals of its lines and extras, and whether the vendor
-- was told.
CREATE TABLE IF NOT EXISTS receipt_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    load_id BIGINT NOT NULL UNIQUE REFERENCES loads(id),
    warehouse_id BIGINT NOT NULL,
    vendor_company_id BIGINT REFERENCES companies(id),
    lines BIGINT NOT NULL DEFAULT 0,
    -- Lines received as expected (within tolerance)
    lines_as_expected BIGINT NOT NULL DEFAULT 0,
    units_expected BIGINT NOT NULL DEFAULT 0,
    units_received BIGINT NOT NULL DEFAULT 0,
    units_damaged BIGINT NOT NULL DEFAULT 0,
    units_short BIGINT NOT NULL DEFAULT 0,
    units_over BIGINT NOT NULL DEFAULT 0,
    units_extra BIGINT NOT NULL DEFAULT 0,
    discrepancy BOOL NOT NULL DEFAULT false,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'SENT', 'ACKNOWLEDGED')),
    note VARCHAR(512),
    -- The email to the vendor: NONE (not wanted), PENDING (to send or retry), SENT, FAILED
    -- (gave up after the retries) or SKIPPED (no vendor, no address or no SMTP_URL)
    email_status VARCHAR(8) NOT NULL DEFAULT 'NONE' CHECK (email_status IN ('NONE', 'PENDING', 'SENT', 'FAILED', 'SKIPPED')),
    email_note VARCHAR(512),
    email_attempts BIGINT NOT NULL DEFAULT 0,
    next_email_at timestamp,
    sent_at timestamp,
    sent_to VARCHAR(256),
    acknowledged_by BIGINT,
    acknowledged_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT
);
CREATE INDEX IF NOT EXISTS receipt_reports_vendor_indx ON receipt_reports(vendor_company_id, created_at);
CREATE INDEX IF NOT EXISTS receipt_reports_email_indx ON receipt_reports(email_status, next_email_at);

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, n, v FROM (
    SELECT 'receipt_tolerance_pct' AS n, '0' AS v
    UNION ALL SELECT 'receipt_tolerance_units', '0'
    UNION ALL SELECT 'receipt_over_pct', '0'
    UNION ALL SELECT 'receipt_report_email', 'DISCREPANCY_ONLY'
) s
WHERE NOT EXISTS (SELECT 1 FROM settings x WHERE x.warehouse_id = 0 AND x.name = s.n);
