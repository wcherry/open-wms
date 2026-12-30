//! Packing (agent_docs/design.md §17.4): picked stock of an order goes into cartons, every unit
//! scanned in. A carton gets an SSCC-18 label, and its weight is checked against the items and
//! box when it is closed. An order whose picked quantity is all in closed cartons is PACKED.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::uom::{self, ItemUom};

pub mod carton_status {
    pub const OPEN: &str = "OPEN";
    pub const CLOSED: &str = "CLOSED";
    pub const LOADED: &str = "LOADED";
    pub const CANCELLED: &str = "CANCELLED";
}

// ------------------------------------------------------------------------------ SSCC

/// The GS1 check digit of a string of digits (weights 3, 1, 3, ... from the right).
pub fn gs1_check_digit(digits: &str) -> u32 {
    let sum: u32 = digits.chars().rev().filter_map(|c| c.to_digit(10)).enumerate().map(|(i, d)| if i % 2 == 0 { d * 3 } else { d }).sum();
    (10 - sum % 10) % 10
}

/// An SSCC-18: extension digit 0, the company prefix (7–10 digits), the serial, check digit.
pub fn sscc(company_prefix: &str, serial: i64) -> FlowResult<String> {
    if !(7..=10).contains(&company_prefix.len()) || !company_prefix.chars().all(|c| c.is_ascii_digit()) {
        return Err(FlowError::Invalid(format!("gs1_company_prefix must be 7 to 10 digits: {company_prefix:?}")));
    }
    let width = 16 - company_prefix.len();
    let serial = serial.to_string();
    if serial.len() > width {
        return Err(FlowError::Invalid(format!("Carton serial {serial} doesn't fit a {}-digit company prefix", company_prefix.len())));
    }
    let base = format!("0{company_prefix}{serial:0>width$}");
    Ok(format!("{base}{}", gs1_check_digit(&base)))
}

// ------------------------------------------------------------------------------ carton types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartonType {
    pub id: i64,
    /// 0: every warehouse
    pub warehouse_id: i64,
    pub name: String,
    /// Inner size, in the items' units
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub max_weight: f64,
    pub tare_weight: f64,
}

