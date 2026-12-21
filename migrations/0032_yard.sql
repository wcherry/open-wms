-- Yard management (agent_docs/design.md §19.3, Group D's D3): the trailers on site, where they
-- are (a yard spot or a dock), whether they are loaded and how long they have waited, and the
-- jockey's moves as YARD_MOVE tasks.

-- Places in the yard to park a trailer. STAGING spots are near the doors, PARKING for longer
-- stays, DROP for trailers left by their drivers. Drawn on the floor map like storage spaces.
CREATE TABLE IF NOT EXISTS yard_spots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    name VARCHAR(32) NOT NULL,
    spot_type VARCHAR(8) NOT NULL DEFAULT 'PARKING' CHECK (spot_type IN ('PARKING', 'STAGING', 'DROP')),
    -- What the jockey scans to confirm a move here (the name when empty)
    scan_code VARCHAR(64),
    map_x INTEGER,
    map_y INTEGER,
    map_width INTEGER,
    map_height INTEGER,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS yard_spots_name_uindx ON yard_spots(warehouse_id, upper(name)) WHERE active;

-- A trailer (or container) on site, from the gate visit that brought it to the one that took it.
-- It is at a yard spot or a dock, never both; at neither when no spot was free.
CREATE TABLE IF NOT EXISTS yard_trailers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    trailer_number VARCHAR(64) NOT NULL,
    carrier_company_id BIGINT REFERENCES companies(id),
    carrier_name VARCHAR(256),
    seal_number VARCHAR(64),
    -- EMPTY, LOADED or PARTIAL
    state VARCHAR(8) NOT NULL DEFAULT 'EMPTY' CHECK (state IN ('EMPTY', 'LOADED', 'PARTIAL')),
    yard_spot_id BIGINT REFERENCES yard_spots(id),
    dock_id BIGINT REFERENCES docks(id),
    arrived_visit_id BIGINT REFERENCES container_details(id),
    -- The visit that takes it away: set when a check-in hooks it, kept when it leaves
    departed_visit_id BIGINT REFERENCES container_details(id),
    arrived_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
    -- When it last moved (arrived, or a yard move)
    moved_at timestamp DEFAULT CURRENT_TIMESTAMP,
    departed_at timestamp,
    note VARCHAR(512),
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_by BIGINT NOT NULL DEFAULT 0,
    CHECK (yard_spot_id IS NULL OR dock_id IS NULL)
);
CREATE UNIQUE INDEX IF NOT EXISTS yard_trailers_on_site_uindx ON yard_trailers(warehouse_id, upper(trailer_number)) WHERE departed_at IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS yard_trailers_spot_uindx ON yard_trailers(yard_spot_id) WHERE departed_at IS NULL AND yard_spot_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS yard_trailers_dock_uindx ON yard_trailers(dock_id) WHERE departed_at IS NULL AND dock_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS yard_trailers_arrived_indx ON yard_trailers(warehouse_id, arrived_at);

-- The loads on a trailer
CREATE TABLE IF NOT EXISTS yard_trailer_loads (
    trailer_id BIGINT NOT NULL REFERENCES yard_trailers(id),
    load_id BIGINT NOT NULL REFERENCES loads(id),
    PRIMARY KEY (trailer_id, load_id)
);
CREATE INDEX IF NOT EXISTS yard_trailer_loads_load_indx ON yard_trailer_loads(load_id);

-- A carrier's free time in the yard before detention
ALTER TABLE companies ADD COLUMN detention_free_hours INTEGER NOT NULL DEFAULT 2;

-- What the jockey scans at a dock (its name when empty)
ALTER TABLE docks ADD COLUMN scan_code VARCHAR(64);

-- YARD_MOVE tasks: the trailer, where it was and where it goes (a spot or a dock)
ALTER TABLE work_tasks ADD COLUMN trailer_id BIGINT REFERENCES yard_trailers(id);
ALTER TABLE work_tasks ADD COLUMN from_yard_spot_id BIGINT REFERENCES yard_spots(id);
ALTER TABLE work_tasks ADD COLUMN from_dock_id BIGINT REFERENCES docks(id);
ALTER TABLE work_tasks ADD COLUMN to_yard_spot_id BIGINT REFERENCES yard_spots(id);
ALTER TABLE work_tasks ADD COLUMN to_dock_id BIGINT REFERENCES docks(id);
CREATE INDEX IF NOT EXISTS work_tasks_trailer_indx ON work_tasks(trailer_id) WHERE trailer_id IS NOT NULL;
