//! Receiving labels on arrival (agent_docs/design.md §19.4).
//!
//! A pallet that arrived without a usable barcode gets an SSCC-18 LPN at the dock (extension 1,
//! as container LPNs, §16.7, with the pallet's id as the serial), so the same pallet always gets
//! the same code. Its old code stays in `pallets_history`. The label is a 4×6 inch GS1 logistics
//! label: the SSCC as (00), and for a pallet of one item its GTIN as (01) or (02) with the count
//! (37), the lot (10) and the best-by date (15). The CODE128 format prints the LPN alone.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{FlowError, FlowResult};
use crate::containers::service::{sscc, LPN_EXTENSION};
use crate::inventory::uom::{self, ItemUom};
use crate::packing::service::gs1_check_digit;

pub mod format {
    pub const GS1_128: &str = "GS1_128";
    pub const CODE128: &str = "CODE128";
}

/// The FNC1 separator after a variable-length element (ASCII group separator, as scanners send it).
pub const GS: char = '\u{1d}';

/// Whether `code` is an SSCC-18: 18 digits with a good GS1 check digit.
pub fn is_sscc(code: &str) -> bool {
    code.len() == 18 && code.chars().all(|c| c.is_ascii_digit()) && gs1_check_digit(&code[..17]) == code[17..].parse::<u32>().unwrap_or(99)
}

/// What a scan of an LPN label gives, as the pallet's scan code: a GS1-128 scan of (00) comes as
/// "00" and the SSCC (maybe after the "]C1" symbology prefix and with more elements after it).
/// Anything else is returned trimmed, as it was.
pub fn lpn_from_scan(scan: &str) -> String {
    let s = scan.trim();
    let s = s.strip_prefix("]C1").unwrap_or(s);
    let s = s.strip_prefix(GS).unwrap_or(s);
    if s.len() >= 20 && s.is_char_boundary(20) && s.starts_with("00") && is_sscc(&s[2..20]) {
        let rest = &s[20..];
        // Only when what follows looks like more GS1 elements (or nothing): a vendor code that
        // happens to start with 00 and 18 digits followed by letters stays as it was
        if rest.is_empty() || rest.starts_with(GS) || rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return s[2..20].to_string();
        }
    }
    s.to_string()
}

/// One bar code on the label.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LabelBarcode {
    /// What the bar code holds. A GS1-128 bar code starts with FNC1 (implied) and has an ASCII
    /// group separator (0x1D) as FNC1 after each variable-length element but the last
    pub data: String,
    /// The line printed under it, e.g. "(00) 112345670000000017"
    pub text: String,
    /// GS1-128 (true) or plain Code 128
    pub gs1: bool,
}

/// The GTIN on the label: (01) when the pallet is one trade unit of the item, (02) with a count
/// (37) of the trade units on it.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelGtin {
    pub ai: &'static str,
    /// 14 digits
    pub gtin: String,
    pub count: Option<i64>,
    pub uom_code: String,
}

/// The item's GTIN for `qty` base units: a unit with a GTIN holding exactly `qty` is the pallet
/// itself (01); otherwise the largest unit with a GTIN that divides `qty` (02 and 37).
pub fn choose_gtin(units: &[ItemUom], qty: i64) -> Option<LabelGtin> {
    if qty <= 0 {
        return None;
    }
    let with: Vec<&ItemUom> = units.iter().filter(|u| u.gtin.as_deref().is_some_and(|g| !g.trim().is_empty()) && u.qty_in_base > 0).collect();
    let pad = |g: &str| format!("{:0>14}", g.trim());
    if let Some(u) = with.iter().find(|u| u.qty_in_base == qty && u.qty_in_base > 1) {
        return Some(LabelGtin { ai: "01", gtin: pad(u.gtin.as_deref().unwrap()), count: None, uom_code: u.uom_code.clone() });
    }
    let mut dividing: Vec<&&ItemUom> = with.iter().filter(|u| qty % u.qty_in_base == 0).collect();
    dividing.sort_by_key(|u| std::cmp::Reverse(u.qty_in_base));
    dividing
        .first()
        .map(|u| LabelGtin { ai: "02", gtin: pad(u.gtin.as_deref().unwrap()), count: Some(qty / u.qty_in_base), uom_code: u.uom_code.clone() })
}

