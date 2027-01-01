//! License plates and nested containers (agent_docs/design.md §16.7).
//!
//! `pallets` is the container table: a container has a type (PALLET, CASE, TOTE, CARTON), an
//! LPN (its `scan_code`) and may sit in one PALLET (`parent_id`, two levels deep). Its lots, and
//! the lots of the containers in it, are where it is: queries that take a pallet go through
//! `pallet_tree_v`, so receiving, putaway, moves and holds of a pallet cover what is in it.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::ledger;
use crate::moves::service::{self as moves, MoveOpts, Source};

pub const TYPES: [&str; 4] = ["PALLET", "CASE", "TOTE", "CARTON"];

/// The SSCC extension digit of container LPNs; cartons (§17.4) use 0, so the two never clash.
pub const LPN_EXTENSION: u32 = 1;

/// An SSCC-18: extension digit, company prefix, serial reference (zero padded) and check digit.
pub fn sscc(extension: u32, company_prefix: &str, serial: i64) -> FlowResult<String> {
    if !(7..=10).contains(&company_prefix.len()) || !company_prefix.chars().all(|c| c.is_ascii_digit()) {
        return Err(FlowError::Invalid(format!("gs1_company_prefix must be 7 to 10 digits: {company_prefix:?}")));
    }
    let width = 16 - company_prefix.len();
    let serial = serial.rem_euclid(10_i64.pow(width as u32));
    let body = format!("{}{company_prefix}{serial:0width$}", extension % 10);
    Ok(format!("{body}{}", crate::packing::service::gs1_check_digit(&body)))
}

/// A container and what is in it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContainerView {
    pub id: i64,
    pub lpn: String,
    /// PALLET, CASE, TOTE or CARTON
    pub container_type: String,
    pub warehouse_id: Option<i64>,
    pub load_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub parent_lpn: Option<String>,
    /// Where its stock is, when stored
    pub storage_id: Option<i64>,
    pub storage_name: Option<String>,
    /// EMPTY, or the status of its stock (MIXED when its lots differ)
    pub status: String,
    /// Base units in it, with the containers in it
    pub total_qty: i64,
    pub lots: Vec<ContainerLot>,
    #[schema(no_recursion)]
    pub children: Vec<ContainerView>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContainerLot {
    pub lot_id: i64,
    pub sku: String,
    pub qty: i64,
    pub status: String,
    pub lot_code: Option<String>,
    pub storage_id: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: i64,
    scan_code: Option<String>,
    container_type: String,
    warehouse_id: Option<i64>,
    load_id: Option<i64>,
    parent_id: Option<i64>,
    parent_lpn: Option<String>,
}

const ROW: &str = "SELECT p.id, p.scan_code, p.container_type, p.warehouse_id, p.load_id, p.parent_id, pp.scan_code AS parent_lpn
    FROM pallets p LEFT JOIN pallets pp ON pp.id = p.parent_id";

/// Creating containers: `count` new LPNs, optionally inside a pallet.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewContainersDto {
    pub warehouse_id: i64,
    /// PALLET, CASE, TOTE or CARTON
    pub container_type: String,
    /// 1 to 100; 1 when left out
    pub count: Option<i64>,
    /// Put them in this pallet
    pub parent_lpn: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NestDto {
    pub parent_lpn: String,
}

async fn row(conn: &mut SqliteConnection, id: i64) -> FlowResult<Row> {
    query_as(sqlx::AssertSqlSafe(format!("{ROW} WHERE p.id = ? AND p.active")))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Container {id}")))
}

/// The active container with this LPN.
pub async fn find_id(conn: &mut SqliteConnection, lpn: &str) -> FlowResult<i64> {
    query_scalar("SELECT id FROM pallets WHERE scan_code = ? AND active ORDER BY id DESC LIMIT 1")
        .bind(crate::labels::service::lpn_from_scan(lpn))
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Container {}", lpn.trim())))
}

