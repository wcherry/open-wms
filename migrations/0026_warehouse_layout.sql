-- Visual warehouse layout (agent_docs/design.md §25): versioned plans drawn in real units, and
-- storage locations generated from their racks, shelf units, floor blocks and lanes.
--
-- A warehouse has at most one DRAFT and one PUBLISHED version; older published versions are
-- ARCHIVED. All sizes and positions are integer millimetres; `units` is only how they are shown.
CREATE TABLE IF NOT EXISTS layout_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    version INTEGER NOT NULL,
    status VARCHAR(10) NOT NULL CHECK (status IN ('DRAFT', 'PUBLISHED', 'ARCHIVED')),
    units VARCHAR(2) NOT NULL DEFAULT 'FT' CHECK (units IN ('FT', 'M')),
    floor_width INTEGER NOT NULL CHECK (floor_width > 0),
    floor_depth INTEGER NOT NULL CHECK (floor_depth > 0),
    clear_height INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    -- the version a draft was copied from
    based_on BIGINT REFERENCES layout_versions(id),
    -- bumped by every draft save, so two editors can't overwrite each other
    revision INTEGER NOT NULL DEFAULT 0,
    published_by BIGINT,
    published_at timestamp,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX IF NOT EXISTS layout_versions_number_uindx ON layout_versions(warehouse_id, version);
CREATE UNIQUE INDEX IF NOT EXISTS layout_versions_draft_uindx ON layout_versions(warehouse_id) WHERE status = 'DRAFT';
CREATE UNIQUE INDEX IF NOT EXISTS layout_versions_published_uindx ON layout_versions(warehouse_id) WHERE status = 'PUBLISHED';

-- The objects of a version. `object_key` stays the same when a version is copied into a draft,
-- so a rack's generated locations keep their rows across versions. (x, y) is the top-left of
-- the object's footprint on the floor; `width` and `depth` are its own size before rotation.
CREATE TABLE IF NOT EXISTS layout_objects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    version_id BIGINT NOT NULL REFERENCES layout_versions(id) ON DELETE CASCADE,
    object_key VARCHAR(64) NOT NULL,
    kind VARCHAR(16) NOT NULL,
    name VARCHAR(128) NOT NULL DEFAULT '',
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    rotation INTEGER NOT NULL DEFAULT 0 CHECK (rotation IN (0, 90, 180, 270)),
    width INTEGER NOT NULL,
    depth INTEGER NOT NULL,
    height INTEGER NOT NULL DEFAULT 0,
    region VARCHAR(64),
    -- the kind's settings as JSON: bays, levels, naming templates, aisle direction, links
    props TEXT NOT NULL DEFAULT '{}'
);
CREATE UNIQUE INDEX IF NOT EXISTS layout_objects_key_uindx ON layout_objects(version_id, object_key);

-- Objects an admin saved as their own shape templates ("our standard 20-bay pallet run").
CREATE TABLE IF NOT EXISTS layout_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id BIGINT NOT NULL REFERENCES warehouses(id),
    name VARCHAR(64) NOT NULL,
    kind VARCHAR(16) NOT NULL,
    width INTEGER NOT NULL,
    depth INTEGER NOT NULL,
    height INTEGER NOT NULL DEFAULT 0,
    props TEXT NOT NULL DEFAULT '{}',
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX IF NOT EXISTS layout_templates_name_uindx ON layout_templates(warehouse_id, name) WHERE active;

-- A generated location remembers the slot it was made from: its object, bay, level and
-- position. That is its identity, so renaming or moving a rack keeps the same row and stock.
-- Lanes and quarantine areas generate one location, at bay, level and position 0.
ALTER TABLE storage_space ADD COLUMN layout_object_key VARCHAR(64);
ALTER TABLE storage_space ADD COLUMN bay INTEGER;
ALTER TABLE storage_space ADD COLUMN level INTEGER;
ALTER TABLE storage_space ADD COLUMN position INTEGER;
-- the slot's centre and the point on the aisle it is reached from, in floor millimetres
ALTER TABLE storage_space ADD COLUMN pos_x INTEGER;
ALTER TABLE storage_space ADD COLUMN pos_y INTEGER;
ALTER TABLE storage_space ADD COLUMN pos_z INTEGER;
ALTER TABLE storage_space ADD COLUMN access_x INTEGER;
ALTER TABLE storage_space ADD COLUMN access_y INTEGER;
-- what `capacity` counts: PALLET (rack runs, floor blocks, lanes) or CASE (shelf bins); Group B's D2
ALTER TABLE storage_space ADD COLUMN capacity_type VARCHAR(8);
CREATE UNIQUE INDEX IF NOT EXISTS storage_space_slot_uindx
    ON storage_space(warehouse_id, layout_object_key, bay, level, position) WHERE layout_object_key IS NOT NULL;

ALTER TABLE docks ADD COLUMN layout_object_key VARCHAR(64);

-- `warehouse_layouts` is retired: each warehouse's floor size and map positions are moved into a
-- PUBLISHED version 1 at startup (src/layout/migrate.rs), after any demo data has loaded. The
-- table stays so older demo data still applies; nothing reads it afterwards.

INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'layout_units', 'FT'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'layout_units');
INSERT INTO settings (warehouse_id, name, value)
SELECT 0, 'layout_min_aisle_width', '1800'
WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'layout_min_aisle_width');