/// A lot code that fits AI (10): 1 to 20 characters of GS1's printable set (no separators).
fn gs1_lot(code: &str) -> Option<&str> {
    let c = code.trim();
    let ok = !c.is_empty() && c.len() <= 20 && c.chars().all(|ch| ch.is_ascii_graphic() && ch != '(' && ch != ')');
    ok.then_some(c)
}

/// The bar codes of a GS1 logistics label: the contents (01 or 02 and 37, 15, 10) when there are
/// any, then the SSCC (00) on its own, as the standard label puts it at the bottom. Fixed-length
/// elements come first so only variable ones need a separator.
pub fn gs1_barcodes(sscc: &str, gtin: Option<&LabelGtin>, lot: Option<&str>, best_by: Option<chrono::NaiveDate>) -> Vec<LabelBarcode> {
    let mut fixed: Vec<(&str, String)> = Vec::new();
    let mut variable: Vec<(&str, String)> = Vec::new();
    if let Some(g) = gtin {
        fixed.push((g.ai, g.gtin.clone()));
        if let Some(n) = g.count {
            variable.push(("37", n.to_string()));
        }
    }
    if let Some(d) = best_by {
        fixed.push(("15", d.format("%y%m%d").to_string()));
    }
    if let Some(l) = lot.and_then(gs1_lot) {
        variable.push(("10", l.to_string()));
    }
    let mut out = Vec::new();
    if !fixed.is_empty() || !variable.is_empty() {
        let mut data = String::new();
        let mut text = String::new();
        for (ai, v) in &fixed {
            data.push_str(ai);
            data.push_str(v);
            text.push_str(&format!("({ai}) {v} "));
        }
        for (i, (ai, v)) in variable.iter().enumerate() {
            data.push_str(ai);
            data.push_str(v);
            if i + 1 < variable.len() {
                data.push(GS);
            }
            text.push_str(&format!("({ai}) {v} "));
        }
        out.push(LabelBarcode { data, text: text.trim_end().to_string(), gs1: true });
    }
    out.push(LabelBarcode { data: format!("00{sscc}"), text: format!("(00) {sscc}"), gs1: true });
    out
}

/// What is on a labelled pallet, by item and lot.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LabelLine {
    pub sku: String,
    pub item_name: Option<String>,
    /// Base units
    pub qty: i64,
    pub lot_code: Option<String>,
    pub best_by: Option<DateTime<Utc>>,
}

/// A pallet's label (design.md §19.4).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PalletLabel {
    pub pallet_id: i64,
    pub load_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    /// PALLET, CASE, TOTE or CARTON
    pub container_type: String,
    /// The pallet's scan code
    pub lpn: String,
    /// The LPN when it is an SSCC-18
    pub sscc: Option<String>,
    /// GS1_128 or CODE128 (CODE128 when the LPN isn't an SSCC)
    pub format: String,
    /// Top to bottom
    pub barcodes: Vec<LabelBarcode>,
    /// The item, when the pallet holds one
    pub sku: Option<String>,
    pub item_name: Option<String>,
    /// 14 digits; with `gtinAi` 01 (the pallet is one trade unit) or 02 (with `count` of them)
    pub gtin: Option<String>,
    pub gtin_ai: Option<String>,
    pub count: Option<i64>,
    pub count_uom: Option<String>,
    /// Base units in all
    pub qty: i64,
    /// E.g. "4 CS" or "2 CS + 3 EA", when the pallet holds one item
    pub qty_display: Option<String>,
    /// When every lot on it has the same one
    pub lot_code: Option<String>,
    pub best_by: Option<DateTime<Utc>>,
    pub lines: Vec<LabelLine>,
    pub warehouse_name: Option<String>,
    pub load_reference: Option<String>,
    pub vendor_name: Option<String>,
    /// The code the new LPN replaced, when it was relabelled now
    pub replaced_code: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LabelDto {
    /// Give the pallet a new LPN even though it has a code (one that won't scan). Without it a
    /// pallet with a code gets its label reprinted.
    #[serde(default)]
    pub replace: bool,
}

