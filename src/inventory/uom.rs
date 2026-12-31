//! Units of measure (agent_docs/design.md §16.2).
//!
//! Every stored quantity is in the item's base unit. An item's other units say how many base
//! units they hold; quantities sent in another unit are converted with [`to_base`] at the API
//! edge, and shown back with [`display`] ("3 CS + 4 EA"). A unit can have its own GTIN, so a
//! scanned case barcode resolves to the item and the case ([`find_gtin`]).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{DbError, FlowError, FlowResult};

/// One of an item's units.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ItemUom {
    pub id: i64,
    pub sku: String,
    /// Short code, e.g. EA, CS, PL
    pub uom_code: String,
    pub name: Option<String>,
    /// How many base units one of these holds (1 for the base unit)
    pub qty_in_base: i64,
    pub is_base: bool,
    pub gtin: Option<String>,
    /// Weight and size of one of these; the base unit uses the item's own
    pub weight: Option<f64>,
    pub height: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub is_receiving_default: bool,
    pub is_picking_default: bool,
}

/// A unit to save (`PUT /items/{sku}/uoms`, or `uoms` in `PATCH /items`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ItemUomDto {
    /// 1–16 letters, digits, `-` or `_`; stored in upper case
    pub uom_code: String,
    #[serde(default)]
    pub name: Option<String>,
    /// How many base units one of these holds: 1 for the base unit, more for the others
    pub qty_in_base: i64,
    #[serde(default)]
    pub is_base: bool,
    /// GTIN-8, -12, -13 or -14 with a valid check digit
    #[serde(default)]
    pub gtin: Option<String>,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub depth: Option<f64>,
    #[serde(default)]
    pub is_receiving_default: bool,
    #[serde(default)]
    pub is_picking_default: bool,
}

impl From<&ItemUom> for ItemUomDto {
    fn from(u: &ItemUom) -> Self {
        ItemUomDto {
            uom_code: u.uom_code.clone(),
            name: u.name.clone(),
            qty_in_base: u.qty_in_base,
            is_base: u.is_base,
            gtin: u.gtin.clone(),
            weight: u.weight,
            height: u.height,
            width: u.width,
            depth: u.depth,
            is_receiving_default: u.is_receiving_default,
            is_picking_default: u.is_picking_default,
        }
    }
}

/// What a scanned GTIN is.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GtinMatch {
    pub gtin: String,
    pub sku: String,
    pub name: String,
    pub uom_code: String,
    pub qty_in_base: i64,
}