impl CartonType {
    fn volume(&self) -> f64 {
        self.length * self.width * self.height
    }
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartonTypeDto {
    #[serde(default)]
    pub warehouse_id: i64,
    pub name: String,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub max_weight: f64,
    #[serde(default)]
    pub tare_weight: f64,
}

const TYPE_SELECT: &str = "SELECT id, warehouse_id, name, CAST(length AS REAL) AS length, CAST(width AS REAL) AS width,
    CAST(height AS REAL) AS height, CAST(max_weight AS REAL) AS max_weight, CAST(tare_weight AS REAL) AS tare_weight
    FROM carton_types WHERE active";

/// The carton types usable in a warehouse (0: all), smallest first.
pub async fn find_carton_types(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<CartonType>> {
    let types = query_as(sqlx::AssertSqlSafe(format!(
        "{TYPE_SELECT} AND (? = 0 OR warehouse_id IN (0, ?)) ORDER BY length * width * height, name"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(types)
}

async fn find_carton_type(conn: &mut SqliteConnection, id: i64) -> FlowResult<CartonType> {
    let t: Option<CartonType> = query_as(sqlx::AssertSqlSafe(format!("{TYPE_SELECT} AND id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    t.ok_or_else(|| FlowError::NotFound(format!("Carton type {id}")))
}

fn check_type(dto: &CartonTypeDto) -> FlowResult<()> {
    let name = dto.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(FlowError::Invalid("A carton type needs a name of up to 64 characters".to_string()));
    }
    let sizes = [dto.length, dto.width, dto.height, dto.max_weight];
    if sizes.iter().any(|v| !v.is_finite() || *v <= 0.0) || !dto.tare_weight.is_finite() || dto.tare_weight < 0.0 {
        return Err(FlowError::Invalid("Sizes and the maximum weight must be above 0, the tare weight 0 or more".to_string()));
    }
    Ok(())
}

/// Creates a carton type (`id` None) or changes one. 409 for a name already used.
pub async fn save_carton_type(conn: &mut SqliteConnection, id: Option<i64>, dto: &CartonTypeDto, user_id: i64) -> FlowResult<CartonType> {
    check_type(dto)?;
    let taken: Option<i64> = query_scalar("SELECT id FROM carton_types WHERE active AND warehouse_id = ? AND name = ? AND id <> ?")
        .bind(dto.warehouse_id)
        .bind(dto.name.trim())
        .bind(id.unwrap_or(0))
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(other) = taken {
        return Err(FlowError::Conflict(format!("Carton type {} already exists (id {other})", dto.name.trim())));
    }
    let id = match id {
        Some(id) => {
            find_carton_type(conn, id).await?;
            query("UPDATE carton_types SET warehouse_id = ?, name = ?, length = ?, width = ?, height = ?, max_weight = ?, tare_weight = ?,
                    updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(dto.warehouse_id)
                .bind(dto.name.trim())
                .bind(dto.length)
                .bind(dto.width)
                .bind(dto.height)
                .bind(dto.max_weight)
                .bind(dto.tare_weight)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            id
        }
        None => sqlx::query_scalar::<_, i64>("INSERT INTO carton_types (warehouse_id, name, length, width, height, max_weight, tare_weight, created_by, updated_by)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")
            .bind(dto.warehouse_id)
            .bind(dto.name.trim())
            .bind(dto.length)
            .bind(dto.width)
            .bind(dto.height)
            .bind(dto.max_weight)
            .bind(dto.tare_weight)
            .bind(user_id)
            .bind(user_id)
            .fetch_one(&mut *conn)
            .await?
            ,
    };
    find_carton_type(conn, id).await
}

pub async fn delete_carton_type(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    let done = query("UPDATE carton_types SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() == 0 {
        return Err(FlowError::NotFound(format!("Carton type {id}")));
    }
    Ok(())
}

// ------------------------------------------------------------------------------ cartonization

/// One base unit's size and weight, from the base unit, else a larger unit divided down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UnitSize {
    pub volume: Option<f64>,
    pub weight: Option<f64>,
}

pub fn unit_size(units: &[ItemUom]) -> UnitSize {
    let mut sorted: Vec<&ItemUom> = units.iter().collect();
    sorted.sort_by_key(|u| (!u.is_base, u.qty_in_base));
    let per = |u: &ItemUom, v: f64| v / u.qty_in_base as f64;
    let volume = sorted.iter().find_map(|u| match (u.height, u.width, u.depth) {
        (Some(h), Some(w), Some(d)) if h > 0.0 && w > 0.0 && d > 0.0 => Some(per(u, h * w * d)),
        _ => None,
    });
    let weight = sorted.iter().find_map(|u| u.weight.filter(|w| *w > 0.0).map(|w| per(u, w)));
    UnitSize { volume, weight }
}

/// Units to fit into cartons.
#[derive(Debug, Clone)]
pub struct ToFit {
    pub sku: String,
    pub qty: i64,
    pub size: UnitSize,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedItem {
    pub sku: String,
    pub qty: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedCarton {
    /// None when one unit is too big for every carton type
    pub carton_type_id: Option<i64>,
    pub carton_type_name: Option<String>,
    pub items: Vec<SuggestedItem>,
    /// Items plus the box, when every item has a weight
    pub weight: Option<f64>,
}

/// Suggests cartons: the smallest type that holds everything (volume up to `fill_pct` percent
/// of the box, weight with the box up to its maximum). When none does, packs the largest type
/// greedily (biggest units first) and then shrinks each carton to the smallest type that
/// holds it. Units with no size count as taking no room.
pub fn cartonize(types: &[CartonType], items: &[ToFit], fill_pct: i64) -> Vec<SuggestedCarton> {
    let mut types: Vec<&CartonType> = types.iter().collect();
    types.sort_by(|a, b| a.volume().total_cmp(&b.volume()));
    let fill = fill_pct.clamp(1, 100) as f64 / 100.0;
    let fits = |t: &CartonType, volume: f64, weight: f64| volume <= t.volume() * fill + 1e-9 && weight + t.tare_weight <= t.max_weight + 1e-9;
    let total = |units: &[(usize, i64)]| -> (f64, f64) {
        units.iter().fold((0.0, 0.0), |(v, w), (i, q)| {
            let s = items[*i].size;
            (v + s.volume.unwrap_or(0.0) * *q as f64, w + s.weight.unwrap_or(0.0) * *q as f64)
        })
    };
    let weighed = items.iter().all(|i| i.size.weight.is_some());
    let make = |t: Option<&CartonType>, units: &[(usize, i64)]| -> SuggestedCarton {
        let mut grouped: Vec<SuggestedItem> = Vec::new();
        for (i, q) in units {
            match grouped.iter_mut().find(|g| g.sku == items[*i].sku) {
                Some(g) => g.qty += q,
                None => grouped.push(SuggestedItem { sku: items[*i].sku.clone(), qty: *q }),
            }
        }
        let (_, weight) = total(units);
        SuggestedCarton {
            carton_type_id: t.map(|t| t.id),
            carton_type_name: t.map(|t| t.name.clone()),
            items: grouped,
            weight: weighed.then(|| weight + t.map(|t| t.tare_weight).unwrap_or(0.0)),
        }
    };
    let all: Vec<(usize, i64)> = items.iter().enumerate().filter(|(_, i)| i.qty > 0).map(|(n, i)| (n, i.qty)).collect();
    if all.is_empty() {
        return vec![];
    }
    let (volume, weight) = total(&all);
    if let Some(t) = types.iter().find(|t| fits(t, volume, weight)) {
        return vec![make(Some(t), &all)];
    }
    let Some(largest) = types.last() else {
        return vec![make(None, &all)];
    };

    // Biggest units first, one carton at a time.
    let mut order: Vec<usize> = (0..items.len()).filter(|i| items[*i].qty > 0).collect();
    order.sort_by(|a, b| items[*b].size.volume.unwrap_or(0.0).total_cmp(&items[*a].size.volume.unwrap_or(0.0)));
    let mut cartons: Vec<(Option<&CartonType>, Vec<(usize, i64)>)> = Vec::new();
    let mut current: Vec<(usize, i64)> = Vec::new();
    let (mut cv, mut cw) = (0.0, 0.0);
    for i in order {
        let s = items[i].size;
        let (uv, uw) = (s.volume.unwrap_or(0.0), s.weight.unwrap_or(0.0));
        if !fits(largest, uv, uw) {
            cartons.push((None, vec![(i, items[i].qty)]));
            continue;
        }
        for _ in 0..items[i].qty {
            if !fits(largest, cv + uv, cw + uw) {
                cartons.push((Some(largest), std::mem::take(&mut current)));
                (cv, cw) = (0.0, 0.0);
            }
            match current.last_mut() {
                Some((j, q)) if *j == i => *q += 1,
                _ => current.push((i, 1)),
            }
            cv += uv;
            cw += uw;
        }
    }
    if !current.is_empty() {
        cartons.push((Some(largest), current));
    }
    cartons
        .into_iter()
        .map(|(t, units)| {
            let (v, w) = total(&units);
            let t = t.and_then(|_| types.iter().find(|t| fits(t, v, w)).copied());
            make(t, &units)
        })
        .collect()
}

// ------------------------------------------------------------------------------ what to pack

/// An order line's picked stock and how much of it is packed.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackLine {
    pub order_line_id: i64,
    pub line_number: i64,
    pub sku: String,
    pub name: Option<String>,
    pub qty_ordered: i64,
    /// Picked, on loads not shipped or cancelled
    pub qty_picked: i64,
    /// In cartons (open or closed)
    pub qty_packed: i64,
    pub qty_to_pack: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartonContent {
    pub id: i64,
    pub pick_id: i64,
    pub order_line_id: i64,
    pub lot_id: i64,
    pub lot_scan_code: Option<String>,
    pub sku: String,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Carton {
    pub id: i64,
    pub warehouse_id: i64,
    pub order_id: i64,
    pub order_number: String,
    pub load_id: Option<i64>,
    pub carton_type_id: Option<i64>,
    pub carton_type_name: Option<String>,
    /// SSCC-18
    pub scan_code: Option<String>,
    /// OPEN, CLOSED, LOADED or CANCELLED
    pub status: String,
    pub weight: Option<f64>,
    pub expected_weight: Option<f64>,
    pub weight_override_note: Option<String>,
    pub length: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub tracking_number: Option<String>,
    pub packed_by_name: Option<String>,
    pub closed_at: Option<chrono::DateTime<chrono::Utc>>,
    #[sqlx(skip)]
    pub contents: Vec<CartonContent>,
}

const CARTON_SELECT: &str = "SELECT c.id, c.warehouse_id, c.order_id, o.order_number, c.load_id, c.carton_type_id, ct.name AS carton_type_name,
        c.scan_code, c.status, CAST(c.weight AS REAL) AS weight, CAST(c.expected_weight AS REAL) AS expected_weight, c.weight_override_note,
        CAST(c.length AS REAL) AS length, CAST(c.width AS REAL) AS width, CAST(c.height AS REAL) AS height, c.tracking_number,
        CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS packed_by_name, c.closed_at
    FROM cartons c JOIN orders o ON o.id = c.order_id LEFT JOIN carton_types ct ON ct.id = c.carton_type_id
    LEFT JOIN users u ON u.id = c.packed_by
    WHERE c.active";

async fn with_contents(conn: &mut SqliteConnection, mut cartons: Vec<Carton>) -> FlowResult<Vec<Carton>> {
    for c in cartons.iter_mut() {
        c.contents = query_as(
            "SELECT cc.id, cc.pick_id, cc.order_line_id, cc.lot_id, l.scan_code AS lot_scan_code, cc.sku, cc.qty
             FROM carton_contents cc JOIN lots l ON l.id = cc.lot_id WHERE cc.carton_id = ? ORDER BY cc.id",
        )
        .bind(c.id)
        .fetch_all(&mut *conn)
        .await?;
    }
    Ok(cartons)
}

pub async fn find_carton(conn: &mut SqliteConnection, id: i64) -> FlowResult<Carton> {
    let c: Option<Carton> = query_as(sqlx::AssertSqlSafe(format!("{CARTON_SELECT} AND c.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    let c = c.ok_or_else(|| FlowError::NotFound(format!("Carton {id}")))?;
    Ok(with_contents(conn, vec![c]).await?.remove(0))
}

/// An order's or a load's cartons (not cancelled), oldest first.
pub async fn find_cartons(conn: &mut SqliteConnection, order_id: Option<i64>, load_id: Option<i64>) -> FlowResult<Vec<Carton>> {
    let cartons = query_as(sqlx::AssertSqlSafe(format!(
        "{CARTON_SELECT} AND c.status <> 'CANCELLED' AND (? IS NULL OR c.order_id = ?) AND (? IS NULL OR c.load_id = ?) ORDER BY c.id"
    )))
    .bind(order_id)
    .bind(order_id)
    .bind(load_id)
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    with_contents(conn, cartons).await
}

/// Picked stock of an order still to pack, by pick: (pick id, order line, picked lot, sku, left).
#[derive(Debug, Clone, FromRow)]
struct Unpacked {
    pick_id: i64,
    order_line_id: i64,
    lot_id: i64,
    lot_scan_code: Option<String>,
    load_id: i64,
    sku: String,
    left: i64,
}

async fn unpacked(conn: &mut SqliteConnection, order_id: i64) -> FlowResult<Vec<Unpacked>> {
    let rows = query_as(
        "SELECT p.id AS pick_id, p.order_line_id, p.picked_lot_id AS lot_id, l.scan_code AS lot_scan_code, p.load_id, l.sku,
            p.qty - COALESCE((SELECT SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id
                WHERE cc.pick_id = p.id AND c.active AND c.status <> 'CANCELLED'), 0) AS left
         FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id JOIN loads ld ON ld.id = p.load_id JOIN lots l ON l.id = p.picked_lot_id
         WHERE ol.order_id = ? AND p.status = 'PICKED' AND p.active AND ld.status NOT IN ('COMPLETED', 'CANCELLED')
         ORDER BY p.id",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackingView {
    pub order_id: i64,
    pub order_number: String,
    pub warehouse_id: i64,
    pub status: String,
    pub ship_to_name: Option<String>,
    pub lines: Vec<PackLine>,
    pub cartons: Vec<Carton>,
    /// Cartons suggested for what is still to pack; the packer may choose others
    pub suggested: Vec<SuggestedCarton>,
    /// SKUs with no size or weight, so the suggestion and weight check can't count them
    pub unmeasured_skus: Vec<String>,
}

pub async fn packing_view(conn: &mut SqliteConnection, order_id: i64, fill_pct: i64) -> FlowResult<PackingView> {
    let head: Option<(String, i64, String, Option<String>)> =
        query_as("SELECT order_number, warehouse_id, status, ship_to_name FROM orders WHERE id = ? AND active").bind(order_id).fetch_optional(&mut *conn).await?;
    let (order_number, warehouse_id, status, ship_to_name) = head.ok_or_else(|| FlowError::NotFound(format!("Order {order_id}")))?;
    let lines: Vec<PackLine> = query_as(
        "SELECT ol.id AS order_line_id, ol.line_number, ol.sku, i.name, ol.qty_ordered,
            COALESCE((SELECT SUM(p.qty) FROM picks p JOIN loads ld ON ld.id = p.load_id WHERE p.order_line_id = ol.id AND p.status = 'PICKED'
                AND p.active AND ld.status NOT IN ('COMPLETED', 'CANCELLED')), 0) AS qty_picked,
            COALESCE((SELECT SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id JOIN loads ld ON ld.id = c.load_id
                WHERE cc.order_line_id = ol.id AND c.active AND c.status IN ('OPEN', 'CLOSED') AND ld.status NOT IN ('COMPLETED', 'CANCELLED')), 0) AS qty_packed,
            0 AS qty_to_pack
         FROM order_lines ol LEFT JOIN items i ON i.sku = ol.sku WHERE ol.order_id = ? AND ol.active ORDER BY ol.line_number",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let lines: Vec<PackLine> = lines.into_iter().map(|l| PackLine { qty_to_pack: (l.qty_picked - l.qty_packed).max(0), ..l }).collect();

    let book = uom::units_for_skus(conn, lines.iter().map(|l| l.sku.clone())).await?;
    let mut to_fit: Vec<ToFit> = Vec::new();
    for l in lines.iter().filter(|l| l.qty_to_pack > 0) {
        let size = unit_size(book.get(&l.sku).map(Vec::as_slice).unwrap_or(&[]));
        match to_fit.iter_mut().find(|f| f.sku == l.sku) {
            Some(f) => f.qty += l.qty_to_pack,
            None => to_fit.push(ToFit { sku: l.sku.clone(), qty: l.qty_to_pack, size }),
        }
    }
    let mut unmeasured: Vec<String> = to_fit.iter().filter(|f| f.size.volume.is_none() || f.size.weight.is_none()).map(|f| f.sku.clone()).collect();
    unmeasured.dedup();
    let types = find_carton_types(conn, warehouse_id).await?;
    let suggested = cartonize(&types, &to_fit, fill_pct);
    let cartons = find_cartons(conn, Some(order_id), None).await?;
    Ok(PackingView { order_id, order_number, warehouse_id, status, ship_to_name, lines, cartons, suggested, unmeasured_skus: unmeasured })
}

// ------------------------------------------------------------------------------ packing

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenCartonDto {
    pub order_id: i64,
    /// Absent: a carton of no standard type (enter its size when closing)
    #[serde(default)]
    pub carton_type_id: Option<i64>,
}

/// Opens a carton for an order with picked stock left to pack, and gives it its SSCC.
pub async fn open_carton(conn: &mut SqliteConnection, dto: &OpenCartonDto, company_prefix: &str, user: &AuthenticatedUser) -> FlowResult<Carton> {
    let order: Option<(i64, String)> = query_as("SELECT warehouse_id, status FROM orders WHERE id = ? AND active").bind(dto.order_id).fetch_optional(&mut *conn).await?;
    let (warehouse_id, status) = order.ok_or_else(|| FlowError::NotFound(format!("Order {}", dto.order_id)))?;
    if status == "ON_HOLD" || status == "CANCELLED" {
        return Err(FlowError::Conflict(format!("Order {} is {}", dto.order_id, status.replace('_', " ").to_lowercase())));
    }
    if unpacked(conn, dto.order_id).await?.iter().all(|u| u.left <= 0) {
        return Err(FlowError::Invalid(format!("Order {} has nothing picked left to pack", dto.order_id)));
    }
    let (length, width, height) = match dto.carton_type_id {
        Some(t) => {
            let t = find_carton_type(conn, t).await?;
            if t.warehouse_id != 0 && t.warehouse_id != warehouse_id {
                return Err(FlowError::Invalid(format!("Carton type {} belongs to another warehouse", t.name)));
            }
            (Some(t.length), Some(t.width), Some(t.height))
        }
        None => (None, None, None),
    };
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO cartons (warehouse_id, order_id, carton_type_id, length, width, height, packed_by, created_by, updated_by)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(warehouse_id)
        .bind(dto.order_id)
        .bind(dto.carton_type_id)
        .bind(length)
        .bind(width)
        .bind(height)
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
    query("UPDATE cartons SET scan_code = ? WHERE id = ?").bind(sscc(company_prefix, id)?).bind(id).execute(&mut *conn).await?;
    find_carton(conn, id).await
}

async fn open_one(conn: &mut SqliteConnection, id: i64) -> FlowResult<Carton> {
    let c = find_carton(conn, id).await?;
    if c.status != carton_status::OPEN {
        return Err(FlowError::Conflict(format!("Carton {} is {}", c.scan_code.clone().unwrap_or_default(), c.status.to_lowercase())));
    }
    Ok(c)
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackItemDto {
    /// The SKU, a GTIN of the item (its units count) or a lot code
    pub scan: String,
    /// How many of what was scanned; default 1
    #[serde(default)]
    pub qty: Option<i64>,
}

/// Scans items into a carton (pack verification): the scan must be picked, unpacked stock of
/// the carton's order, on the carton's load. Returns the carton.
pub async fn pack_item(conn: &mut SqliteConnection, id: i64, dto: &PackItemDto, user: &AuthenticatedUser) -> FlowResult<Carton> {
    let carton = open_one(conn, id).await?;
    let scan = dto.scan.trim();
    let count = dto.qty.unwrap_or(1);
    if scan.is_empty() || count < 1 {
        return Err(FlowError::Invalid("Scan an item and give a quantity of 1 or more".to_string()));
    }
    let stock = unpacked(conn, carton.order_id).await?;
    // What the scan names: a lot of the order, a GTIN (a number of base units), or a SKU.
    let (sku, lot_code, qty) = if let Some(u) = stock.iter().find(|u| u.lot_scan_code.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(scan))) {
        (u.sku.clone(), u.lot_scan_code.clone(), count)
    } else if let Some(g) = uom::find_gtin(conn, scan).await? {
        (g.sku, None, count * g.qty_in_base)
    } else {
        (scan.to_string(), None, count)
    };
    let mut matching: Vec<&Unpacked> = stock
        .iter()
        .filter(|u| u.sku.eq_ignore_ascii_case(&sku) && u.left > 0)
        .filter(|u| lot_code.is_none() || u.lot_scan_code == lot_code)
        .filter(|u| carton.load_id.is_none_or(|l| l == u.load_id))
        .collect();
    if matching.is_empty() {
        let on_order = stock.iter().any(|u| u.sku.eq_ignore_ascii_case(&sku));
        let other_load = stock.iter().any(|u| u.sku.eq_ignore_ascii_case(&sku) && u.left > 0);
        return Err(FlowError::Invalid(if other_load {
            format!("{sku} of order {} ships on another load; pack it in a carton of its own", carton.order_number)
        } else if on_order {
            format!("All of {sku} picked for order {} is packed already", carton.order_number)
        } else {
            format!("{scan} is not on order {}", carton.order_number)
        }));
    }
    // One load per carton: the first load with this stock, unless the carton has one already.
    let load = carton.load_id.unwrap_or(matching[0].load_id);
    matching.retain(|u| u.load_id == load);
    let left: i64 = matching.iter().map(|u| u.left).sum();
    if qty > left {
        return Err(FlowError::Invalid(format!("Only {left} of {sku} are left to pack for order {}; you scanned {qty}", carton.order_number)));
    }
    let mut remaining = qty;
    for u in matching {
        if remaining == 0 {
            break;
        }
        let take = remaining.min(u.left);
        query("INSERT INTO carton_contents (carton_id, pick_id, order_line_id, lot_id, sku, qty, created_by) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(id)
            .bind(u.pick_id)
            .bind(u.order_line_id)
            .bind(u.lot_id)
            .bind(&u.sku)
            .bind(take)
            .bind(user.user_id)
            .execute(&mut *conn)
            .await?;
        remaining -= take;
    }
    query("UPDATE cartons SET load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(load)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_carton(conn, id).await
}

/// Takes everything out of an open carton, by content row, or the whole carton (cancelled).
pub async fn remove_content(conn: &mut SqliteConnection, id: i64, content_id: Option<i64>, user_id: i64) -> FlowResult<Carton> {
    open_one(conn, id).await?;
    match content_id {
        Some(c) => {
            let done = query("DELETE FROM carton_contents WHERE id = ? AND carton_id = ?").bind(c).bind(id).execute(&mut *conn).await?;
            if done.rows_affected() == 0 {
                return Err(FlowError::NotFound(format!("Content {c} of carton {id}")));
            }
        }
        None => {
            query("DELETE FROM carton_contents WHERE carton_id = ?").bind(id).execute(&mut *conn).await?;
            query("UPDATE cartons SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
    }
    let empty: bool = query_scalar("SELECT NOT EXISTS(SELECT 1 FROM carton_contents WHERE carton_id = ?)").bind(id).fetch_one(&mut *conn).await?;
    if empty {
        query("UPDATE cartons SET load_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(id).execute(&mut *conn).await?;
    }
    find_carton(conn, id).await
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CloseCartonDto {
    /// Measured weight, in the items' units
    pub weight: f64,
    /// Outer size; default: the carton type's
    #[serde(default)]
    pub length: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// Accept a weight outside the tolerance (MANAGE_OPERATIONS), saying why
    #[serde(default)]
    pub override_note: Option<String>,
}

/// What the carton should weigh: its items plus the box, if every item has a weight.
async fn expected_weight(conn: &mut SqliteConnection, carton: &Carton) -> FlowResult<Option<f64>> {
    let skus: Vec<String> = carton.contents.iter().map(|c| c.sku.clone()).collect();
    let book = uom::units_for_skus(conn, skus).await?;
    let mut total = 0.0;
    for c in &carton.contents {
        match unit_size(book.get(&c.sku).map(Vec::as_slice).unwrap_or(&[])).weight {
            Some(w) => total += w * c.qty as f64,
            None => return Ok(None),
        }
    }
    let tare = match carton.carton_type_id {
        Some(t) => find_carton_type(conn, t).await?.tare_weight,
        None => 0.0,
    };
    Ok(Some(total + tare))
}

/// Closes a carton after the weight check: outside `tolerance_pct` of the expected weight is a
/// 409 unless `can_override` and a note is given.
pub async fn close_carton(conn: &mut SqliteConnection, id: i64, dto: &CloseCartonDto, tolerance_pct: i64, can_override: bool, user_id: i64) -> FlowResult<Carton> {
    let carton = open_one(conn, id).await?;
    if carton.contents.is_empty() {
        return Err(FlowError::Invalid("The carton is empty: scan items in, or remove it".to_string()));
    }
    if !dto.weight.is_finite() || dto.weight <= 0.0 {
        return Err(FlowError::Invalid("Weigh the carton: the weight must be above 0".to_string()));
    }
    let (length, width, height) = (dto.length.or(carton.length), dto.width.or(carton.width), dto.height.or(carton.height));
    if [length, width, height].iter().any(|v| v.is_none_or(|v| !v.is_finite() || v <= 0.0)) {
        return Err(FlowError::Invalid("Give the carton's length, width and height".to_string()));
    }
    let expected = expected_weight(conn, &carton).await?;
    let note = dto.override_note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if let Some(e) = expected {
        let allowed = e * tolerance_pct.max(0) as f64 / 100.0;
        if (dto.weight - e).abs() > allowed + 1e-9 {
            let problem = format!("The carton weighs {:.2}, expected {e:.2} ± {allowed:.2}: check its contents", dto.weight);
            match (note, can_override) {
                (Some(n), true) if n.chars().count() <= 256 => {}
                (Some(_), false) => return Err(FlowError::Conflict(format!("{problem}. Only a supervisor can accept it"))),
                _ => return Err(FlowError::Conflict(problem)),
            }
        }
    }
    query("UPDATE cartons SET status = 'CLOSED', weight = ?, expected_weight = ?, weight_override_note = ?, length = ?, width = ?, height = ?,
            closed_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(dto.weight)
        .bind(expected)
        .bind(note.filter(|_| expected.is_some_and(|e| (dto.weight - e).abs() > e * tolerance_pct.max(0) as f64 / 100.0 + 1e-9)))
        .bind(length)
        .bind(width)
        .bind(height)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_carton(conn, id).await
}

/// The label printed on a carton.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartonLabel {
    /// SSCC-18; the bar code is `(00)` and these digits
    pub sscc: String,
    pub order_number: String,
    pub customer_po: Option<String>,
    pub ship_to: Vec<String>,
    pub ship_from: Vec<String>,
    pub carrier_name: Option<String>,
    pub load_reference: Option<String>,
    /// "2 of 3" among the order's cartons on the load
    pub carton_number: i64,
    pub carton_count: i64,
    pub weight: Option<f64>,
    pub contents: Vec<SuggestedItem>,
}

pub async fn carton_label(conn: &mut SqliteConnection, id: i64) -> FlowResult<CartonLabel> {
    let c = find_carton(conn, id).await?;
    #[allow(clippy::type_complexity)]
    let head: (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>) = query_as(
        "SELECT o.customer_po, o.ship_to_name, o.ship_to_address1, o.ship_to_address2,
            TRIM(COALESCE(o.ship_to_city, '') || ' ' || COALESCE(o.ship_to_state, '') || ' ' || COALESCE(o.ship_to_postal_code, '')),
            COALESCE(ca.name, oc.name), ld.reference_number, w.name
         FROM orders o JOIN warehouses w ON w.id = o.warehouse_id LEFT JOIN loads ld ON ld.id = ?
         LEFT JOIN companies ca ON ca.id = ld.carrier_company_id LEFT JOIN companies oc ON oc.id = o.carrier_company_id
         WHERE o.id = ?",
    )
    .bind(c.load_id)
    .bind(c.order_id)
    .fetch_one(&mut *conn)
    .await?;
    let siblings: Vec<i64> = query_scalar("SELECT id FROM cartons WHERE order_id = ? AND active AND status <> 'CANCELLED' AND load_id IS ? ORDER BY id")
        .bind(c.order_id)
        .bind(c.load_id)
        .fetch_all(&mut *conn)
        .await?;
    let mut contents: Vec<SuggestedItem> = Vec::new();
    for item in &c.contents {
        match contents.iter_mut().find(|g| g.sku == item.sku) {
            Some(g) => g.qty += item.qty,
            None => contents.push(SuggestedItem { sku: item.sku.clone(), qty: item.qty }),
        }
    }
    let nonblank = |v: Vec<Option<String>>| v.into_iter().flatten().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    Ok(CartonLabel {
        sscc: c.scan_code.clone().unwrap_or_default(),
        order_number: c.order_number.clone(),
        customer_po: head.0,
        ship_to: nonblank(vec![head.1, head.2, head.3, head.4]),
        ship_from: nonblank(vec![head.7]),
        carrier_name: head.5,
        load_reference: head.6,
        carton_number: siblings.iter().position(|s| *s == c.id).map(|p| p as i64 + 1).unwrap_or(1),
        carton_count: siblings.len().max(1) as i64,
        weight: c.weight,
        contents,
    })
}

/// When a shipping load leaves: its closed cartons become LOADED. Refused (409) while one of
/// its cartons is still open.
pub async fn load_cartons(conn: &mut SqliteConnection, load_id: i64, user_id: i64) -> FlowResult<u64> {
    let open: Option<String> = query_scalar("SELECT scan_code FROM cartons WHERE load_id = ? AND active AND status = 'OPEN' LIMIT 1")
        .bind(load_id)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(code) = open {
        return Err(FlowError::Conflict(format!("Carton {code} on load {load_id} is still open: close or remove it first")));
    }
    let done = query("UPDATE cartons SET status = 'LOADED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ? AND active AND status = 'CLOSED'")
        .bind(user_id)
        .bind(load_id)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected())
}

/// Packed quantity per order line (in CLOSED or LOADED cartons), for order status.
pub async fn packed_by_line(conn: &mut SqliteConnection, order_id: i64) -> FlowResult<HashMap<i64, i64>> {
    let rows: Vec<(i64, i64)> = query_as(
        "SELECT cc.order_line_id, SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id
         WHERE c.order_id = ? AND c.active AND c.status IN ('CLOSED', 'LOADED') GROUP BY cc.order_line_id",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: i64, name: &str, side: f64, max: f64) -> CartonType {
        CartonType { id, warehouse_id: 0, name: name.to_string(), length: side, width: side, height: side, max_weight: max, tare_weight: 0.5 }
    }

    fn fit(sku: &str, qty: i64, volume: f64, weight: f64) -> ToFit {
        ToFit { sku: sku.to_string(), qty, size: UnitSize { volume: Some(volume), weight: Some(weight) } }
    }

    #[test]
    fn sscc_has_a_gs1_check_digit() {
        // The same algorithm as EAN-13: 400638133393 → 1 (4006381333931).
        assert_eq!(gs1_check_digit("400638133393"), 1);
        assert_eq!(gs1_check_digit("00614141000000042"), 5);
        let code = sscc("0614141", 42).unwrap();
        assert_eq!(code.len(), 18);
        assert_eq!(code, "006141410000000425");
        assert!(sscc("123", 1).is_err());
        assert!(sscc("1234567890", 1_000_000).is_err(), "6 digits left for the serial");
    }

    #[test]
    fn the_smallest_carton_that_fits_is_suggested() {
        let types = [t(3, "Large", 40.0, 30.0), t(1, "Small", 20.0, 10.0), t(2, "Medium", 30.0, 20.0)];
        // 8000 cm³ small box at 80%: 6400. 5 units of 1000 = 5000, 5 kg: Small.
        let s = cartonize(&types, &[fit("A", 5, 1000.0, 1.0)], 80);
        assert_eq!((s.len(), s[0].carton_type_name.as_deref(), s[0].weight), (1, Some("Small"), Some(5.5)));
        // Too heavy for Small (10 kg): Medium.
        let s = cartonize(&types, &[fit("A", 5, 1000.0, 2.0)], 80);
        assert_eq!(s[0].carton_type_name.as_deref(), Some("Medium"));
        // A lower fill factor pushes it up too.
        let s = cartonize(&types, &[fit("A", 5, 1000.0, 1.0)], 50);
        assert_eq!(s[0].carton_type_name.as_deref(), Some("Medium"));
    }

    #[test]
    fn a_big_order_is_split_and_each_carton_shrunk() {
        let types = [t(1, "Small", 20.0, 10.0), t(2, "Large", 40.0, 30.0)];
        // Large holds 51200 at 80% and 29.5 kg: 29 units of 1 kg each per carton by weight.
        let s = cartonize(&types, &[fit("A", 40, 1000.0, 1.0)], 80);
        let shape: Vec<(Option<&str>, i64)> = s.iter().map(|c| (c.carton_type_name.as_deref(), c.items[0].qty)).collect();
        assert_eq!(shape, vec![(Some("Large"), 29), (Some("Large"), 11)]);
        // 11 units (11 kg) don't fit Small (9.5 kg net), so the second stays Large; 6 would.
        let s = cartonize(&types, &[fit("A", 35, 1000.0, 1.0)], 80);
        assert_eq!(s[1].carton_type_name.as_deref(), Some("Small"));
        // A unit too big for any box gets a carton with no type.
        let s = cartonize(&types, &[fit("A", 1, 1000.0, 1.0), fit("B", 1, 999_999.0, 1.0)], 80);
        assert!(s.iter().any(|c| c.carton_type_id.is_none() && c.items[0].sku == "B"));
        assert!(cartonize(&types, &[], 80).is_empty());
    }
}