async fn own_lots(conn: &mut SqliteConnection, id: i64) -> FlowResult<Vec<ContainerLot>> {
    Ok(query_as(
        "SELECT id AS lot_id, sku, item_qty AS qty, status, scan_code AS lot_code, storage_id FROM lots WHERE pallet_id = ? AND active AND item_qty > 0 ORDER BY id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

/// A container with its lots and the containers in it (one level: nesting is two deep).
pub async fn find(conn: &mut SqliteConnection, id: i64) -> FlowResult<ContainerView> {
    let top = row(&mut *conn, id).await?;
    let children: Vec<Row> = query_as(sqlx::AssertSqlSafe(format!("{ROW} WHERE p.parent_id = ? AND p.active ORDER BY p.id")))
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    let mut kids = Vec::new();
    for child in children {
        let lots = own_lots(&mut *conn, child.id).await?;
        kids.push(assemble(&mut *conn, child, lots, Vec::new()).await?);
    }
    let lots = own_lots(&mut *conn, id).await?;
    assemble(&mut *conn, top, lots, kids).await
}

async fn assemble(conn: &mut SqliteConnection, r: Row, lots: Vec<ContainerLot>, children: Vec<ContainerView>) -> FlowResult<ContainerView> {
    let all: Vec<&ContainerLot> = lots.iter().chain(children.iter().flat_map(|c| c.lots.iter())).collect();
    let mut statuses: Vec<&str> = all.iter().map(|l| l.status.as_str()).collect();
    statuses.sort();
    statuses.dedup();
    let status = match statuses.as_slice() {
        [] => "EMPTY".to_string(),
        [one] => one.to_string(),
        _ => "MIXED".to_string(),
    };
    let storage_id = all.iter().find_map(|l| l.storage_id);
    let storage_name: Option<String> = match storage_id {
        Some(s) => query_scalar("SELECT name FROM storage_space WHERE id = ?").bind(s).fetch_optional(&mut *conn).await?,
        None => None,
    };
    Ok(ContainerView {
        id: r.id,
        lpn: r.scan_code.unwrap_or_default(),
        container_type: r.container_type,
        warehouse_id: r.warehouse_id,
        load_id: r.load_id,
        parent_id: r.parent_id,
        parent_lpn: r.parent_lpn,
        storage_id,
        storage_name,
        status,
        total_qty: all.iter().map(|l| l.qty).sum(),
        lots,
        children,
    })
}

/// Makes `count` empty containers with SSCC-18 LPNs: extension 1, `gs1_company_prefix`, the
/// container's id as the serial.
pub async fn create(conn: &mut SqliteConnection, dto: &NewContainersDto, user_id: i64) -> FlowResult<Vec<i64>> {
    let kind = dto.container_type.trim().to_ascii_uppercase();
    if !TYPES.contains(&kind.as_str()) {
        return Err(FlowError::Invalid(format!("containerType is one of {}", TYPES.join(", "))));
    }
    let count = dto.count.unwrap_or(1);
    if !(1..=100).contains(&count) {
        return Err(FlowError::Invalid("Make 1 to 100 containers at a time".to_string()));
    }
    let exists: Option<i64> = query_scalar("SELECT id FROM warehouses WHERE id = ? AND active").bind(dto.warehouse_id).fetch_optional(&mut *conn).await?;
    if exists.is_none() {
        return Err(FlowError::Invalid(format!("No warehouse {}", dto.warehouse_id)));
    }
    let prefix: String = query_scalar("SELECT value FROM settings WHERE name = 'gs1_company_prefix' AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1")
        .bind(dto.warehouse_id)
        .fetch_optional(&mut *conn)
        .await?
        .unwrap_or_else(|| "0000000".to_string());
    let mut ids = Vec::new();
    for _ in 0..count {
        let id = sqlx::query_scalar::<_, i64>("INSERT INTO pallets (scan_code, warehouse_id, container_type, created_by, updated_by) VALUES ('', ?, ?, ?, ?) RETURNING id")
            .bind(dto.warehouse_id)
            .bind(&kind)
            .bind(user_id)
            .bind(user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
        query("UPDATE pallets SET scan_code = ? WHERE id = ?").bind(sscc(LPN_EXTENSION, prefix.trim(), id)?).bind(id).execute(&mut *conn).await?;
        ids.push(id);
    }
    Ok(ids)
}

/// Where a container's stock is: (status, storage, load), or None when it is empty.
async fn place(conn: &mut SqliteConnection, id: i64) -> FlowResult<Option<(String, Option<i64>)>> {
    let places: Vec<(String, Option<i64>)> = query_as(
        "SELECT DISTINCT status, storage_id FROM lots WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND active AND item_qty > 0",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    match places.len() {
        0 => Ok(None),
        1 => Ok(places.into_iter().next()),
        _ => Err(FlowError::Invalid(format!("Container {id}'s stock is in more than one place; move it together first"))),
    }
}

/// A container's lots and the holds on them, for `quality::service::keep_holds` once it has left
/// its pallet: off a held pallet, its stock stays held (design.md §16.4).
async fn lots_and_holds(conn: &mut SqliteConnection, id: i64) -> FlowResult<(Vec<(i64, i64)>, Vec<(i64, i64)>)> {
    let ids: Vec<i64> = query_scalar("SELECT id FROM lots WHERE pallet_id = ? AND active AND item_qty > 0 ORDER BY id").bind(id).fetch_all(&mut *conn).await?;
    let holds = crate::quality::service::place_holds(&mut *conn, &ids).await?;
    Ok((ids.into_iter().map(|id| (id, id)).collect(), holds))
}

/// Puts a container in a pallet. Stored stock in another location is moved to the pallet's
/// (MOVE rows, ref CONTAINER); otherwise both must be in the same place.
pub async fn nest(conn: &mut SqliteConnection, id: i64, parent_lpn: &str, user: &AuthenticatedUser) -> FlowResult<()> {
    let child = row(&mut *conn, id).await?;
    let parent_id = find_id(&mut *conn, parent_lpn).await?;
    let parent = row(&mut *conn, parent_id).await?;
    if parent.id == child.id {
        return Err(FlowError::Invalid("A container can't go in itself".to_string()));
    }
    if parent.container_type != "PALLET" {
        return Err(FlowError::Invalid(format!("Containers go on a pallet; {} is a {}", parent_lpn.trim(), parent.container_type)));
    }
    if child.container_type == "PALLET" {
        return Err(FlowError::Invalid("A pallet can't go on another pallet".to_string()));
    }
    if parent.parent_id.is_some() {
        return Err(FlowError::Invalid(format!("{} is itself in a container (nesting is two levels deep)", parent_lpn.trim())));
    }
    if child.parent_id == Some(parent.id) {
        return Err(FlowError::Conflict(format!("Container {id} is already on {}", parent_lpn.trim())));
    }
    if parent.warehouse_id.is_some() && child.warehouse_id.is_some() && parent.warehouse_id != child.warehouse_id {
        return Err(FlowError::Invalid("The containers are in different warehouses".to_string()));
    }
    match (place(&mut *conn, child.id).await?, place(&mut *conn, parent.id).await?) {
        (Some((cs, Some(cl))), Some((ps, Some(pl)))) if cs == "STORED" && ps == "STORED" && cl != pl => {
            let mut opts = MoveOpts::new(ledger::ref_type::CONTAINER, user);
            opts.ref_id = Some(parent.id);
            opts.skip_capacity = true;
            opts.note = Some(format!("Onto {}", parent_lpn.trim()));
            moves::move_in(&mut *conn, Source::Pallet(child.id), pl, &opts).await?;
        }
        (Some(c), Some(p)) if c != p => {
            return Err(FlowError::Invalid(format!(
                "Container {id} is {}{} and {} is {}{}; they must be in the same place",
                c.0,
                c.1.map(|s| format!(" in location {s}")).unwrap_or_default(),
                parent_lpn.trim(),
                p.0,
                p.1.map(|s| format!(" in location {s}")).unwrap_or_default()
            )));
        }
        _ => {}
    }
    // Two levels: a container with containers in it can't go in another.
    let has_children: i64 = query_scalar("SELECT COUNT(*) FROM pallets WHERE parent_id = ? AND active").bind(child.id).fetch_one(&mut *conn).await?;
    if has_children > 0 {
        return Err(FlowError::Invalid(format!("Container {id} has containers in it (nesting is two levels deep)")));
    }
    let (lots, holds) = lots_and_holds(&mut *conn, child.id).await?;
    query(
        "UPDATE pallets SET parent_id = ?, warehouse_id = COALESCE(warehouse_id, ?), load_id = COALESCE(?, load_id), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(parent.id)
    .bind(parent.warehouse_id)
    .bind(parent.load_id)
    .bind(user.user_id)
    .bind(child.id)
    .execute(&mut *conn)
    .await?;
    crate::quality::service::keep_holds(&mut *conn, &holds, &lots, user.user_id).await?;
    // An empty pallet takes the load of what goes on it.
    query("UPDATE pallets SET load_id = COALESCE(load_id, ?), warehouse_id = COALESCE(warehouse_id, ?), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(child.load_id)
        .bind(child.warehouse_id)
        .bind(user.user_id)
        .bind(parent.id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Takes a container out of its pallet, where it is: it now takes a slot of its own.
pub async fn unnest(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    let child = row(&mut *conn, id).await?;
    if child.parent_id.is_none() {
        return Err(FlowError::Invalid(format!("Container {id} isn't in another")));
    }
    let (lots, holds) = lots_and_holds(&mut *conn, child.id).await?;
    query("UPDATE pallets SET parent_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(id).execute(&mut *conn).await?;
    crate::quality::service::keep_holds(&mut *conn, &holds, &lots, user_id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sscc_has_the_gs1_check_digit() {
        // GS1's example: extension 1, prefix 0614141, serial 123456789.
        assert_eq!(sscc(1, "0614141", 123456789).unwrap(), "106141411234567897");
        assert_eq!(sscc(0, "0000000", 42).unwrap(), "000000000000000420");
        assert_eq!(sscc(0, "0000000", 42).unwrap(), crate::packing::service::sscc("0000000", 42).unwrap(), "the same as a carton's");
        assert_eq!(sscc(0, "0000000", 42).unwrap().len(), 18);
        assert!(sscc(0, "12345", 1).is_err());
        assert!(sscc(0, "12345ab", 1).is_err());
    }
}