/// Gives every item without a base unit one, from its free-text `default_uom` ("Case" → CS,
/// "Each" or nothing → EA, ...). Run at startup and after items are created; returns how many.
pub async fn ensure_base_units(conn: &mut SqliteConnection) -> Result<u64, DbError> {
    let result = query(
        "INSERT INTO item_uoms (item_id, uom_code, name, qty_in_base, is_base, is_receiving_default, is_picking_default)
        SELECT i.id,
            CASE UPPER(TRIM(COALESCE(i.default_uom, '')))
                WHEN '' THEN 'EA' WHEN 'EACH' THEN 'EA' WHEN 'EA' THEN 'EA' WHEN 'UNIT' THEN 'EA'
                WHEN 'CASE' THEN 'CS' WHEN 'CS' THEN 'CS'
                WHEN 'INNER' THEN 'IN' WHEN 'IN' THEN 'IN'
                WHEN 'BOX' THEN 'BX' WHEN 'BX' THEN 'BX'
                WHEN 'PALLET' THEN 'PL' WHEN 'PL' THEN 'PL'
                ELSE UPPER(SUBSTR(REPLACE(TRIM(i.default_uom), ' ', '_'), 1, 16))
            END,
            COALESCE(NULLIF(TRIM(i.default_uom), ''), 'Each'),
            1, true, true, true
        FROM items i
        WHERE NOT EXISTS (SELECT 1 FROM item_uoms u WHERE u.item_id = i.id AND u.is_base AND u.active)",
    )
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

const UOM_SELECT: &str = "SELECT u.id, i.sku, u.uom_code, u.name, u.qty_in_base, u.is_base, u.gtin,
        CAST(u.weight AS REAL) AS weight, CAST(u.height AS REAL) AS height, CAST(u.width AS REAL) AS width,
        CAST(u.depth AS REAL) AS depth, u.is_receiving_default, u.is_picking_default
    FROM item_uoms u JOIN items i ON i.id = u.item_id";

/// An item's active units, largest first (the base unit last).
pub async fn units_for(conn: &mut SqliteConnection, sku: &str) -> Result<Vec<ItemUom>, DbError> {
    Ok(query_as(sqlx::AssertSqlSafe(format!("{UOM_SELECT} WHERE i.sku = ? AND u.active ORDER BY u.qty_in_base DESC, u.uom_code"))).bind(sku).fetch_all(conn).await?)
}

/// The units of several items, by SKU.
pub async fn units_for_skus(conn: &mut SqliteConnection, skus: impl IntoIterator<Item = String>) -> Result<HashMap<String, Vec<ItemUom>>, DbError> {
    let mut book = HashMap::new();
    for sku in skus {
        if !book.contains_key(&sku) {
            let units = units_for(conn, &sku).await?;
            book.insert(sku, units);
        }
    }
    Ok(book)
}

/// The item and unit with this GTIN.
pub async fn find_gtin(conn: &mut SqliteConnection, gtin: &str) -> Result<Option<GtinMatch>, DbError> {
    Ok(query_as(
        "SELECT u.gtin, i.sku, i.name, u.uom_code, u.qty_in_base FROM item_uoms u JOIN items i ON i.id = u.item_id
        WHERE u.gtin = ? AND u.active AND i.active",
    )
    .bind(gtin.trim())
    .fetch_optional(conn)
    .await?)
}

/// A quantity in base units, in the item's units: "3 CS + 4 EA" for 40 with 12 to a case.
/// Without units it is just the number.
pub fn display(units: &[ItemUom], qty: i64) -> String {
    let Some(base) = units.iter().find(|u| u.is_base) else {
        return qty.to_string();
    };
    let sign = if qty < 0 { "-" } else { "" };
    let mut left = qty.unsigned_abs() as i64;
    let mut sorted: Vec<&ItemUom> = units.iter().filter(|u| !u.is_base && u.qty_in_base > 1).collect();
    sorted.sort_by_key(|u| std::cmp::Reverse(u.qty_in_base));
    let mut parts = Vec::new();
    for unit in sorted {
        let n = left / unit.qty_in_base;
        if n > 0 {
            parts.push(format!("{n} {}", unit.uom_code));
            left %= unit.qty_in_base;
        }
    }
    if left > 0 || parts.is_empty() {
        parts.push(format!("{left} {}", base.uom_code));
    }
    format!("{sign}{}", parts.join(" + "))
}

/// Whether `code` is a GTIN-8, -12, -13 or -14 with a valid GS1 check digit.
pub fn is_valid_gtin(code: &str) -> bool {
    let digits: Vec<u32> = code.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != code.len() || ![8, 12, 13, 14].contains(&digits.len()) {
        return false;
    }
    let (body, check) = digits.split_at(digits.len() - 1);
    let sum: u32 = body.iter().rev().enumerate().map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d }).sum();
    (10 - sum % 10) % 10 == check[0]
}

/// Whether `text` could be a GTIN (digits of a GTIN length), so a SKU field holding one is tried
/// as a barcode.
fn looks_like_gtin(text: &str) -> bool {
    [8, 12, 13, 14].contains(&text.len()) && text.chars().all(|c| c.is_ascii_digit())
}

async fn item_exists(conn: &mut SqliteConnection, sku: &str) -> Result<bool, DbError> {
    Ok(query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(sku).fetch_one(conn).await?)
}

