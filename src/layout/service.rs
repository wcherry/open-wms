//! Layout versions in the database: drafts, saves, the check with its location diff, and
//! publishing, which creates, updates and retires the generated locations in one transaction.

use std::collections::{HashMap, HashSet};

use sqlx::{query, query_as, query_scalar, SqliteConnection, SqlitePool};

use super::check::{self, Context};
use super::generate::Slot;
use super::model::*;
use crate::common::{AppState, FlowError, FlowResult};

const VERSION_COLUMNS: &str = "id, warehouse_id, version, status, units, floor_width, floor_depth, clear_height, note, based_on, revision,
    published_by, published_at, created_at, created_by, updated_at";

/// New warehouses start with a 100 ft × 60 ft floor.
pub const DEFAULT_FLOOR: (i64, i64) = (30_480, 18_288);

pub async fn require_warehouse(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<()> {
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
        .bind(warehouse_id)
        .fetch_one(pool)
        .await?;
    if exists { Ok(()) } else { Err(FlowError::NotFound(format!("Warehouse {warehouse_id}"))) }
}

pub async fn find_versions(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<Vec<LayoutVersion>> {
    require_warehouse(warehouse_id, pool).await?;
    Ok(query_as(sqlx::AssertSqlSafe(format!("SELECT {VERSION_COLUMNS} FROM layout_versions WHERE warehouse_id = ? ORDER BY version DESC")))
        .bind(warehouse_id)
        .fetch_all(pool)
        .await?)
}

pub async fn find_version(id: i64, conn: &mut SqliteConnection) -> FlowResult<LayoutVersion> {
    let version: Option<LayoutVersion> = query_as(sqlx::AssertSqlSafe(format!("SELECT {VERSION_COLUMNS} FROM layout_versions WHERE id = ?")))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    version.ok_or_else(|| FlowError::NotFound(format!("Layout {id}")))
}

/// The warehouse's published version, if it has one.
pub async fn find_published(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<Option<LayoutVersion>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!("SELECT {VERSION_COLUMNS} FROM layout_versions WHERE warehouse_id = ? AND status = 'PUBLISHED'")))
        .bind(warehouse_id)
        .fetch_optional(pool)
        .await?)
}

#[derive(sqlx::FromRow)]
struct ObjectRow {
    object_key: String,
    kind: String,
    name: String,
    x: i64,
    y: i64,
    rotation: i64,
    width: i64,
    depth: i64,
    height: i64,
    region: Option<String>,
    props: String,
}

pub async fn find_objects(version_id: i64, conn: &mut SqliteConnection) -> FlowResult<Vec<LayoutObject>> {
    let rows: Vec<ObjectRow> = query_as(
        "SELECT object_key, kind, name, x, y, rotation, width, depth, height, region, props FROM layout_objects WHERE version_id = ? ORDER BY id",
    )
    .bind(version_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| LayoutObject {
            object_key: r.object_key,
            kind: r.kind,
            name: r.name,
            x: r.x,
            y: r.y,
            rotation: r.rotation,
            width: r.width,
            depth: r.depth,
            height: r.height,
            region: r.region,
            props: serde_json::from_str(&r.props).unwrap_or_else(|_| serde_json::json!({})),
        })
        .collect())
}

pub async fn find_detail(id: i64, pool: &SqlitePool) -> FlowResult<LayoutDetail> {
    let mut conn = pool.acquire().await?;
    let version = find_version(id, &mut conn).await?;
    let objects = find_objects(id, &mut conn).await?;
    Ok(LayoutDetail { version, objects })
}

