//! Moves the old floor maps into layouts, once, at startup (after any demo data has loaded): each
//! warehouse with a floor size and no layout gets a PUBLISHED version 1. Its placed storage
//! spaces become SPACE objects and its placed docks DOCK_DOOR objects, so the map keeps
//! everything it showed. The old map was in inches; layouts are in millimetres, shown in feet.

use sqlx::{query, query_as, SqlitePool};

use super::model::{inches_to_mm, LayoutObject};
use crate::common::DbError;

/// Returns how many warehouses got a layout.
pub async fn migrate_floor_maps(pool: &SqlitePool) -> Result<u64, DbError> {
    let warehouses: Vec<(i64, i64, i64)> = query_as(
        "SELECT wl.warehouse_id, wl.layout_width, wl.layout_height FROM warehouse_layouts wl
         WHERE wl.active AND wl.layout_width > 0 AND wl.layout_height > 0
           AND NOT EXISTS (SELECT 1 FROM layout_versions v WHERE v.warehouse_id = wl.warehouse_id)",
    )
    .fetch_all(pool)
    .await?;
    let mut done = 0;
    for (warehouse_id, width, height) in warehouses {
        let mut tx = crate::db::begin_write(&pool).await?;
        let version_id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO layout_versions (warehouse_id, version, status, units, floor_width, floor_depth, note, published_at)
             VALUES (?, 1, 'PUBLISHED', 'FT', ?, ?, 'Moved from the floor map', CURRENT_TIMESTAMP) RETURNING id",
        )
        .bind(warehouse_id)
        .bind(inches_to_mm(width))
        .bind(inches_to_mm(height))
        .fetch_one(&mut *tx)
        .await?
        ;

        let spaces: Vec<(i64, String, Option<String>, i64, i64, i64, i64)> = query_as(
            "SELECT id, name, storage_region, map_x, map_y, map_width, map_height FROM storage_space
             WHERE warehouse_id = ? AND active AND layout_object_key IS NULL AND map_x IS NOT NULL ORDER BY id",
        )
        .bind(warehouse_id)
        .fetch_all(&mut *tx)
        .await?;
        let docks: Vec<(i64, String, i64, i64, i64, i64)> = query_as(
            "SELECT id, name, map_x, map_y, map_width, map_height FROM docks WHERE warehouse_id = ? AND active AND map_x IS NOT NULL ORDER BY id",
        )
        .bind(warehouse_id)
        .fetch_all(&mut *tx)
        .await?;

        let mut objects = Vec::new();
        for (id, name, region, x, y, w, h) in spaces {
            objects.push(object("SPACE", name, region, (x, y, w, h), serde_json::json!({ "storageId": id })));
        }
        for (id, name, x, y, w, h) in docks {
            let o = object("DOCK_DOOR", format!("Dock {name}"), None, (x, y, w, h), serde_json::json!({ "dockId": id }));
            query("UPDATE docks SET layout_object_key = ? WHERE id = ?").bind(&o.object_key).bind(id).execute(&mut *tx).await?;
            objects.push(o);
        }
        for o in &objects {
            query("INSERT INTO layout_objects (version_id, object_key, kind, name, x, y, rotation, width, depth, height, region, props)
                VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?, 0, ?, ?)")
                .bind(version_id)
                .bind(&o.object_key)
                .bind(&o.kind)
                .bind(&o.name)
                .bind(o.x)
                .bind(o.y)
                .bind(o.width)
                .bind(o.depth)
                .bind(&o.region)
                .bind(o.props.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        done += 1;
    }
    Ok(done)
}

fn object(kind: &str, name: String, region: Option<String>, (x, y, w, h): (i64, i64, i64, i64), props: serde_json::Value) -> LayoutObject {
    LayoutObject {
        object_key: uuid::Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        name,
        x: inches_to_mm(x),
        y: inches_to_mm(y),
        rotation: 0,
        width: inches_to_mm(w).max(1),
        depth: inches_to_mm(h).max(1),
        height: 0,
        region,
        props,
    }
}
