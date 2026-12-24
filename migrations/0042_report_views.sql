-- Group H step H2: saved views of registered reports and scheduled reports by email
-- (agent_docs/design.md §22.2). Reports themselves are registered in code (src/reports/registry.rs).

-- A report with chosen parameters, columns and sorting (decision D3), private to its owner or
-- shared with the tenant. A shared view runs only for people with the report's permission.
CREATE TABLE IF NOT EXISTS report_views (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    report_id VARCHAR(40) NOT NULL,
    name VARCHAR(128) NOT NULL,
    -- JSON object of parameter values
    params TEXT NOT NULL DEFAULT '{}',
    -- JSON array of column keys, in order (empty = every column)
    columns TEXT NOT NULL DEFAULT '[]',
    sort_column VARCHAR(64),
    sort_desc BOOL NOT NULL DEFAULT false,
    owner_id BIGINT NOT NULL REFERENCES users(id),
    shared BOOL NOT NULL DEFAULT false,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    active BOOL NOT NULL DEFAULT true
);

-- A saved view sent by email on a schedule, to users of the tenant (decision D4). The time is
-- wall clock in the warehouse's time zone; `next_run_at` is when that is in UTC.
CREATE TABLE IF NOT EXISTS report_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    view_id BIGINT NOT NULL REFERENCES report_views(id),
    format VARCHAR(4) NOT NULL DEFAULT 'CSV' CHECK (format IN ('CSV', 'XLSX')),
    frequency VARCHAR(8) NOT NULL CHECK (frequency IN ('DAILY', 'WEEKLY', 'MONTHLY')),
    -- WEEKLY: 1 = Monday … 7 = Sunday
    weekday INTEGER CHECK (weekday IS NULL OR weekday BETWEEN 1 AND 7),
    -- MONTHLY: 1–28
    month_day INTEGER CHECK (month_day IS NULL OR month_day BETWEEN 1 AND 28),
    -- HH:MM
    run_time VARCHAR(5) NOT NULL DEFAULT '07:00',
    -- Whose time zone (0 = the global one)
    warehouse_id BIGINT NOT NULL DEFAULT 0,
    -- JSON array of user ids
    recipients TEXT NOT NULL DEFAULT '[]',
    owner_id BIGINT NOT NULL REFERENCES users(id),
    active BOOL NOT NULL DEFAULT true,
    next_run_at timestamp,
    -- A failed run is tried once more at this time
    retry_at timestamp,
    last_run_at timestamp,
    last_status VARCHAR(8),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_report_schedules_due ON report_schedules (active, next_run_at);

-- Each run of a schedule.
CREATE TABLE IF NOT EXISTS report_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    schedule_id BIGINT NOT NULL REFERENCES report_schedules(id),
    ran_at timestamp DEFAULT CURRENT_TIMESTAMP,
    -- 1, or 2 for the retry
    attempt INTEGER NOT NULL DEFAULT 1,
    rows_count BIGINT NOT NULL DEFAULT 0,
    -- JSON arrays of user ids
    sent_to TEXT NOT NULL DEFAULT '[]',
    skipped TEXT NOT NULL DEFAULT '[]',
    status VARCHAR(8) NOT NULL CHECK (status IN ('SENT', 'PARTIAL', 'FAILED', 'EMPTY')),
    error VARCHAR(1024)
);

-- A report too large to attach: downloaded once by a recipient, within 7 days.
CREATE TABLE IF NOT EXISTS report_downloads (
    token VARCHAR(64) PRIMARY KEY,
    run_id BIGINT NOT NULL REFERENCES report_runs(id),
    file_name VARCHAR(128) NOT NULL,
    content_type VARCHAR(128) NOT NULL,
    data BLOB NOT NULL,
    expires_at timestamp NOT NULL,
    downloaded_at timestamp,
    downloaded_by BIGINT
);

-- Bigger attachments are sent as a download link.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'report_attachment_max_mb', '10'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'report_attachment_max_mb');