async fn insert_objects(version_id: i64, objects: &[LayoutObject], conn: &mut SqliteConnection) -> FlowResult<()> {
    for o in objects {
        query("INSERT INTO layout_objects (version_id, object_key, kind, name, x, y, rotation, width, depth, height, region, props)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(version_id)
            .bind(&o.object_key)
            .bind(&o.kind)
            .bind(o.name.trim())
            .bind(o.x)
            .bind(o.y)
            .bind(o.rotation)
            .bind(o.width)
            .bind(o.depth)
            .bind(o.height)
            .bind(o.region.as_deref().map(str::trim).filter(|r| !r.is_empty()))
            .bind(o.props.to_string())
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn next_version_number(warehouse_id: i64, conn: &mut SqliteConnection) -> FlowResult<i64> {
    Ok(query_scalar("SELECT COALESCE(MAX(version), 0) + 1 FROM layout_versions WHERE warehouse_id = ?")
        .bind(warehouse_id)
        .fetch_one(&mut *conn)
        .await?)
}

async fn insert_version(
    warehouse_id: i64,
    status: &str,
    units: &str,
    floor: (i64, i64, i64),
    note: Option<&str>,
    based_on: Option<i64>,
    user_id: i64,
    conn: &mut SqliteConnection,
) -> FlowResult<i64> {
    let number = next_version_number(warehouse_id, conn).await?;
    let published = status == PUBLISHED;
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO layout_versions (warehouse_id, version, status, units, floor_width, floor_depth, clear_height, note, based_on,
            published_by, published_at, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, CASE WHEN ? THEN CURRENT_TIMESTAMP END, ?, ?) RETURNING id",
    )
    .bind(warehouse_id)
    .bind(number)
    .bind(status)
    .bind(units)
    .bind(floor.0)
    .bind(floor.1)
    .bind(floor.2)
    .bind(note)
    .bind(based_on)
    .bind(published.then_some(user_id))
    .bind(published)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    )
}

fn check_units(units: &str) -> FlowResult<()> {
    if units == "FT" || units == "M" { Ok(()) } else { Err(FlowError::Invalid("Units must be FT or M".to_string())) }
}

async fn require_no_draft(warehouse_id: i64, conn: &mut SqliteConnection) -> FlowResult<()> {
    let draft: Option<i64> = query_scalar("SELECT id FROM layout_versions WHERE warehouse_id = ? AND status = 'DRAFT'")
        .bind(warehouse_id)
        .fetch_optional(&mut *conn)
        .await?;
    match draft {
        Some(id) => Err(FlowError::Conflict(format!("The warehouse already has a draft (layout {id}): open it, or discard it first"))),
        None => Ok(()),
    }
}

/// Opens the warehouse's draft: a copy of the version named, or of the published one, or an
/// empty floor when there is none.
pub async fn create_draft(warehouse_id: i64, from: Option<i64>, app: &AppState, user_id: i64) -> FlowResult<LayoutDetail> {
    require_warehouse(warehouse_id, &app.pool).await?;
    let mut tx = crate::db::begin_write(&app.pool).await?;
    require_no_draft(warehouse_id, &mut tx).await?;
    let source = match from {
        Some(id) => {
            let v = find_version(id, &mut tx).await?;
            if v.warehouse_id != warehouse_id {
                return Err(FlowError::Invalid(format!("Layout {id} belongs to another warehouse")));
            }
            Some(v)
        }
        None => query_as(sqlx::AssertSqlSafe(format!("SELECT {VERSION_COLUMNS} FROM layout_versions WHERE warehouse_id = ? AND status = 'PUBLISHED'")))
            .bind(warehouse_id)
            .fetch_optional(&mut *tx)
            .await?,
    };
    let id = match &source {
        Some(v) => {
            let id = insert_version(warehouse_id, DRAFT, &v.units, (v.floor_width, v.floor_depth, v.clear_height), None, Some(v.id), user_id, &mut tx).await?;
            let objects = find_objects(v.id, &mut tx).await?;
            insert_objects(id, &objects, &mut tx).await?;
            id
        }
        None => {
            let units = app.get_setting_as_string_or_default(warehouse_id, "layout_units", "FT");
            let units = if units == "M" { "M" } else { "FT" };
            insert_version(warehouse_id, DRAFT, units, (DEFAULT_FLOOR.0, DEFAULT_FLOOR.1, 0), None, None, user_id, &mut tx).await?
        }
    };
    tx.commit().await?;
    find_detail(id, &app.pool).await
}

fn validate_objects(objects: &[LayoutObject]) -> FlowResult<()> {
    if objects.len() > check::MAX_OBJECTS {
        return Err(FlowError::Invalid(format!("A layout may have at most {} objects", check::MAX_OBJECTS)));
    }
    let mut keys = HashSet::new();
    for o in objects {
        if o.object_key.trim().is_empty() || o.object_key.len() > 64 {
            return Err(FlowError::Invalid("Every object needs a key of 1 to 64 characters".to_string()));
        }
        if !keys.insert(o.object_key.as_str()) {
            return Err(FlowError::Invalid(format!("Two objects have the key {}", o.object_key)));
        }
        if Kind::parse(&o.kind).is_none() {
            return Err(FlowError::Invalid(format!("Unknown kind {}", o.kind)));
        }
        if ![0, 90, 180, 270].contains(&o.rotation) {
            return Err(FlowError::Invalid(format!("{}: rotation must be 0, 90, 180 or 270", display_name(o))));
        }
        if !o.props.is_object() {
            return Err(FlowError::Invalid(format!("{}: props must be an object", display_name(o))));
        }
        if o.name.len() > 128 {
            return Err(FlowError::Invalid("Object names are at most 128 characters".to_string()));
        }
    }
    Ok(())
}

/// Saves a draft's floor and objects in one call. A save from an older revision is refused, so
/// two editors can't overwrite each other.
pub async fn save_draft(id: i64, dto: &DraftDto, pool: &SqlitePool, user_id: i64) -> FlowResult<LayoutDetail> {
    check_units(&dto.units)?;
    if dto.floor_width <= 0 || dto.floor_depth <= 0 || dto.clear_height < 0 {
        return Err(FlowError::Invalid("The floor needs a width and depth above 0".to_string()));
    }
    validate_objects(&dto.objects)?;
    let mut tx = crate::db::begin_write(&pool).await?;
    let version = find_version(id, &mut tx).await?;
    if version.status != DRAFT {
        return Err(FlowError::Conflict(format!("Layout {id} is {}; only a draft can be changed", version.status.to_lowercase())));
    }
    if version.revision != dto.revision {
        return Err(FlowError::Conflict("Someone else saved this draft since you opened it: reload it to see their changes".to_string()));
    }
    query("UPDATE layout_versions SET units = ?, floor_width = ?, floor_depth = ?, clear_height = ?, note = ?, revision = revision + 1,
        updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(&dto.units)
        .bind(dto.floor_width)
        .bind(dto.floor_depth)
        .bind(dto.clear_height)
        .bind(dto.note.as_deref().map(str::trim).filter(|n| !n.is_empty()))
        .bind(user_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    query("DELETE FROM layout_objects WHERE version_id = ?").bind(id).execute(&mut *tx).await?;
    insert_objects(id, &dto.objects, &mut tx).await?;
    tx.commit().await?;
    find_detail(id, pool).await
}

pub async fn discard_draft(id: i64, pool: &SqlitePool) -> FlowResult<()> {
    let mut tx = crate::db::begin_write(&pool).await?;
    let version = find_version(id, &mut tx).await?;
    if version.status != DRAFT {
        return Err(FlowError::Conflict(format!("Layout {id} is {}; only a draft can be discarded", version.status.to_lowercase())));
    }
    query("DELETE FROM layout_objects WHERE version_id = ?").bind(id).execute(&mut *tx).await?;
    query("DELETE FROM layout_versions WHERE id = ?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// A location made from a layout, as stored.
#[derive(Debug, sqlx::FromRow)]
struct GeneratedRow {
    id: i64,
    name: String,
    scan_code: String,
    storage_region: Option<String>,
    space_type: Option<String>,
    capacity: i64,
    capacity_type: Option<String>,
    shelf_width: Option<f64>,
    shelf_depth: Option<f64>,
    shelf_height: Option<f64>,
    temperature: Option<f64>,
    pos_x: Option<i64>,
    pos_y: Option<i64>,
    pos_z: Option<i64>,
    access_x: Option<i64>,
    access_y: Option<i64>,
    map_x: Option<i64>,
    map_y: Option<i64>,
    map_width: Option<i64>,
    map_height: Option<i64>,
    layout_object_key: String,
    bay: i64,
    level: i64,
    position: i64,
    active: bool,
}

type SlotId = (String, i64, i64, i64);

fn slot_id(slot: &Slot) -> SlotId {
    (slot.object_key.clone(), slot.bay, slot.level, slot.position)
}

async fn generated_rows(warehouse_id: i64, conn: &mut SqliteConnection) -> FlowResult<Vec<GeneratedRow>> {
    Ok(query_as(
        "SELECT id, name, scan_code, storage_region, space_type, capacity, capacity_type,
            CAST(shelf_width AS REAL) AS shelf_width, CAST(shelf_depth AS REAL) AS shelf_depth, CAST(shelf_height AS REAL) AS shelf_height,
            CAST(temperture AS REAL) AS temperature, pos_x, pos_y, pos_z, access_x, access_y, map_x, map_y, map_width, map_height,
            layout_object_key, bay, level, position, active
         FROM storage_space WHERE warehouse_id = ? AND layout_object_key IS NOT NULL",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?)
}

fn changed_fields(row: &GeneratedRow, slot: &Slot) -> Vec<String> {
    let mut fields = Vec::new();
    let near = |a: Option<f64>, b: f32| a.is_some_and(|a| (a - b as f64).abs() < 0.01);
    if row.name != slot.name {
        fields.push("name");
    }
    if row.scan_code != slot.scan_code {
        fields.push("scanCode");
    }
    if row.storage_region != slot.region {
        fields.push("region");
    }
    if row.space_type.as_deref() != Some(slot.space_type) {
        fields.push("spaceType");
    }
    if row.capacity != slot.capacity || row.capacity_type.as_deref() != Some(slot.capacity_type) {
        fields.push("capacity");
    }
    if !near(row.shelf_width, slot.shelf_width) || !near(row.shelf_depth, slot.shelf_depth) || !near(row.shelf_height, slot.shelf_height) {
        fields.push("size");
    }
    if row.temperature != slot.temperature {
        fields.push("temperature");
    }
    let place = (row.pos_x, row.pos_y, row.pos_z, row.access_x, row.access_y, row.map_x, row.map_y, row.map_width, row.map_height);
    let want = (
        Some(slot.pos_x), Some(slot.pos_y), Some(slot.pos_z), Some(slot.access_x), Some(slot.access_y),
        Some(slot.map.x), Some(slot.map.y), Some(slot.map.w), Some(slot.map.h),
    );
    if place != want {
        fields.push("position");
    }
    fields.into_iter().map(String::from).collect()
}

/// Why each location is in use: stock, open tasks, active holds, pending counts, pick faces and
/// open kit work orders. A location with none of these can be retired.
pub async fn in_use(ids: &[i64], conn: &mut SqliteConnection) -> FlowResult<HashMap<i64, Vec<String>>> {
    let mut found: HashMap<i64, Vec<String>> = HashMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    let list = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string());
    let checks: [(&str, &str, &str); 6] = [
        ("SELECT storage_id, COUNT(*) FROM lots WHERE active AND status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')
            AND storage_id IN (SELECT value FROM json_each(?)) GROUP BY storage_id", "lot", "lots"),
        ("SELECT s, COUNT(*) FROM (SELECT from_storage_id AS s FROM work_tasks WHERE status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')
            UNION ALL SELECT to_storage_id FROM work_tasks WHERE status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS'))
            WHERE s IN (SELECT value FROM json_each(?)) GROUP BY s", "open task", "open tasks"),
        ("SELECT scope_id, COUNT(*) FROM inventory_holds WHERE status = 'ACTIVE' AND scope_type = 'LOCATION'
            AND scope_id IN (SELECT value FROM json_each(?)) GROUP BY scope_id", "active hold", "active holds"),
        ("SELECT storage_id, COUNT(*) FROM cycle_counts WHERE status = 'PENDING'
            AND storage_id IN (SELECT value FROM json_each(?)) GROUP BY storage_id", "pending count", "pending counts"),
        ("SELECT storage_id, COUNT(*) FROM pick_faces WHERE active
            AND storage_id IN (SELECT value FROM json_each(?)) GROUP BY storage_id", "pick face", "pick faces"),
        ("SELECT assembly_storage_id, COUNT(*) FROM kit_work_orders WHERE status NOT IN ('DONE', 'CANCELLED')
            AND assembly_storage_id IN (SELECT value FROM json_each(?)) GROUP BY assembly_storage_id", "open kit work order", "open kit work orders"),
    ];
    for (sql, one, many) in checks {
        let rows: Vec<(i64, i64)> = query_as(sqlx::AssertSqlSafe(sql)).bind(&list).fetch_all(&mut *conn).await?;
        for (id, n) in rows {
            found.entry(id).or_default().push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    Ok(found)
}

/// What the rest of the warehouse looks like to the check.
async fn context(version: &LayoutVersion, app: &AppState, conn: &mut SqliteConnection) -> FlowResult<Context> {
    let warehouse_id = version.warehouse_id;
    let docks: Vec<(i64, String)> = query_as("SELECT id, name FROM docks WHERE warehouse_id = ? AND active")
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?;
    let hand_made: Vec<(i64, String, String)> =
        query_as("SELECT id, name, scan_code FROM storage_space WHERE warehouse_id = ? AND active AND layout_object_key IS NULL")
            .bind(warehouse_id)
            .fetch_all(&mut *conn)
            .await?;
    Ok(Context {
        floor_width: version.floor_width,
        floor_depth: version.floor_depth,
        min_aisle_width: app.get_setting_as_i64_or_default(warehouse_id, "layout_min_aisle_width", 1800),
        docks: docks.into_iter().collect(),
        other_names: hand_made.iter().map(|(_, n, _)| n.trim().to_lowercase()).collect(),
        other_scan_codes: hand_made.iter().map(|(_, _, s)| s.trim().to_lowercase()).collect(),
        spaces: hand_made.into_iter().map(|(id, n, _)| (id, n)).collect(),
    })
}

struct Plan {
    problems: Vec<Problem>,
    slots: Vec<Slot>,
    diff: LocationDiff,
    rows: HashMap<SlotId, GeneratedRow>,
}

async fn plan(version: &LayoutVersion, objects: &[LayoutObject], app: &AppState, conn: &mut SqliteConnection) -> FlowResult<Plan> {
    let ctx = context(version, app, conn).await?;
    let (problems, slots) = check::check(objects, &ctx);
    let rows: HashMap<SlotId, GeneratedRow> = generated_rows(version.warehouse_id, conn)
        .await?
        .into_iter()
        .map(|r| ((r.layout_object_key.clone(), r.bay, r.level, r.position), r))
        .collect();
    let mut diff = LocationDiff::default();
    let wanted: HashSet<SlotId> = slots.iter().map(slot_id).collect();
    for slot in &slots {
        match rows.get(&slot_id(slot)) {
            Some(row) if row.active => {
                let fields = changed_fields(row, slot);
                if fields.is_empty() {
                    diff.unchanged += 1;
                } else {
                    diff.changed.push(DiffChanged { id: row.id, name: slot.name.clone(), fields });
                }
            }
            found => diff.added.push(DiffAdded {
                id: found.map(|r| r.id),
                name: slot.name.clone(),
                scan_code: slot.scan_code.clone(),
                object_key: slot.object_key.clone(),
                bay: slot.bay,
                level: slot.level,
                position: slot.position,
            }),
        }
    }
    let removed: Vec<&GeneratedRow> = rows.iter().filter(|(k, r)| r.active && !wanted.contains(*k)).map(|(_, r)| r).collect();
    let ids: Vec<i64> = removed.iter().map(|r| r.id).collect();
    let mut uses = in_use(&ids, conn).await?;
    diff.removed = removed
        .into_iter()
        .map(|r| DiffRemoved { id: r.id, name: r.name.clone(), in_use: uses.remove(&r.id).unwrap_or_default() })
        .collect();
    diff.removed.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Plan { problems, slots, diff, rows })
}

fn can_publish(problems: &[Problem], diff: &LocationDiff) -> bool {
    !problems.iter().any(Problem::is_error) && diff.removed.iter().all(|r| r.in_use.is_empty())
}

/// Problems and the location diff, changing nothing. Works on any version: for a published one
/// the diff shows what differs from the locations as they are now.
pub async fn check_version(id: i64, app: &AppState) -> FlowResult<LayoutCheck> {
    let mut conn = app.pool.acquire().await?;
    let version = find_version(id, &mut conn).await?;
    let objects = find_objects(id, &mut conn).await?;
    let plan = plan(&version, &objects, app, &mut conn).await?;
    let can_publish = version.status == DRAFT && can_publish(&plan.problems, &plan.diff);
    Ok(LayoutCheck { problems: plan.problems, diff: plan.diff, can_publish })
}

/// Publishes a draft: creates, updates and retires its locations, places linked docks and
/// hand-made locations, archives the old version. Refused with the problems (400) or the
/// locations still in use (409); nothing changes then.
pub async fn publish(id: i64, app: &AppState, user_id: i64) -> FlowResult<PublishResult> {
    let mut tx = crate::db::begin_write(&app.pool).await?;
    let version = find_version(id, &mut tx).await?;
    if version.status != DRAFT {
        return Err(FlowError::Conflict(format!("Layout {id} is {}; only a draft can be published", version.status.to_lowercase())));
    }
    let objects = find_objects(id, &mut tx).await?;
    let plan = plan(&version, &objects, app, &mut tx).await?;
    let errors: Vec<&Problem> = plan.problems.iter().filter(|p| p.is_error()).collect();
    if let Some(first) = errors.first() {
        return Err(FlowError::Invalid(format!(
            "The layout has {} problem{}, such as: {}. Check it to see them all.",
            errors.len(),
            if errors.len() == 1 { "" } else { "s" },
            first.message
        )));
    }
    let blocked: Vec<String> = plan
        .diff
        .removed
        .iter()
        .filter(|r| !r.in_use.is_empty())
        .take(10)
        .map(|r| format!("{} ({})", r.name, r.in_use.join(", ")))
        .collect();
    if !blocked.is_empty() {
        let total = plan.diff.removed.iter().filter(|r| !r.in_use.is_empty()).count();
        return Err(FlowError::Conflict(format!(
            "{total} location{} to be removed {} still in use: {}",
            if total == 1 { "" } else { "s" },
            if total == 1 { "is" } else { "are" },
            blocked.join("; ")
        )));
    }

    let warehouse_id = version.warehouse_id;
    // Retire first, so a slot's old name is free for another.
    for removed in &plan.diff.removed {
        query("UPDATE storage_space SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user_id)
            .bind(removed.id)
            .execute(&mut *tx)
            .await?;
    }
    let mut added = 0;
    let mut changed = 0;
    for slot in &plan.slots {
        match plan.rows.get(&slot_id(slot)) {
            Some(row) => {
                if !row.active || !changed_fields(row, slot).is_empty() {
                    update_slot(row.id, slot, user_id, &mut tx).await?;
                    if row.active { changed += 1 } else { added += 1 }
                }
            }
            None => {
                insert_slot(warehouse_id, slot, user_id, &mut tx).await?;
                added += 1;
            }
        }
    }
    place_links(warehouse_id, &objects, user_id, &mut tx).await?;
    let walk_order = fill_walk_order(warehouse_id, &objects, user_id, &mut tx).await?;

    query("UPDATE layout_versions SET status = 'ARCHIVED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE warehouse_id = ? AND status = 'PUBLISHED'")
        .bind(user_id)
        .bind(warehouse_id)
        .execute(&mut *tx)
        .await?;
    query("UPDATE layout_versions SET status = 'PUBLISHED', published_by = ?, published_at = CURRENT_TIMESTAMP, updated_by = ?,
        updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(user_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let version = find_version(id, &mut tx).await?;
    tx.commit().await?;
    crate::integrations::emit(
        app,
        crate::integrations::event::LAYOUT_PUBLISHED,
        serde_json::json!({
            "warehouseId": warehouse_id,
            "layoutId": id,
            "version": version.version,
            "added": plan.diff.added,
            "changed": plan.diff.changed,
            "removed": plan.diff.removed.iter().map(|r| serde_json::json!({"id": r.id, "name": r.name})).collect::<Vec<_>>(),
        }),
    );
    Ok(PublishResult { version, added, changed, removed: plan.diff.removed.len() as i64, walk_order })
}

async fn insert_slot(warehouse_id: i64, s: &Slot, user_id: i64, conn: &mut SqliteConnection) -> FlowResult<()> {
    query(
        "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth,
            temperture, capacity, capacity_type, map_x, map_y, map_width, map_height, layout_object_key, bay, level, position,
            pos_x, pos_y, pos_z, access_x, access_y, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&s.name)
    .bind(&s.region)
    .bind(s.space_type)
    .bind(&s.scan_code)
    .bind(warehouse_id)
    .bind(s.shelf_width)
    .bind(s.shelf_height)
    .bind(s.shelf_depth)
    .bind(s.temperature)
    .bind(s.capacity)
    .bind(s.capacity_type)
    .bind(s.map.x)
    .bind(s.map.y)
    .bind(s.map.w)
    .bind(s.map.h)
    .bind(&s.object_key)
    .bind(s.bay)
    .bind(s.level)
    .bind(s.position)
    .bind(s.pos_x)
    .bind(s.pos_y)
    .bind(s.pos_z)
    .bind(s.access_x)
    .bind(s.access_y)
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn update_slot(id: i64, s: &Slot, user_id: i64, conn: &mut SqliteConnection) -> FlowResult<()> {
    query(
        "UPDATE storage_space SET name = ?, storage_region = ?, space_type = ?, scan_code = ?, shelf_width = ?, shelf_height = ?,
            shelf_depth = ?, temperture = ?, capacity = ?, capacity_type = ?, map_x = ?, map_y = ?, map_width = ?, map_height = ?,
            pos_x = ?, pos_y = ?, pos_z = ?, access_x = ?, access_y = ?, active = true, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(&s.name)
    .bind(&s.region)
    .bind(s.space_type)
    .bind(&s.scan_code)
    .bind(s.shelf_width)
    .bind(s.shelf_height)
    .bind(s.shelf_depth)
    .bind(s.temperature)
    .bind(s.capacity)
    .bind(s.capacity_type)
    .bind(s.map.x)
    .bind(s.map.y)
    .bind(s.map.w)
    .bind(s.map.h)
    .bind(s.pos_x)
    .bind(s.pos_y)
    .bind(s.pos_z)
    .bind(s.access_x)
    .bind(s.access_y)
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Gives the locations on the plan their walk order: the serpentine through the aisles fills
/// `pick_sequence`. Without aisles the walk order is left as it was.
async fn fill_walk_order(warehouse_id: i64, objects: &[LayoutObject], user_id: i64, conn: &mut SqliteConnection) -> FlowResult<i64> {
    let placed: Vec<i64> = objects
        .iter()
        .filter(|o| Kind::parse(&o.kind) == Some(Kind::Space))
        .filter_map(|o| Props::of(o).ok().and_then(|p| p.storage_id))
        .collect();
    let rows: Vec<(i64, String, i64, i64, i64)> = query_as(
        "SELECT id, name, COALESCE(level, 0), COALESCE(access_x, pos_x), COALESCE(access_y, pos_y) FROM storage_space
         WHERE warehouse_id = ? AND active AND pos_x IS NOT NULL AND pos_y IS NOT NULL
           AND (layout_object_key IS NOT NULL OR id IN (SELECT value FROM json_each(?)))",
    )
    .bind(warehouse_id)
    .bind(serde_json::to_string(&placed).unwrap_or_else(|_| "[]".to_string()))
    .fetch_all(&mut *conn)
    .await?;
    let places: Vec<super::paths::Place> =
        rows.into_iter().map(|(id, name, level, x, y)| super::paths::Place { id, name, level, at: (x as f64, y as f64) }).collect();
    let order = super::paths::serpentine(objects, &places);
    for (i, id) in order.iter().enumerate() {
        query("UPDATE storage_space SET pick_sequence = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(i as i64 + 1).bind(user_id).bind(id).execute(&mut *conn).await?;
    }
    Ok(order.len() as i64)
}

/// Docks and hand-made locations placed on the plan take its position (in inches for the old
/// map); docks no longer on it come off the map.
async fn place_links(warehouse_id: i64, objects: &[LayoutObject], user_id: i64, conn: &mut SqliteConnection) -> FlowResult<()> {
    let mut docks_placed = Vec::new();
    for object in objects {
        let Ok(props) = Props::of(object) else { continue };
        let r = super::generate::footprint(object);
        let map = (mm_to_inches(r.x), mm_to_inches(r.y), mm_to_inches(r.w).max(1), mm_to_inches(r.h).max(1));
        match Kind::parse(&object.kind) {
            Some(Kind::DockDoor) => {
                if let Some(dock_id) = props.dock_id {
                    query("UPDATE docks SET map_x = ?, map_y = ?, map_width = ?, map_height = ?, layout_object_key = ?, updated_by = ?,
                        updated_at = CURRENT_TIMESTAMP WHERE id = ? AND warehouse_id = ?")
                        .bind(map.0)
                        .bind(map.1)
                        .bind(map.2)
                        .bind(map.3)
                        .bind(&object.object_key)
                        .bind(user_id)
                        .bind(dock_id)
                        .bind(warehouse_id)
                        .execute(&mut *conn)
                        .await?;
                    docks_placed.push(dock_id);
                }
            }
            Some(Kind::Space) => {
                if let Some(storage_id) = props.storage_id {
                    let (cx, cy) = r.centre();
                    query("UPDATE storage_space SET map_x = ?, map_y = ?, map_width = ?, map_height = ?, pos_x = ?, pos_y = ?,
                        updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND warehouse_id = ? AND layout_object_key IS NULL")
                        .bind(map.0)
                        .bind(map.1)
                        .bind(map.2)
                        .bind(map.3)
                        .bind(cx.round() as i64)
                        .bind(cy.round() as i64)
                        .bind(user_id)
                        .bind(storage_id)
                        .bind(warehouse_id)
                        .execute(&mut *conn)
                        .await?;
                }
            }
            _ => {}
        }
    }
    let placed = serde_json::to_string(&docks_placed).unwrap_or_else(|_| "[]".to_string());
    query("UPDATE docks SET map_x = NULL, map_y = NULL, map_width = NULL, map_height = NULL, layout_object_key = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE warehouse_id = ? AND layout_object_key IS NOT NULL AND id NOT IN (SELECT value FROM json_each(?))")
        .bind(user_id)
        .bind(warehouse_id)
        .bind(placed)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn export(id: i64, pool: &SqlitePool) -> FlowResult<LayoutExport> {
    let detail = find_detail(id, pool).await?;
    Ok(LayoutExport {
        format: EXPORT_FORMAT.to_string(),
        format_version: 1,
        units: detail.version.units,
        floor_width: detail.version.floor_width,
        floor_depth: detail.version.floor_depth,
        clear_height: detail.version.clear_height,
        objects: detail.objects,
    })
}

/// A layout from an export becomes the warehouse's draft. Objects get new keys (so they make new
/// locations), and links to docks and hand-made locations are dropped.
pub async fn import(warehouse_id: i64, data: LayoutExport, pool: &SqlitePool, user_id: i64) -> FlowResult<LayoutDetail> {
    require_warehouse(warehouse_id, pool).await?;
    if data.format != EXPORT_FORMAT || data.format_version != 1 {
        return Err(FlowError::Invalid("This isn't an OpenWMS layout export (format open-wms-layout, version 1)".to_string()));
    }
    check_units(&data.units)?;
    if data.floor_width <= 0 || data.floor_depth <= 0 {
        return Err(FlowError::Invalid("The floor needs a width and depth above 0".to_string()));
    }
    let objects: Vec<LayoutObject> = data
        .objects
        .into_iter()
        .map(|mut o| {
            o.object_key = uuid::Uuid::new_v4().to_string();
            if let Some(props) = o.props.as_object_mut() {
                props.remove("dockId");
                props.remove("storageId");
            }
            o
        })
        .collect();
    validate_objects(&objects)?;
    let mut tx = crate::db::begin_write(&pool).await?;
    require_no_draft(warehouse_id, &mut tx).await?;
    let id = insert_version(warehouse_id, DRAFT, &data.units, (data.floor_width, data.floor_depth, data.clear_height.max(0)), Some("Imported"), None, user_id, &mut tx).await?;
    insert_objects(id, &objects, &mut tx).await?;
    tx.commit().await?;
    find_detail(id, pool).await
}

pub async fn find_templates(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<Vec<LayoutTemplate>> {
    require_warehouse(warehouse_id, pool).await?;
    let rows: Vec<(i64, i64, String, String, i64, i64, i64, String)> = query_as(
        "SELECT id, warehouse_id, name, kind, width, depth, height, props FROM layout_templates WHERE warehouse_id = ? AND active ORDER BY name",
    )
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, warehouse_id, name, kind, width, depth, height, props)| LayoutTemplate {
            id,
            warehouse_id,
            name,
            kind,
            width,
            depth,
            height,
            props: serde_json::from_str(&props).unwrap_or_else(|_| serde_json::json!({})),
        })
        .collect())
}

pub async fn create_template(warehouse_id: i64, dto: &LayoutTemplateDto, pool: &SqlitePool, user_id: i64) -> FlowResult<i64> {
    require_warehouse(warehouse_id, pool).await?;
    let name = dto.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(FlowError::Invalid("A template needs a name of 1 to 64 characters".to_string()));
    }
    if Kind::parse(&dto.kind).is_none() {
        return Err(FlowError::Invalid(format!("Unknown kind {}", dto.kind)));
    }
    if dto.width <= 0 || dto.depth <= 0 || dto.height < 0 || !dto.props.is_object() {
        return Err(FlowError::Invalid("A template needs a width and depth above 0, and props as an object".to_string()));
    }
    let mut props = dto.props.clone();
    if let Some(p) = props.as_object_mut() {
        p.remove("dockId");
        p.remove("storageId");
    }
    let taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM layout_templates WHERE warehouse_id = ? AND lower(name) = lower(?) AND active)")
        .bind(warehouse_id)
        .bind(name)
        .fetch_one(pool)
        .await?;
    if taken {
        return Err(FlowError::Conflict(format!("There is already a template called {name}")));
    }
    Ok(sqlx::query_scalar::<_, i64>("INSERT INTO layout_templates (warehouse_id, name, kind, width, depth, height, props, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(warehouse_id)
        .bind(name)
        .bind(&dto.kind)
        .bind(dto.width)
        .bind(dto.depth)
        .bind(dto.height)
        .bind(props.to_string())
        .bind(user_id)
        .fetch_one(pool)
        .await?
        )
}

pub async fn delete_template(id: i64, pool: &SqlitePool) -> FlowResult<()> {
    let changed = query("UPDATE layout_templates SET active = false WHERE id = ? AND active").bind(id).execute(pool).await?.rows_affected();
    if changed == 0 { Err(FlowError::NotFound(format!("Layout template {id}"))) } else { Ok(()) }
}

/// The floor size in inches for the old floor map: from the published version.
pub async fn floor_size_inches(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<Option<(i64, i64, i64)>> {
    Ok(find_published(warehouse_id, pool).await?.map(|v| (mm_to_inches(v.floor_width), mm_to_inches(v.floor_depth), v.id)))
}

/// `PUT /warehouses/{id}/layout`: a warehouse with no layout gets a published version with this
/// floor; otherwise the published version's floor changes size, as long as nothing on it ends
/// up off the floor.
pub async fn set_floor_size(warehouse_id: i64, width_in: i64, depth_in: i64, app: &AppState, user_id: i64) -> FlowResult<()> {
    let (width, depth) = (inches_to_mm(width_in), inches_to_mm(depth_in));
    let mut tx = crate::db::begin_write(&app.pool).await?;
    let published: Option<LayoutVersion> =
        query_as(sqlx::AssertSqlSafe(format!("SELECT {VERSION_COLUMNS} FROM layout_versions WHERE warehouse_id = ? AND status = 'PUBLISHED'")))
            .bind(warehouse_id)
            .fetch_optional(&mut *tx)
            .await?;
    match published {
        None => {
            let units = app.get_setting_as_string_or_default(warehouse_id, "layout_units", "FT");
            let units = if units == "M" { "M" } else { "FT" };
            insert_version(warehouse_id, PUBLISHED, units, (width, depth, 0), Some("Floor size"), None, user_id, &mut tx).await?;
        }
        Some(v) => {
            let objects = find_objects(v.id, &mut tx).await?;
            if let Some(o) = objects.iter().find(|o| {
                let r = super::generate::footprint(o);
                r.right() > width || r.bottom() > depth
            }) {
                return Err(FlowError::Conflict(format!("{} would be off the floor: change the layout in the layout editor", display_name(o))));
            }
            query("UPDATE layout_versions SET floor_width = ?, floor_depth = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(width)
                .bind(depth)
                .bind(user_id)
                .bind(v.id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
