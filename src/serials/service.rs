//! Serial number tracking (agent_docs/design.md §16.8).
//!
//! `items.serial_tracking`: NONE, OUTBOUND (captured when picked) or FULL (registered on the
//! incoming lot, required on receipt, named when part of a lot moves, checked when picked).
//! A serial's lot says where it is; `serial_events` keeps its history.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{FlowError, FlowResult};

pub mod tracking {
    pub const NONE: &str = "NONE";
    pub const OUTBOUND: &str = "OUTBOUND";
    pub const FULL: &str = "FULL";
    pub const ALL: [&str; 3] = [NONE, OUTBOUND, FULL];
}

pub mod status {
    pub const EXPECTED: &str = "EXPECTED";
    pub const IN_STOCK: &str = "IN_STOCK";
}

/// How an item is tracked (NONE for an unknown SKU).
pub async fn tracking_of(conn: &mut SqliteConnection, sku: &str) -> FlowResult<String> {
    Ok(query_scalar("SELECT serial_tracking FROM items WHERE sku = ?").bind(sku).fetch_optional(&mut *conn).await?.unwrap_or_else(|| tracking::NONE.to_string()))
}

fn clean(serials: &[String]) -> FlowResult<Vec<String>> {
    let mut out: Vec<String> = serials.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if out.iter().any(|s| s.chars().count() > 64) {
        return Err(FlowError::Invalid("A serial is at most 64 characters".to_string()));
    }
    let n = out.len();
    out.sort();
    out.dedup();
    if out.len() != n {
        return Err(FlowError::Invalid("The same serial was scanned twice".to_string()));
    }
    Ok(out)
}