/// A quantity sent for an item, by SKU or GTIN and in any of its units, as (SKU, quantity in
/// base units).
///
/// - A GTIN gives the item and the unit; a SKU or unit sent with it must agree.
/// - A SKU field holding a GTIN (an unknown SKU that is a GTIN's digits) is read as the GTIN.
/// - With no unit the quantity is already in base units. An unknown SKU without a unit is
///   passed through for the caller's own "unknown SKU" check.
pub async fn to_base(conn: &mut SqliteConnection, sku: &str, gtin: Option<&str>, uom: Option<&str>, qty: i64) -> FlowResult<(String, i64)> {
    let sku = sku.trim();
    let uom = uom.map(|u| u.trim().to_ascii_uppercase()).filter(|u| !u.is_empty());
    let mut gtin = gtin.map(str::trim).filter(|g| !g.is_empty()).map(str::to_string);
    let mut sku_is_gtin = false;
    if gtin.is_none() && looks_like_gtin(sku) && !item_exists(conn, sku).await? {
        gtin = Some(sku.to_string());
        sku_is_gtin = true;
    }

    let (sku, factor) = if let Some(gtin) = gtin {
        let found = find_gtin(conn, &gtin).await?.ok_or_else(|| FlowError::Invalid(format!("No item has the GTIN {gtin}")))?;
        if !sku.is_empty() && !sku_is_gtin && sku != found.sku {
            return Err(FlowError::Invalid(format!("GTIN {gtin} is {} ({}), not {sku}", found.sku, found.uom_code)));
        }
        if let Some(uom) = &uom {
            if *uom != found.uom_code {
                return Err(FlowError::Invalid(format!("GTIN {gtin} is a {} of {}, not a {uom}", found.uom_code, found.sku)));
            }
        }
        (found.sku, found.qty_in_base)
    } else {
        match uom {
            None => (sku.to_string(), 1),
            Some(uom) => {
                let units = units_for(conn, sku).await?;
                if units.is_empty() {
                    return Err(FlowError::Invalid(format!("Unknown SKU: {sku}")));
                }
                let unit = units.iter().find(|u| u.uom_code == uom).ok_or_else(|| {
                    let codes: Vec<&str> = units.iter().map(|u| u.uom_code.as_str()).collect();
                    FlowError::Invalid(format!("{sku} has no unit {uom} (its units: {})", codes.join(", ")))
                })?;
                (sku.to_string(), unit.qty_in_base)
            }
        }
    };
    let base = qty.checked_mul(factor).ok_or_else(|| FlowError::Invalid(format!("{qty} × {factor} of {sku} is too large")))?;
    Ok((sku, base))
}

/// Checks and normalises a full set of units (codes in upper case, defaults filled in).
fn validate(units: Vec<ItemUomDto>) -> FlowResult<Vec<ItemUomDto>> {
    if units.is_empty() {
        return Err(FlowError::Invalid("An item needs at least its base unit".to_string()));
    }
    let mut seen_codes = std::collections::HashSet::new();
    let mut seen_gtins = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(units.len());
    for mut unit in units {
        unit.uom_code = unit.uom_code.trim().to_ascii_uppercase();
        let code = unit.uom_code.clone();
        if code.is_empty() || code.len() > 16 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(FlowError::Invalid(format!("Unit code must be 1–16 letters, digits, - or _: {code:?}")));
        }
        if !seen_codes.insert(code.clone()) {
            return Err(FlowError::Invalid(format!("Unit {code} is listed twice")));
        }
        if unit.is_base && unit.qty_in_base != 1 {
            return Err(FlowError::Invalid(format!("The base unit {code} holds exactly 1, not {}", unit.qty_in_base)));
        }
        if !unit.is_base && unit.qty_in_base < 2 {
            return Err(FlowError::Invalid(format!("Unit {code} must hold at least 2 base units, not {}", unit.qty_in_base)));
        }
        unit.name = unit.name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        unit.gtin = unit.gtin.map(|g| g.trim().to_string()).filter(|g| !g.is_empty());
        if let Some(gtin) = &unit.gtin {
            if !is_valid_gtin(gtin) {
                return Err(FlowError::Invalid(format!("{gtin} isn't a valid GTIN (8, 12, 13 or 14 digits with a check digit)")));
            }
            if !seen_gtins.insert(gtin.clone()) {
                return Err(FlowError::Invalid(format!("GTIN {gtin} is listed twice")));
            }
        }
        for (what, value) in [("weight", unit.weight), ("height", unit.height), ("width", unit.width), ("depth", unit.depth)] {
            if value.is_some_and(|v| !v.is_finite() || v < 0.0) {
                return Err(FlowError::Invalid(format!("Unit {code}'s {what} can't be negative")));
            }
        }
        out.push(unit);
    }
    match out.iter().filter(|u| u.is_base).count() {
        1 => {}
        0 => return Err(FlowError::Invalid("One unit must be the base unit".to_string())),
        _ => return Err(FlowError::Invalid("Only one unit can be the base unit".to_string())),
    }
    for (what, count) in [
        ("receiving", out.iter().filter(|u| u.is_receiving_default).count()),
        ("picking", out.iter().filter(|u| u.is_picking_default).count()),
    ] {
        if count > 1 {
            return Err(FlowError::Invalid(format!("Only one unit can be the {what} default")));
        }
    }
    if !out.iter().any(|u| u.is_receiving_default) {
        out.iter_mut().find(|u| u.is_base).unwrap().is_receiving_default = true;
    }
    if !out.iter().any(|u| u.is_picking_default) {
        out.iter_mut().find(|u| u.is_base).unwrap().is_picking_default = true;
    }
    Ok(out)
}