async fn setting(conn: &mut SqliteConnection, warehouse_id: Option<i64>, name: &str, default: &str) -> FlowResult<String> {
    let v: Option<String> = query_scalar("SELECT value FROM settings WHERE name = ? AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1")
        .bind(name)
        .bind(warehouse_id.unwrap_or(0))
        .fetch_optional(&mut *conn)
        .await?;
    Ok(v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string()))
}

#[derive(FromRow)]
struct PalletRow {
    id: i64,
    scan_code: Option<String>,
    warehouse_id: Option<i64>,
    load_id: Option<i64>,
    container_type: String,
}

async fn pallet(conn: &mut SqliteConnection, id: i64) -> FlowResult<PalletRow> {
    query_as("SELECT id, scan_code, warehouse_id, load_id, container_type FROM pallets WHERE id = ? AND active")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Pallet {id}")))
}

/// Labels a pallet of a load at the dock: a pallet with no code, or with `replace`, gets its SSCC
/// LPN (the old code stays in `pallets_history`); otherwise its label is reprinted. 404 when the
/// pallet isn't on the load; 409 when another pallet already has the SSCC.
pub async fn label_pallet(conn: &mut SqliteConnection, load_id: i64, pallet_id: i64, dto: &LabelDto, user_id: i64) -> FlowResult<PalletLabel> {
    let p = pallet(conn, pallet_id).await?;
    if p.load_id != Some(load_id) {
        return Err(FlowError::NotFound(format!("Pallet {pallet_id} on load {load_id}")));
    }
    let current = p.scan_code.as_deref().map(str::trim).unwrap_or("").to_string();
    let prefix = setting(conn, p.warehouse_id, "gs1_company_prefix", "0000000").await?;
    let own = sscc(LPN_EXTENSION, &prefix, p.id)?;
    let mut replaced = None;
    let message;
    if current.is_empty() || (dto.replace && current != own) {
        let taken: Option<i64> = query_scalar("SELECT id FROM pallets WHERE scan_code = ? AND active AND id <> ?").bind(&own).bind(p.id).fetch_optional(&mut *conn).await?;
        if let Some(other) = taken {
            return Err(FlowError::Conflict(format!("LPN {own} is already on pallet {other}")));
        }
        query("UPDATE pallets SET scan_code = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(&own).bind(user_id).bind(p.id).execute(&mut *conn).await?;
        message = if current.is_empty() { format!("Pallet labelled {own}") } else { format!("Pallet {current} relabelled {own}") };
        if !current.is_empty() {
            replaced = Some(current);
        }
    } else {
        message = format!("Label for pallet {current}");
    }
    let mut label = pallet_label(conn, p.id).await?;
    label.replaced_code = replaced;
    label.message = message;
    Ok(label)
}

/// The label of a pallet (or any container) as it is: its LPN and what is on it. 400 when it
/// has no code yet (label it at its load first).
pub async fn pallet_label(conn: &mut SqliteConnection, pallet_id: i64) -> FlowResult<PalletLabel> {
    let p = pallet(conn, pallet_id).await?;
    let lpn = p.scan_code.as_deref().map(str::trim).unwrap_or("").to_string();
    if lpn.is_empty() {
        return Err(FlowError::Invalid(format!("Pallet {pallet_id} has no LPN yet: label it at its load")));
    }
    let lines: Vec<LabelLine> = query_as(
        "SELECT l.sku, i.name AS item_name, SUM(l.item_qty) AS qty, NULLIF(TRIM(l.scan_code), '') AS lot_code, l.item_best_by_date AS best_by
         FROM lots l LEFT JOIN items i ON i.sku = l.sku
         WHERE l.pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND l.active AND l.item_qty > 0 AND l.status <> 'REMOVED'
         GROUP BY l.sku, i.name, NULLIF(TRIM(l.scan_code), ''), l.item_best_by_date
         ORDER BY l.sku, lot_code",
    )
    .bind(p.id)
    .fetch_all(&mut *conn)
    .await?;
    let (warehouse_name, load_reference, vendor_name): (Option<String>, Option<String>, Option<String>) = query_as(
        "SELECT w.name, ld.reference_number, v.name
         FROM (SELECT ? AS wid, ? AS lid) x LEFT JOIN warehouses w ON w.id = x.wid LEFT JOIN loads ld ON ld.id = x.lid
         LEFT JOIN companies v ON v.id = ld.vendor_company_id",
    )
    .bind(p.warehouse_id)
    .bind(p.load_id)
    .fetch_one(&mut *conn)
    .await?;

    let qty: i64 = lines.iter().map(|l| l.qty).sum();
    let one_sku = lines.first().map(|l| l.sku.clone()).filter(|s| lines.iter().all(|l| &l.sku == s));
    let one = |f: &dyn Fn(&LabelLine) -> Option<String>| -> Option<String> {
        let first = lines.first().and_then(f);
        (first.is_some() && lines.iter().all(|l| f(l) == first)).then_some(first).flatten()
    };
    let lot_code = one(&|l| l.lot_code.clone());
    let best_by = lines.first().and_then(|l| l.best_by).filter(|d| lines.iter().all(|l| l.best_by == Some(*d)));
    let (units, gtin): (Vec<ItemUom>, Option<LabelGtin>) = match &one_sku {
        Some(sku) => {
            let units = uom::units_for(conn, sku).await?;
            let g = choose_gtin(&units, qty);
            (units, g)
        }
        None => (Vec::new(), None),
    };
    let wanted = setting(conn, p.warehouse_id, "receiving_label_format", format::GS1_128).await?.to_ascii_uppercase();
    let sscc_code = is_sscc(&lpn).then(|| lpn.clone());
    let (fmt, barcodes) = match (&sscc_code, wanted.as_str()) {
        (Some(s), format::GS1_128) => (format::GS1_128, gs1_barcodes(s, gtin.as_ref(), lot_code.as_deref(), best_by.map(|d| d.date_naive()))),
        _ => (format::CODE128, vec![LabelBarcode { data: lpn.clone(), text: lpn.clone(), gs1: false }]),
    };
    Ok(PalletLabel {
        pallet_id: p.id,
        load_id: p.load_id,
        warehouse_id: p.warehouse_id,
        container_type: p.container_type,
        lpn,
        sscc: sscc_code,
        format: fmt.to_string(),
        barcodes,
        item_name: one_sku.as_ref().and_then(|_| lines.first().and_then(|l| l.item_name.clone())),
        qty_display: one_sku.as_ref().map(|_| uom::display(&units, qty)),
        sku: one_sku,
        gtin: gtin.as_ref().map(|g| g.gtin.clone()),
        gtin_ai: gtin.as_ref().map(|g| g.ai.to_string()),
        count: gtin.as_ref().and_then(|g| g.count),
        count_uom: gtin.as_ref().map(|g| g.uom_code.clone()),
        qty,
        lot_code,
        best_by,
        lines,
        warehouse_name,
        load_reference,
        vendor_name,
        replaced_code: None,
        message: String::new(),
    })
}

/// ZPL text that fields can't break: no carets or tildes, at most `max` characters.
fn zpl_text(s: &str, max: usize) -> String {
    s.chars().filter(|c| *c != '^' && *c != '~' && !c.is_control()).take(max).collect()
}

/// The label as ZPL for a 4×6 inch label at 203 dpi (812 × 1218 dots). GS1-128 bar codes use
/// Code 128 in UCC/EAN mode (`^BC…,D`), which puts FNC1 between the elements given in parentheses.
pub fn zpl(label: &PalletLabel) -> String {
    let mut z = String::from("^XA^CI28^PW812^LL1218\n");
    let mut y = 40;
    let mut line = |z: &mut String, text: &str, size: i32| {
        z.push_str(&format!("^FO40,{y}^A0N,{size},{size}^FD{}^FS\n", zpl_text(text, 60)));
        y += size + 14;
    };
    line(&mut z, &format!("FROM {}", label.vendor_name.as_deref().unwrap_or("")), 30);
    line(&mut z, &format!("TO {}", label.warehouse_name.as_deref().unwrap_or("")), 30);
    if let Some(r) = &label.load_reference {
        line(&mut z, &format!("LOAD {r}"), 30);
    }
    match &label.sku {
        Some(sku) => {
            line(&mut z, sku, 64);
            if let Some(n) = &label.item_name {
                line(&mut z, n, 34);
            }
            line(&mut z, &format!("QTY {}", label.qty_display.clone().unwrap_or_else(|| label.qty.to_string())), 44);
        }
        None => line(&mut z, &format!("MIXED: {} ITEMS, {} UNITS", label.lines.len(), label.qty), 44),
    }
    if let Some(l) = &label.lot_code {
        line(&mut z, &format!("LOT {l}"), 34);
    }
    if let Some(d) = label.best_by {
        line(&mut z, &format!("BEST BY {}", d.format("%Y-%m-%d")), 34);
    }
    y += 20;
    for b in &label.barcodes {
        let height = if b.data.starts_with("00") && b.gs1 { 220 } else { 160 };
        if b.gs1 {
            // "(02)…(37)…" lets the printer place FNC1 itself
            let fields: String = b.text.split(' ').collect::<Vec<_>>().chunks(2).map(|c| c.concat()).collect();
            z.push_str(&format!("^FO40,{y}^BY3^BCN,{height},Y,N,N,D^FD{}^FS\n", zpl_text(&fields, 120)));
        } else {
            z.push_str(&format!("^FO40,{y}^BY3^BCN,{height},Y,N,N^FD{}^FS\n", zpl_text(&b.data, 60)));
        }
        y += height + 70;
    }
    z.push_str("^XZ\n");
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn unit(code: &str, qty: i64, gtin: Option<&str>, base: bool) -> ItemUom {
        ItemUom {
            id: 0,
            sku: "S".into(),
            uom_code: code.into(),
            name: None,
            qty_in_base: qty,
            is_base: base,
            gtin: gtin.map(String::from),
            weight: None,
            height: None,
            width: None,
            depth: None,
            is_receiving_default: false,
            is_picking_default: false,
        }
    }

    #[test]
    fn an_sscc_has_its_check_digit_and_scans_of_its_gs1_bar_code_give_it_back() {
        let code = sscc(LPN_EXTENSION, "0614141", 1234).unwrap();
        assert_eq!(code.len(), 18);
        assert!(code.starts_with("10614141"));
        assert!(is_sscc(&code));
        let mut wrong = code.clone();
        wrong.replace_range(17..18, if code.ends_with('0') { "1" } else { "0" });
        assert!(!is_sscc(&wrong));
        // Extension 1, prefix 0614141, serial 123456789
        assert_eq!(sscc(LPN_EXTENSION, "0614141", 123456789).unwrap(), "106141411234567897");
        assert_eq!(lpn_from_scan(&format!("00{code}")), code);
        assert_eq!(lpn_from_scan(&format!("]C100{code}")), code);
        assert_eq!(lpn_from_scan(&format!("00{code}0200614141000011{GS}3740")), code);
        assert_eq!(lpn_from_scan(&format!(" {code} ")), code);
        assert_eq!(lpn_from_scan("P-17"), "P-17");
        assert_eq!(lpn_from_scan(&format!("00{wrong}")), format!("00{wrong}"));
    }

    #[test]
    fn the_gtin_is_the_pallet_itself_or_a_count_of_its_cases() {
        let units = vec![unit("EA", 1, Some("614141000012"), true), unit("CS", 12, Some("10614141000019"), false), unit("PL", 480, Some("20614141000016"), false)];
        assert_eq!(choose_gtin(&units, 480).unwrap(), LabelGtin { ai: "01", gtin: "20614141000016".into(), count: None, uom_code: "PL".into() });
        assert_eq!(choose_gtin(&units, 48).unwrap(), LabelGtin { ai: "02", gtin: "10614141000019".into(), count: Some(4), uom_code: "CS".into() });
        assert_eq!(choose_gtin(&units, 7).unwrap(), LabelGtin { ai: "02", gtin: "00614141000012".into(), count: Some(7), uom_code: "EA".into() });
        let no_each = vec![unit("EA", 1, None, true), unit("CS", 12, Some("10614141000019"), false)];
        assert_eq!(choose_gtin(&no_each, 7), None);
        assert_eq!(choose_gtin(&no_each, 0), None);
    }

    #[test]
    fn the_gs1_data_string_for_each_combination() {
        let s = "106141411234567897";
        let case = LabelGtin { ai: "02", gtin: "10614141000019".into(), count: Some(40), uom_code: "CS".into() };
        let pallet = LabelGtin { ai: "01", gtin: "20614141000016".into(), count: None, uom_code: "PL".into() };
        let date = NaiveDate::from_ymd_opt(2027, 3, 9);
        let sscc_only = LabelBarcode { data: format!("00{s}"), text: format!("(00) {s}"), gs1: true };
        // Only the SSCC
        assert_eq!(gs1_barcodes(s, None, None, None), vec![sscc_only.clone()]);
        // 02 + 37 + 15 + 10: fixed first, a separator between the two variable ones only
        let all = gs1_barcodes(s, Some(&case), Some("L-77"), date);
        assert_eq!(all[0].data, format!("0210614141000019152703093740{GS}10L-77"));
        assert_eq!(all[0].text, "(02) 10614141000019 (15) 270309 (37) 40 (10) L-77");
        assert_eq!(all[1], sscc_only);
        // 02 + 37 alone: no separator at the end
        assert_eq!(gs1_barcodes(s, Some(&case), None, None)[0].data, "02106141410000193740");
        // 01 without a count, with a lot
        assert_eq!(gs1_barcodes(s, Some(&pallet), Some("A1"), None)[0].data, "012061414100001610A1");
        // 01 with a date
        assert_eq!(gs1_barcodes(s, Some(&pallet), None, date)[0].data, "012061414100001615270309");
        // A lot and date without a GTIN (a mixed pallet has neither, but one item without GTINs can)
        assert_eq!(gs1_barcodes(s, None, Some("A1"), date)[0].data, "1527030910A1");
        // A lot that doesn't fit (10) is left out
        assert_eq!(gs1_barcodes(s, None, Some("A lot code that is far too long"), None), vec![sscc_only]);
    }

    #[test]
    fn zpl_uses_ucc_mode_and_drops_control_characters() {
        let s = "106141411234567897".to_string();
        let label = PalletLabel {
            pallet_id: 1, load_id: Some(2), warehouse_id: Some(1), container_type: "PALLET".into(), lpn: s.clone(), sscc: Some(s.clone()),
            format: format::GS1_128.into(), barcodes: gs1_barcodes(&s, None, Some("A1"), None), sku: Some("S^1".into()), item_name: None, gtin: None,
            gtin_ai: None, count: None, count_uom: None, qty: 5, qty_display: Some("5 EA".into()), lot_code: Some("A1".into()), best_by: None, lines: vec![],
            warehouse_name: Some("Fresno".into()), load_reference: Some("PO-1".into()), vendor_name: None, replaced_code: None, message: String::new(),
        };
        let z = zpl(&label);
        assert!(z.starts_with("^XA") && z.trim_end().ends_with("^XZ"), "{z}");
        assert!(z.contains("^BCN,160,Y,N,N,D^FD(10)A1^FS"), "{z}");
        assert!(z.contains(&format!("^BCN,220,Y,N,N,D^FD(00){s}^FS")), "{z}");
        assert!(z.contains("^FDS1^FS"), "the caret is dropped: {z}");
    }
}