pub async fn record_event(conn: &mut SqliteConnection, serial_id: i64, what: &str, lot_id: Option<i64>, reference: (&str, i64), user_id: i64) -> FlowResult<()> {
    query("INSERT INTO serial_events (serial_id, event, lot_id, ref_type, ref_id, created_by) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(serial_id)
        .bind(what)
        .bind(lot_id)
        .bind(reference.0)
        .bind(reference.1)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The ids of `serials` of `sku` that are `status` in `lot_id`; an error names the first that isn't.
async fn in_lot(conn: &mut SqliteConnection, sku: &str, serials: &[String], lot_id: i64, status: &str) -> FlowResult<Vec<i64>> {
    let mut ids = Vec::new();
    for s in serials {
        let row: Option<(i64, Option<i64>, String)> = query_as("SELECT id, lot_id, status FROM serials WHERE sku = ? AND serial = ?")
            .bind(sku)
            .bind(s)
            .fetch_optional(&mut *conn)
            .await?;
        match row {
            Some((id, Some(lot), st)) if lot == lot_id && st == status => ids.push(id),
            Some((_, lot, st)) => {
                return Err(FlowError::Invalid(format!(
                    "Serial {s} is {} in lot {}, not in stock in lot {lot_id}",
                    st.to_lowercase(),
                    lot.map(|l| l.to_string()).unwrap_or_else(|| "none".to_string())
                )))
            }
            None => return Err(FlowError::Invalid(format!("Serial {s} of {sku} isn't known"))),
        }
    }
    Ok(ids)
}

/// Registering serials on a FULL item's lot: EXPECTED on an incoming lot, else IN_STOCK.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RegisterSerialsDto {
    pub lot_id: i64,
    pub serials: Vec<String>,
}

pub async fn register(conn: &mut SqliteConnection, dto: &RegisterSerialsDto, user_id: i64) -> FlowResult<usize> {
    let (sku, qty, lot_status): (String, i64, String) = query_as("SELECT sku, item_qty, status FROM lots WHERE id = ? AND active")
        .bind(dto.lot_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Lot {}", dto.lot_id)))?;
    if tracking_of(&mut *conn, &sku).await? != tracking::FULL {
        return Err(FlowError::Invalid(format!("{sku} isn't tracked by serial from receipt (serial tracking FULL)")));
    }
    let status = match lot_status.as_str() {
        "INCOMING" => status::EXPECTED,
        "RECEIVED" | "STORED" => status::IN_STOCK,
        other => return Err(FlowError::Invalid(format!("Lot {} is {other}; serials are registered on incoming or stocked lots", dto.lot_id))),
    };
    let serials = clean(&dto.serials)?;
    let have: i64 = query_scalar("SELECT COUNT(*) FROM serials WHERE lot_id = ? AND status IN ('EXPECTED', 'IN_STOCK')").bind(dto.lot_id).fetch_one(&mut *conn).await?;
    if have + serials.len() as i64 > qty {
        return Err(FlowError::Invalid(format!("Lot {} has {qty} units and {have} serials already; {} more is too many", dto.lot_id, serials.len())));
    }
    for s in &serials {
        let taken: Option<String> = query_scalar("SELECT status FROM serials WHERE sku = ? AND serial = ?").bind(&sku).bind(s).fetch_optional(&mut *conn).await?;
        if let Some(st) = taken {
            return Err(FlowError::Conflict(format!("Serial {s} of {sku} already exists ({})", st.to_lowercase())));
        }
        let id = sqlx::query_scalar::<_, i64>("INSERT INTO serials (sku, serial, lot_id, status, received_at, created_by, updated_by) VALUES (?, ?, ?, ?, CASE WHEN ? = 'IN_STOCK' THEN CURRENT_TIMESTAMP END, ?, ?) RETURNING id")
            .bind(&sku)
            .bind(s)
            .bind(dto.lot_id)
            .bind(status)
            .bind(status)
            .bind(user_id)
            .bind(user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
        record_event(&mut *conn, id, "REGISTERED", Some(dto.lot_id), ("LOT", dto.lot_id), user_id).await?;
    }
    Ok(serials.len())
}

/// Receiving lots (before their status changes): a FULL lot needs one EXPECTED serial per unit,
/// which become IN_STOCK.
pub async fn on_receive(conn: &mut SqliteConnection, lot_ids: &[i64], pallet_id: i64, user_id: i64) -> FlowResult<()> {
    for &lot in lot_ids {
        let (sku, qty): (String, i64) = query_as("SELECT sku, item_qty FROM lots WHERE id = ?").bind(lot).fetch_one(&mut *conn).await?;
        if tracking_of(&mut *conn, &sku).await? != tracking::FULL {
            continue;
        }
        let ids: Vec<i64> = query_scalar("SELECT id FROM serials WHERE lot_id = ? AND status = 'EXPECTED'").bind(lot).fetch_all(&mut *conn).await?;
        if ids.len() as i64 != qty {
            return Err(FlowError::Invalid(format!("Lot {lot} ({qty} {sku}) needs {qty} serials before it is received; {} are registered", ids.len())));
        }
        for id in ids {
            query("UPDATE serials SET status = 'IN_STOCK', received_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            record_event(&mut *conn, id, "RECEIVED", Some(lot), ("PALLET", pallet_id), user_id).await?;
        }
    }
    Ok(())
}

/// Part of a FULL lot split off by a move: the serials named go with it (one per unit).
pub async fn follow_split(conn: &mut SqliteConnection, from_lot: i64, to_lot: i64, qty: i64, serials: Option<&[String]>, user_id: i64) -> FlowResult<()> {
    let sku: String = query_scalar("SELECT sku FROM lots WHERE id = ?").bind(from_lot).fetch_one(&mut *conn).await?;
    if tracking_of(&mut *conn, &sku).await? != tracking::FULL {
        return Ok(());
    }
    let serials = clean(serials.unwrap_or_default())?;
    if serials.len() as i64 != qty {
        return Err(FlowError::Invalid(format!("Scan the {qty} serials of {sku} being moved ({} scanned)", serials.len())));
    }
    for id in in_lot(&mut *conn, &sku, &serials, from_lot, status::IN_STOCK).await? {
        query("UPDATE serials SET lot_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(to_lot).bind(user_id).bind(id).execute(&mut *conn).await?;
        record_event(&mut *conn, id, "MOVED", Some(to_lot), ("LOT", from_lot), user_id).await?;
    }
    Ok(())
}

/// The serials leaving stock when `removed` units of a lot are adjusted out, leaving `after`:
/// all of them with the whole lot, else those named. Part of a FULL lot must name enough that
/// no more serials than units stay.
pub async fn leaving(conn: &mut SqliteConnection, lot_id: i64, removed: i64, after: i64, named: &[String]) -> FlowResult<Vec<(i64, String)>> {
    let named = clean(named)?;
    let here: Vec<(i64, String)> = query_as("SELECT id, serial FROM serials WHERE lot_id = ? AND status IN ('IN_STOCK', 'RETURNED') ORDER BY serial")
        .bind(lot_id)
        .fetch_all(&mut *conn)
        .await?;
    if let Some(s) = named.iter().find(|s| !here.iter().any(|h| h.1 == **s)) {
        return Err(FlowError::Invalid(format!("Serial {s} isn't in stock in lot {lot_id}")));
    }
    if after == 0 {
        return Ok(here);
    }
    let sku: String = query_scalar("SELECT sku FROM lots WHERE id = ?").bind(lot_id).fetch_one(&mut *conn).await?;
    let n = named.len() as i64;
    let needed = if tracking_of(&mut *conn, &sku).await? == tracking::FULL { (here.len() as i64 - after).clamp(0, removed) } else { 0 };
    if n < needed || n > removed {
        return Err(FlowError::Invalid(format!("Scan the {removed} serials of {sku} being removed ({n} scanned)")));
    }
    Ok(here.into_iter().filter(|h| named.contains(&h.1)).collect())
}

/// Serials whose units were adjusted out of a lot: SCRAPPED, with `event` in their history.
pub async fn take_out(conn: &mut SqliteConnection, serials: &[(i64, String)], event: &str, lot_id: i64, reference: (&str, i64), user_id: i64) -> FlowResult<()> {
    for (id, _) in serials {
        query("UPDATE serials SET status = 'SCRAPPED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(id).execute(&mut *conn).await?;
        record_event(&mut *conn, *id, event, Some(lot_id), reference, user_id).await?;
    }
    Ok(())
}

/// Checks the serials of `added` units being adjusted into a lot that had `before`: one per unit
/// of a FULL item, none otherwise. Each is new, was adjusted out before, or is one the lot kept
/// when a count found it short.
pub async fn arriving(conn: &mut SqliteConnection, lot_id: i64, added: i64, before: i64, named: &[String]) -> FlowResult<Vec<String>> {
    let named = clean(named)?;
    let sku: String = query_scalar("SELECT sku FROM lots WHERE id = ?").bind(lot_id).fetch_one(&mut *conn).await?;
    if tracking_of(&mut *conn, &sku).await? != tracking::FULL {
        return if named.is_empty() { Ok(named) } else { Err(FlowError::Invalid(format!("{sku} isn't tracked by serial in stock: leave the serials out"))) };
    }
    if named.len() as i64 != added {
        return Err(FlowError::Invalid(format!("Scan the {added} serials of {sku} being added ({} scanned)", named.len())));
    }
    let have: i64 = query_scalar("SELECT COUNT(*) FROM serials WHERE lot_id = ? AND status = 'IN_STOCK'").bind(lot_id).fetch_one(&mut *conn).await?;
    for s in &named {
        let known: Option<(Option<i64>, String)> = query_as("SELECT lot_id, status FROM serials WHERE sku = ? AND serial = ?").bind(&sku).bind(s).fetch_optional(&mut *conn).await?;
        if let Some((lot, st)) = known {
            let kept = st == status::IN_STOCK && lot == Some(lot_id) && have > before;
            if st != "SCRAPPED" && !kept {
                return Err(FlowError::Conflict(format!("Serial {s} of {sku} already exists ({})", st.to_lowercase())));
            }
        }
    }
    Ok(named)
}

/// What a count of a lot changes: the serials gone from it and those extra in it, from the ones
/// `found` there. A FULL lot counted short must account for every serial over the count, and one
/// counted over for every extra unit. Nothing when the count matches.
pub async fn counted(conn: &mut SqliteConnection, lot_id: i64, expected: i64, counted: i64, found: &[String]) -> FlowResult<(Vec<(i64, String)>, Vec<String>)> {
    let sku: String = query_scalar("SELECT sku FROM lots WHERE id = ?").bind(lot_id).fetch_one(&mut *conn).await?;
    if counted == expected || counted == 0 || tracking_of(&mut *conn, &sku).await? != tracking::FULL {
        return Ok((Vec::new(), Vec::new()));
    }
    let found = clean(found)?;
    let n = found.len() as i64;
    let scan = || FlowError::Invalid(format!("The count of lot {lot_id} ({sku}) is off: scan the serials of the {counted} units found ({n} scanned)"));
    let here: Vec<(i64, String)> = query_as("SELECT id, serial FROM serials WHERE lot_id = ? AND status IN ('IN_STOCK', 'RETURNED') ORDER BY serial")
        .bind(lot_id)
        .fetch_all(&mut *conn)
        .await?;
    let have = here.len() as i64;
    if n > counted {
        return Err(scan());
    }
    if counted < expected {
        if n == 0 && have <= counted {
            return Ok((Vec::new(), Vec::new()));
        }
        if let Some(s) = found.iter().find(|s| !here.iter().any(|h| h.1 == **s)) {
            return Err(FlowError::Invalid(format!("Serial {s} isn't in stock in lot {lot_id}")));
        }
        let gone: Vec<(i64, String)> = here.into_iter().filter(|h| !found.contains(&h.1)).collect();
        // Units without a serial may be the ones missing, or still there and not scannable.
        if gone.len() as i64 > (expected - counted).max(have - counted) {
            return Err(scan());
        }
        return Ok((gone, Vec::new()));
    }
    let added = counted - expected;
    let (kept, mut extra): (Vec<String>, Vec<String>) = found.into_iter().partition(|s| here.iter().any(|h| h.1 == *s));
    // Serials the lot kept when an earlier count found it short are some of the extra units.
    let short = (added - extra.len() as i64).clamp(0, (have - expected).max(0));
    extra.extend(kept.into_iter().take(short as usize));
    if extra.len() as i64 != added {
        return Err(scan());
    }
    Ok((Vec::new(), arriving(&mut *conn, lot_id, added, expected, &extra).await?))
}

/// Serials checked by [`arriving`] are IN_STOCK in the lot.
pub async fn put_in(conn: &mut SqliteConnection, serials: &[String], lot_id: i64, reference: (&str, i64), user_id: i64) -> FlowResult<()> {
    for s in serials {
        let id: i64 = query_scalar(
            "INSERT INTO serials (sku, serial, lot_id, status, received_at, created_by, updated_by)
             SELECT sku, ?, id, 'IN_STOCK', CURRENT_TIMESTAMP, ?, ? FROM lots WHERE id = ?
             ON CONFLICT (sku, serial) DO UPDATE SET lot_id = excluded.lot_id, status = excluded.status, updated_by = excluded.updated_by, updated_at = CURRENT_TIMESTAMP
             RETURNING id",
        )
        .bind(s)
        .bind(user_id)
        .bind(user_id)
        .bind(lot_id)
        .fetch_one(&mut *conn)
        .await?;
        record_event(&mut *conn, id, "ADDED", Some(lot_id), reference, user_id).await?;
    }
    Ok(())
}

/// A pick of a serialized item: takes its serials from `scanned` (one per unit). FULL serials
/// must be in stock in the lot picked from; OUTBOUND serials are created here. They become
/// PICKED in `picked_lot`, for the order and load.
#[allow(clippy::too_many_arguments)]
pub async fn on_pick(
    conn: &mut SqliteConnection,
    sku: &str,
    from_lot: i64,
    picked_lot: i64,
    qty: i64,
    pick: (i64, i64, Option<i64>),
    scanned: &mut Vec<String>,
    user_id: i64,
) -> FlowResult<()> {
    let (pick_id, load_id, order_id) = pick;
    let mode = tracking_of(&mut *conn, sku).await?;
    if mode == tracking::NONE {
        return Ok(());
    }
    let pool = clean(scanned)?;
    let taken: Vec<String> = if mode == tracking::FULL {
        // The scanned serials that are in this lot.
        let mut mine = Vec::new();
        for s in &pool {
            let lot: Option<Option<i64>> = query_scalar("SELECT lot_id FROM serials WHERE sku = ? AND serial = ? AND status = 'IN_STOCK'")
                .bind(sku)
                .bind(s)
                .fetch_optional(&mut *conn)
                .await?;
            if lot.flatten() == Some(from_lot) && (mine.len() as i64) < qty {
                mine.push(s.clone());
            }
        }
        mine
    } else {
        pool.iter().take(qty as usize).cloned().collect()
    };
    if (taken.len() as i64) < qty {
        return Err(FlowError::Invalid(format!("Scan the {qty} serials of {sku} picked from lot {from_lot} ({} scanned there)", taken.len())));
    }
    scanned.retain(|s| !taken.contains(&s.trim().to_string()));
    let ids = if mode == tracking::FULL {
        in_lot(&mut *conn, sku, &taken, from_lot, status::IN_STOCK).await?
    } else {
        let mut ids = Vec::new();
        for s in &taken {
            let exists: Option<String> = query_scalar("SELECT status FROM serials WHERE sku = ? AND serial = ?").bind(sku).bind(s).fetch_optional(&mut *conn).await?;
            if let Some(st) = exists {
                return Err(FlowError::Conflict(format!("Serial {s} of {sku} was already {}", st.to_lowercase())));
            }
            ids.push(
                sqlx::query_scalar::<_, i64>("INSERT INTO serials (sku, serial, lot_id, status, created_by, updated_by) VALUES (?, ?, ?, 'PICKED', ?, ?) RETURNING id")
                    .bind(sku)
                    .bind(s)
                    .bind(picked_lot)
                    .bind(user_id)
                    .bind(user_id)
                    .fetch_one(&mut *conn)
                    .await?
                    ,
            );
        }
        ids
    };
    for id in ids {
        query("UPDATE serials SET status = 'PICKED', lot_id = ?, load_id = ?, order_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(picked_lot)
            .bind(load_id)
            .bind(order_id)
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        record_event(&mut *conn, id, "PICKED", Some(picked_lot), ("PICK", pick_id), user_id).await?;
    }
    Ok(())
}

/// Serials left over after a pick confirm are an error (wrong item or lot, or too many).
pub fn refuse_leftovers(scanned: &[String]) -> FlowResult<()> {
    let left: Vec<&str> = scanned.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if left.is_empty() { Ok(()) } else { Err(FlowError::Invalid(format!("Serials not part of this pick: {}", left.join(", ")))) }
}

/// A shipping load is completed: its picked serials are SHIPPED.
pub async fn on_ship(conn: &mut SqliteConnection, load_id: i64, user_id: i64) -> FlowResult<()> {
    let ids: Vec<(i64, Option<i64>)> = query_as(
        "SELECT id, lot_id FROM serials WHERE status = 'PICKED' AND lot_id IN (SELECT id FROM lots WHERE pallet_id IN (SELECT id FROM pallets WHERE load_id = ?))",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    for (id, lot) in ids {
        query("UPDATE serials SET status = 'SHIPPED', shipped_at = CURRENT_TIMESTAMP, load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(load_id)
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        record_event(&mut *conn, id, "SHIPPED", lot, ("LOAD", load_id), user_id).await?;
    }
    Ok(())
}

/// A serial: where it is, or the customer it went to, and its history.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Serial {
    pub id: i64,
    pub sku: String,
    pub serial: String,
    /// EXPECTED, IN_STOCK, PICKED, SHIPPED, RETURNED or SCRAPPED
    pub status: String,
    pub lot_id: Option<i64>,
    pub lot_code: Option<String>,
    pub warehouse_id: Option<i64>,
    pub storage_name: Option<String>,
    pub pallet_lpn: Option<String>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    pub customer: Option<String>,
    pub load_id: Option<i64>,
    pub received_at: Option<chrono::DateTime<chrono::Utc>>,
    pub shipped_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SerialEvent {
    pub event: String,
    pub lot_id: Option<i64>,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SerialHistory {
    pub serial: Serial,
    pub events: Vec<SerialEvent>,
}

const SERIAL_SELECT: &str = "SELECT s.id, s.sku, s.serial, s.status, s.lot_id, l.scan_code AS lot_code, l.warehouse_id, ss.name AS storage_name,
        p.scan_code AS pallet_lpn, s.order_id, o.order_number, COALESCE(c.name, o.ship_to_name) AS customer, s.load_id, s.received_at, s.shipped_at
    FROM serials s
    LEFT JOIN lots l ON l.id = s.lot_id
    LEFT JOIN storage_space ss ON ss.id = l.storage_id
    LEFT JOIN pallets p ON p.id = l.pallet_id
    LEFT JOIN orders o ON o.id = s.order_id
    LEFT JOIN companies c ON c.id = o.customer_company_id";

pub async fn lookup(conn: &mut SqliteConnection, sku: &str, serial: &str) -> FlowResult<SerialHistory> {
    let s: Serial = query_as(sqlx::AssertSqlSafe(format!("{SERIAL_SELECT} WHERE s.sku = ? AND s.serial = ?")))
        .bind(sku.trim())
        .bind(serial.trim())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Serial {} of {}", serial.trim(), sku.trim())))?;
    let events = query_as("SELECT event, lot_id, ref_type, ref_id, created_at, created_by FROM serial_events WHERE serial_id = ? ORDER BY id")
        .bind(s.id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(SerialHistory { serial: s, events })
}

pub async fn list(conn: &mut SqliteConnection, sku: Option<&str>, status: Option<&str>, lot_id: Option<i64>, serial: Option<&str>) -> FlowResult<Vec<Serial>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!(
        "{SERIAL_SELECT} WHERE (? IS NULL OR s.sku = ?) AND (? IS NULL OR s.status = ?) AND (? IS NULL OR s.lot_id = ?) AND (? IS NULL OR s.serial = ?)
         ORDER BY s.sku, s.serial LIMIT 500"
    )))
    .bind(sku)
    .bind(sku)
    .bind(status)
    .bind(status)
    .bind(lot_id)
    .bind(lot_id)
    .bind(serial)
    .bind(serial)
    .fetch_all(&mut *conn)
    .await?)
}

/// A serial count of a lot or a location: every unit scanned, compared with what should be there.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SerialCountDto {
    pub lot_id: Option<i64>,
    pub storage_id: Option<i64>,
    pub serials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SerialCount {
    pub expected: i64,
    pub counted: i64,
    /// Should be there but weren't scanned
    pub missing: Vec<String>,
    /// Scanned but not expected there
    pub unexpected: Vec<String>,
}

pub async fn count(conn: &mut SqliteConnection, dto: &SerialCountDto) -> FlowResult<SerialCount> {
    if dto.lot_id.is_none() == dto.storage_id.is_none() {
        return Err(FlowError::Invalid("Give lotId or storageId".to_string()));
    }
    let scanned = clean(&dto.serials)?;
    let expected: Vec<String> = query_scalar(
        "SELECT s.serial FROM serials s JOIN lots l ON l.id = s.lot_id
         WHERE s.status = 'IN_STOCK' AND l.active AND ((? IS NOT NULL AND l.id = ?) OR (? IS NOT NULL AND l.storage_id = ? AND l.status = 'STORED'))
         ORDER BY s.serial",
    )
    .bind(dto.lot_id)
    .bind(dto.lot_id)
    .bind(dto.storage_id)
    .bind(dto.storage_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(SerialCount {
        expected: expected.len() as i64,
        counted: scanned.len() as i64,
        missing: expected.iter().filter(|s| !scanned.contains(s)).cloned().collect(),
        unexpected: scanned.iter().filter(|s| !expected.contains(s)).cloned().collect(),
    })
}

/// Sets how an item is tracked. It applies from now on: stock already on hand of a FULL item
/// gets its serials with [`register`].
pub async fn set_tracking(conn: &mut SqliteConnection, sku: &str, mode: &str, user_id: i64) -> FlowResult<()> {
    let mode = mode.trim().to_ascii_uppercase();
    if !tracking::ALL.contains(&mode.as_str()) {
        return Err(FlowError::Invalid(format!("serialTracking is one of {}", tracking::ALL.join(", "))));
    }
    let changed = query("UPDATE items SET serial_tracking = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE sku = ?")
        .bind(&mode)
        .bind(user_id)
        .bind(sku.trim())
        .execute(&mut *conn)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(FlowError::NotFound(format!("Item {}", sku.trim())));
    }
    Ok(())
}