async fn item_id(conn: &mut SqliteConnection, sku: &str) -> FlowResult<i64> {
    query_scalar("SELECT id FROM items WHERE sku = ? AND active")
        .bind(sku)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Item {sku}")))
}

/// Makes `target` the item's full set of units: units not in it are retired. Quantities are
/// stored in the base unit, so the base unit can't change once the item has stock.
pub async fn replace_units(conn: &mut SqliteConnection, sku: &str, target: Vec<ItemUomDto>, user_id: i64) -> FlowResult<Vec<ItemUom>> {
    let target = validate(target)?;
    let id = item_id(conn, sku).await?;
    let current = units_for(conn, sku).await?;

    let new_base = target.iter().find(|u| u.is_base).map(|u| u.uom_code.clone()).unwrap_or_default();
    if let Some(old_base) = current.iter().find(|u| u.is_base) {
        if old_base.uom_code != new_base {
            let has_stock: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lots WHERE sku = ?)").bind(sku).fetch_one(&mut *conn).await?;
            if has_stock {
                return Err(FlowError::Conflict(format!(
                    "{sku}'s base unit is {} and it has stock stored in it, so it can't become {new_base}",
                    old_base.uom_code
                )));
            }
        }
    }
    for unit in &target {
        if let Some(gtin) = &unit.gtin {
            let other: Option<String> = query_scalar(
                "SELECT i.sku FROM item_uoms u JOIN items i ON i.id = u.item_id WHERE u.gtin = ? AND u.active AND u.item_id <> ?",
            )
            .bind(gtin)
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
            if let Some(other) = other {
                return Err(FlowError::Conflict(format!("GTIN {gtin} already belongs to {other}")));
            }
        }
    }

    // Retire units that are gone, then clear the flags that must stay unique before rewriting.
    for unit in current.iter().filter(|c| !target.iter().any(|t| t.uom_code == c.uom_code)) {
        query("UPDATE item_uoms SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user_id)
            .bind(unit.id)
            .execute(&mut *conn)
            .await?;
    }
    query("UPDATE item_uoms SET is_base = false, gtin = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE item_id = ? AND active").bind(user_id).bind(id).execute(&mut *conn).await?;
    for unit in &target {
        let updated = query(
            "UPDATE item_uoms SET name = ?, qty_in_base = ?, is_base = ?, gtin = ?, weight = ?, height = ?, width = ?, depth = ?,
                is_receiving_default = ?, is_picking_default = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
            WHERE item_id = ? AND uom_code = ? AND active",
        )
        .bind(&unit.name)
        .bind(unit.qty_in_base)
        .bind(unit.is_base)
        .bind(&unit.gtin)
        .bind(unit.weight)
        .bind(unit.height)
        .bind(unit.width)
        .bind(unit.depth)
        .bind(unit.is_receiving_default)
        .bind(unit.is_picking_default)
        .bind(user_id)
        .bind(id)
        .bind(&unit.uom_code)
        .execute(&mut *conn)
        .await?;
        if updated.rows_affected() == 0 {
            query(
                "INSERT INTO item_uoms (item_id, uom_code, name, qty_in_base, is_base, gtin, weight, height, width, depth,
                    is_receiving_default, is_picking_default, created_by, updated_by)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(&unit.uom_code)
            .bind(&unit.name)
            .bind(unit.qty_in_base)
            .bind(unit.is_base)
            .bind(&unit.gtin)
            .bind(unit.weight)
            .bind(unit.height)
            .bind(unit.width)
            .bind(unit.depth)
            .bind(unit.is_receiving_default)
            .bind(unit.is_picking_default)
            .bind(user_id)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(units_for(conn, sku).await?)
}

/// Adds or updates the units sent, keeping the item's other units (for `PATCH /items`, which
/// leaves out what isn't sent).
pub async fn merge_units(conn: &mut SqliteConnection, sku: &str, sent: Vec<ItemUomDto>, user_id: i64) -> FlowResult<Vec<ItemUom>> {
    let current = units_for(conn, sku).await?;
    let sent_base = sent.iter().any(|u| u.is_base);
    let mut combined: Vec<ItemUomDto> = current
        .iter()
        .filter(|c| !sent.iter().any(|s| s.uom_code.trim().eq_ignore_ascii_case(&c.uom_code)))
        .map(|c| {
            let mut dto = ItemUomDto::from(c);
            // A new base unit sent replaces the old one's role.
            if sent_base {
                dto.is_base = false;
            }
            if sent.iter().any(|s| s.is_receiving_default) {
                dto.is_receiving_default = false;
            }
            if sent.iter().any(|s| s.is_picking_default) {
                dto.is_picking_default = false;
            }
            dto
        })
        .collect();
    combined.extend(sent);
    replace_units(conn, sku, combined, user_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(code: &str, qty: i64, base: bool) -> ItemUom {
        ItemUom {
            id: 0,
            sku: "S".into(),
            uom_code: code.into(),
            name: None,
            qty_in_base: qty,
            is_base: base,
            gtin: None,
            weight: None,
            height: None,
            width: None,
            depth: None,
            is_receiving_default: false,
            is_picking_default: false,
        }
    }

    #[test]
    fn quantities_are_shown_in_the_largest_units() {
        let units = [unit("PL", 480, false), unit("CS", 12, false), unit("EA", 1, true)];
        assert_eq!(display(&units, 40), "3 CS + 4 EA");
        assert_eq!(display(&units, 504), "1 PL + 2 CS");
        assert_eq!(display(&units, 0), "0 EA");
        assert_eq!(display(&units, -13), "-1 CS + 1 EA");
        assert_eq!(display(&[], 7), "7");
        assert_eq!(display(&[unit("CS", 1, true)], 60), "60 CS");
    }

    #[test]
    fn gtins_need_a_valid_check_digit() {
        assert!(is_valid_gtin("4006381333931")); // EAN-13
        assert!(is_valid_gtin("036000291452")); // UPC-A
        assert!(is_valid_gtin("96385074")); // EAN-8
        assert!(is_valid_gtin("10036000291459")); // GTIN-14 case of the UPC above
        assert!(!is_valid_gtin("4006381333932"));
        assert!(!is_valid_gtin("40063813339"));
        assert!(!is_valid_gtin("40063813339a1"));
    }

    fn dto(code: &str, qty: i64, base: bool) -> ItemUomDto {
        ItemUomDto::from(&unit(code, qty, base))
    }

    #[test]
    fn a_set_of_units_is_checked() {
        let ok = validate(vec![dto(" ea ", 1, true), dto("cs", 12, false)]).unwrap();
        assert_eq!((ok[0].uom_code.as_str(), ok[0].is_receiving_default, ok[0].is_picking_default), ("EA", true, true));
        assert!(validate(vec![]).is_err());
        assert!(validate(vec![dto("CS", 12, false)]).is_err(), "no base");
        assert!(validate(vec![dto("EA", 1, true), dto("BX", 1, true)]).is_err(), "two bases");
        assert!(validate(vec![dto("EA", 2, true)]).is_err(), "base holds 1");
        assert!(validate(vec![dto("EA", 1, true), dto("CS", 1, false)]).is_err(), "others hold 2 or more");
        assert!(validate(vec![dto("EA", 1, true), dto("ea", 6, false)]).is_err(), "codes are unique");
        assert!(validate(vec![dto("E A", 1, true)]).is_err(), "code characters");
        let mut bad = dto("EA", 1, true);
        bad.gtin = Some("123".into());
        assert!(validate(vec![bad]).is_err());
    }
}
