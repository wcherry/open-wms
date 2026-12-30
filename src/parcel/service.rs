//! Parcel shipping (agent_docs/design.md §17.9): rate shopping for a closed carton, buying and
//! voiding its label, the end-of-day manifest per carrier, and tracking updates.

use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use super::provider::{AddressCheck, EasyPost, ParcelAddress, ParcelProvider, ParcelSize, Rate};
use crate::common::{AppState, FlowError, FlowResult};

/// The configured provider, or 400 when parcel shipping isn't set up.
pub fn provider(app: &AppState) -> FlowResult<EasyPost> {
    let config = app.config.parcel.as_ref().ok_or_else(|| FlowError::Invalid("Parcel shipping isn't set up: set PARCEL_API_KEY in the server's .env".to_string()))?;
    Ok(EasyPost::new(config)?)
}

// ------------------------------------------------------------------------------ choosing a rate

/// A quoted rate and how it fits the order.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RateOption {
    /// The provider's rate id; buy a label with it
    pub id: String,
    pub carrier: String,
    pub service: String,
    pub rate: f64,
    pub currency: String,
    pub delivery_days: Option<i64>,
    pub delivery_date: Option<DateTime<Utc>>,
    /// Null when the order has no requested delivery date, or the carrier gives no date
    pub meets_date: Option<bool>,
    /// The order's service level, if it names one, is this service
    pub matches_service: bool,
}

/// When a rate delivers: its date, else today plus its days.
fn arrives(rate: &Rate, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    rate.delivery_date.or_else(|| rate.delivery_days.map(|d| now + chrono::Duration::days(d)))
}

fn service_matches(rate: &Rate, wanted: &str) -> bool {
    let wanted = wanted.trim().to_lowercase();
    let service = rate.service.to_lowercase();
    service == wanted || format!("{} {}", rate.carrier.to_lowercase(), service) == wanted
}

/// Marks each rate and picks the recommended one:
/// - when the order names a service level, only that service (by service, or "carrier service");
/// - the cheapest whose delivery meets the requested delivery date (by the end of that day);
/// - when none meets it, the soonest to arrive; with no requested date, the cheapest.
///
/// Returns the options (cheapest first) and the recommended rate's id, with a note when the
/// recommendation can't do what the order asks.
pub fn choose(rates: &[Rate], service_level: Option<&str>, deliver_by: Option<DateTime<Utc>>, now: DateTime<Utc>) -> (Vec<RateOption>, Option<String>, Option<String>) {
    let service_level = service_level.map(str::trim).filter(|s| !s.is_empty());
    let by = deliver_by.map(|d| d.date_naive().and_hms_opt(23, 59, 59).unwrap().and_utc());
    let mut options: Vec<RateOption> = rates
        .iter()
        .map(|r| RateOption {
            id: r.id.clone(),
            carrier: r.carrier.clone(),
            service: r.service.clone(),
            rate: r.rate,
            currency: r.currency.clone(),
            delivery_days: r.delivery_days,
            delivery_date: r.delivery_date,
            meets_date: by.and_then(|by| arrives(r, now).map(|a| a <= by)),
            matches_service: service_level.is_none_or(|s| service_matches(r, s)),
        })
        .collect();
    options.sort_by(|a, b| a.rate.total_cmp(&b.rate));

    let mut note = None;
    let mut pool: Vec<&RateOption> = options.iter().filter(|o| o.matches_service).collect();
    if pool.is_empty() {
        note = Some(format!("No rate for the order's service level {}; choose another", service_level.unwrap_or_default()));
        return (options.clone(), None, note);
    }
    if by.is_some() {
        let on_time: Vec<&RateOption> = pool.iter().copied().filter(|o| o.meets_date == Some(true)).collect();
        if on_time.is_empty() {
            note = Some("No rate delivers by the requested date: the soonest is recommended".to_string());
            pool.sort_by_key(|o| (o.delivery_date.or_else(|| o.delivery_days.map(|d| now + chrono::Duration::days(d))).unwrap_or(DateTime::<Utc>::MAX_UTC), (o.rate * 100.0) as i64));
        } else {
            pool = on_time;
        }
    }
    let recommended = pool.first().map(|o| o.id.clone());
    (options.clone(), recommended, note)
}

// ------------------------------------------------------------------------------ shipments

/// A carton's parcel shipment (without the label file).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParcelShipment {
    pub id: i64,
    pub warehouse_id: i64,
    pub carton_id: i64,
    pub sscc: Option<String>,
    pub order_id: i64,
    pub order_number: String,
    pub load_id: Option<i64>,
    pub provider: String,
    /// RATED, LABELED, VOIDED, MANIFESTED or DELIVERED
    pub status: String,
    pub carrier: Option<String>,
    pub service: Option<String>,
    pub rate: Option<f64>,
    pub currency: Option<String>,
    pub delivery_date: Option<DateTime<Utc>>,
    pub tracking_number: Option<String>,
    pub tracking_status: Option<String>,
    pub has_label: bool,
    pub manifest_url: Option<String>,
    pub manifested_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
}

const SHIPMENT_SELECT: &str = "SELECT ps.id, ps.warehouse_id, ps.carton_id, c.scan_code AS sscc, ps.order_id, o.order_number, ps.load_id, ps.provider,
        ps.status, ps.carrier, ps.service, CAST(ps.rate AS REAL) AS rate, ps.currency, ps.delivery_date, ps.tracking_number, ps.tracking_status,
        ps.label_data IS NOT NULL AS has_label, ps.manifest_url, ps.manifested_at, ps.delivered_at, ps.created_at
    FROM parcel_shipments ps JOIN cartons c ON c.id = ps.carton_id JOIN orders o ON o.id = ps.order_id
    WHERE ps.active";

/// Filters for listing parcel shipments.
#[derive(Debug, Clone, Default)]
pub struct ShipmentFilter {
    pub warehouse_id: Option<i64>,
    pub carton_id: Option<i64>,
    pub order_id: Option<i64>,
    pub status: Option<String>,
    pub carrier: Option<String>,
}

/// Labels (not quotes), newest first.
pub async fn find_shipments(conn: &mut SqliteConnection, f: &ShipmentFilter) -> FlowResult<Vec<ParcelShipment>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!(
        "{SHIPMENT_SELECT} AND ps.status <> 'RATED' AND (? IS NULL OR ps.warehouse_id = ?) AND (? IS NULL OR ps.carton_id = ?)
           AND (? IS NULL OR ps.order_id = ?) AND (? IS NULL OR ps.status = ?) AND (? IS NULL OR UPPER(ps.carrier) = UPPER(?))
         ORDER BY ps.id DESC LIMIT 500"
    )))
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(f.carton_id)
    .bind(f.carton_id)
    .bind(f.order_id)
    .bind(f.order_id)
    .bind(&f.status)
    .bind(&f.status)
    .bind(&f.carrier)
    .bind(&f.carrier)
    .fetch_all(&mut *conn)
    .await?)
}

async fn find_shipment(conn: &mut SqliteConnection, id: i64) -> FlowResult<ParcelShipment> {
    let s: Option<ParcelShipment> = query_as(sqlx::AssertSqlSafe(format!("{SHIPMENT_SELECT} AND ps.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    s.ok_or_else(|| FlowError::NotFound(format!("Parcel shipment {id}")))
}

/// The carton's live label (LABELED, MANIFESTED or DELIVERED), if it has one.
async fn live_label(conn: &mut SqliteConnection, carton_id: i64) -> FlowResult<Option<(i64, String, String)>> {
    Ok(query_as("SELECT id, status, provider_shipment_id FROM parcel_shipments WHERE carton_id = ? AND active AND status IN ('LABELED', 'MANIFESTED', 'DELIVERED')")
        .bind(carton_id)
        .fetch_optional(&mut *conn)
        .await?)
}

// ------------------------------------------------------------------------------ rating

/// What a parcel needs from the carton, its order and its warehouse.
#[derive(FromRow)]
struct CartonParcel {
    warehouse_id: i64,
    order_id: i64,
    order_number: String,
    status: String,
    scan_code: Option<String>,
    weight: Option<f64>,
    length: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    service_level: Option<String>,
    requested_delivery_date: Option<DateTime<Utc>>,
    to_name: Option<String>,
    to_street1: Option<String>,
    to_street2: Option<String>,
    to_city: Option<String>,
    to_state: Option<String>,
    to_zip: Option<String>,
    to_country: Option<String>,
    to_phone: Option<String>,
    to_email: Option<String>,
    from_name: Option<String>,
    from_street1: Option<String>,
    from_street2: Option<String>,
    from_city: Option<String>,
    from_state: Option<String>,
    from_zip: Option<String>,
    from_country: Option<String>,
    from_phone: Option<String>,
}

async fn carton_parcel(conn: &mut SqliteConnection, carton_id: i64) -> FlowResult<CartonParcel> {
    let c: Option<CartonParcel> = query_as(
        "SELECT c.warehouse_id, c.order_id, o.order_number, c.status, c.scan_code, CAST(c.weight AS REAL) AS weight,
            CAST(c.length AS REAL) AS length, CAST(c.width AS REAL) AS width, CAST(c.height AS REAL) AS height,
            o.service_level, o.requested_delivery_date,
            o.ship_to_name AS to_name, o.ship_to_address1 AS to_street1, o.ship_to_address2 AS to_street2, o.ship_to_city AS to_city,
            o.ship_to_state AS to_state, o.ship_to_postal_code AS to_zip, o.ship_to_country AS to_country, o.ship_to_phone AS to_phone,
            o.ship_to_email AS to_email,
            w.name AS from_name, a.street1 AS from_street1, a.street2 AS from_street2, a.city AS from_city, a.state AS from_state,
            a.postal_code AS from_zip, a.country AS from_country, a.contact_phone AS from_phone
         FROM cartons c JOIN orders o ON o.id = c.order_id JOIN warehouses w ON w.id = c.warehouse_id
         LEFT JOIN addresses a ON a.id = w.address_id
         WHERE c.id = ? AND c.active",
    )
    .bind(carton_id)
    .fetch_optional(&mut *conn)
    .await?;
    c.ok_or_else(|| FlowError::NotFound(format!("Carton {carton_id}")))
}

/// Ounces per unit of `parcel_weight_unit`.
fn ounces_per(unit: &str) -> f64 {
    match unit {
        "OZ" => 1.0,
        "KG" => 35.273_962,
        "G" => 0.035_273_962,
        _ => 16.0,
    }
}

/// Inches per unit of `parcel_length_unit`.
fn inches_per(unit: &str) -> f64 {
    if unit == "CM" { 1.0 / 2.54 } else { 1.0 }
}

/// Rates for a closed carton.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RateQuote {
    pub carton_id: i64,
    /// The quote; buy a label with one of its rates
    pub parcel_shipment_id: i64,
    pub address: AddressCheck,
    /// Cheapest first
    pub rates: Vec<RateOption>,
    pub recommended_rate_id: Option<String>,
    /// Why the recommendation can't do what the order asks
    pub note: Option<String>,
    pub service_level: Option<String>,
    pub requested_delivery_date: Option<DateTime<Utc>>,
}

/// Validates the ship-to address, then rates the carton. 409 when the carton already has a
/// label or isn't closed; 400 when it has no weight or size.
pub async fn quote(app: &AppState, carton_id: i64, user_id: i64) -> FlowResult<RateQuote> {
    let provider = provider(app)?;
    let mut conn = app.pool.acquire().await?;
    let c = carton_parcel(&mut conn, carton_id).await?;
    if c.status != "CLOSED" {
        return Err(FlowError::Conflict(format!("Carton {} is {}: close it before rating it", c.scan_code.as_deref().unwrap_or("?"), c.status)));
    }
    if let Some((_, s, _)) = live_label(&mut conn, carton_id).await? {
        return Err(FlowError::Conflict(format!("Carton {} already has a label ({s}): void it first", c.scan_code.as_deref().unwrap_or("?"))));
    }
    let (Some(weight), Some(length), Some(width), Some(height)) = (c.weight, c.length, c.width, c.height) else {
        return Err(FlowError::Invalid("The carton has no weight or size: close it with both".to_string()));
    };
    drop(conn);

    let to = ParcelAddress {
        name: c.to_name.clone(),
        street1: c.to_street1.clone(),
        street2: c.to_street2.clone(),
        city: c.to_city.clone(),
        state: c.to_state.clone(),
        zip: c.to_zip.clone(),
        country: c.to_country.clone(),
        phone: c.to_phone.clone(),
        email: c.to_email.clone(),
    };
    if to.street1.is_none() || to.city.is_none() || to.zip.is_none() {
        return Err(FlowError::Invalid(format!("Order {} has no complete ship-to address", c.order_number)));
    }
    let from = ParcelAddress {
        name: c.from_name.clone(),
        street1: c.from_street1.clone(),
        street2: c.from_street2.clone(),
        city: c.from_city.clone(),
        state: c.from_state.clone(),
        zip: c.from_zip.clone(),
        country: c.from_country.clone(),
        phone: c.from_phone.clone(),
        email: None,
    };
    if from.street1.is_none() {
        return Err(FlowError::Invalid("The warehouse has no address to ship from".to_string()));
    }
    let size = ParcelSize {
        length: length * inches_per(&app.get_setting_as_string_or_default(c.warehouse_id, "parcel_length_unit", "IN")),
        width: width * inches_per(&app.get_setting_as_string_or_default(c.warehouse_id, "parcel_length_unit", "IN")),
        height: height * inches_per(&app.get_setting_as_string_or_default(c.warehouse_id, "parcel_length_unit", "IN")),
        weight_oz: weight * ounces_per(&app.get_setting_as_string_or_default(c.warehouse_id, "parcel_weight_unit", "LB")),
    };

    let address = provider.validate_address(&to).await?;
    // Rate the corrected address when the provider offers one.
    let rate_to = address.suggested.clone().unwrap_or(to);
    let reference = c.scan_code.clone().unwrap_or_else(|| format!("{}-{carton_id}", c.order_number));
    let q = provider.rate(&from, &rate_to, size, &reference).await?;
    let (rates, recommended, note) = choose(&q.rates, c.service_level.as_deref(), c.requested_delivery_date, Utc::now());

    let mut trans = crate::db::begin_write(&app.pool).await?;
    query("UPDATE parcel_shipments SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE carton_id = ? AND status = 'RATED' AND active")
        .bind(user_id)
        .bind(carton_id)
        .execute(&mut *trans)
        .await?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO parcel_shipments (warehouse_id, carton_id, order_id, provider, provider_shipment_id, status, rates, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, 'RATED', ?, ?, ?) RETURNING id",
    )
    .bind(c.warehouse_id)
    .bind(carton_id)
    .bind(c.order_id)
    .bind(provider.name())
    .bind(&q.shipment_id)
    .bind(serde_json::to_string(&q.rates).expect("rates serialize"))
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    trans.commit().await?;

    Ok(RateQuote {
        carton_id,
        parcel_shipment_id: id,
        address,
        rates,
        recommended_rate_id: recommended,
        note,
        service_level: c.service_level,
        requested_delivery_date: c.requested_delivery_date,
    })
}

// ------------------------------------------------------------------------------ labels

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuyLabelDto {
    /// One of the rates of the carton's latest quote
    pub rate_id: String,
}

/// Buys the label at a quoted rate: stores it, and sets the carton's tracking number.
pub async fn buy(app: &AppState, carton_id: i64, dto: &BuyLabelDto, user_id: i64) -> FlowResult<ParcelShipment> {
    let provider = provider(app)?;
    let mut conn = app.pool.acquire().await?;
    if let Some((_, s, _)) = live_label(&mut conn, carton_id).await? {
        return Err(FlowError::Conflict(format!("The carton already has a label ({s}): void it first")));
    }
    let quoted: Option<(i64, String, String)> = query_as(
        "SELECT id, provider_shipment_id, rates FROM parcel_shipments WHERE carton_id = ? AND active AND status = 'RATED' ORDER BY id DESC LIMIT 1",
    )
    .bind(carton_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (id, shipment_id, rates) = quoted.ok_or_else(|| FlowError::Invalid("Rate the carton first".to_string()))?;
    let rates: Vec<Rate> = serde_json::from_str(&rates).unwrap_or_default();
    if !rates.iter().any(|r| r.id == dto.rate_id) {
        return Err(FlowError::Invalid(format!("{} isn't one of the carton's rates: rate it again", dto.rate_id)));
    }
    let carton_status: String = query_scalar("SELECT status FROM cartons WHERE id = ?").bind(carton_id).fetch_one(&mut *conn).await?;
    if carton_status != "CLOSED" {
        return Err(FlowError::Conflict(format!("The carton is {carton_status}")));
    }
    drop(conn);

    let label = provider.buy_label(&shipment_id, &dto.rate_id).await?;
    let delivery = rates.iter().find(|r| r.id == dto.rate_id).and_then(|r| arrives(r, Utc::now()));

    let mut trans = crate::db::begin_write(&app.pool).await?;
    query(
        "UPDATE parcel_shipments SET status = 'LABELED', rate_id = ?, carrier = ?, service = ?, rate = ?, currency = ?, delivery_date = ?,
            tracking_number = ?, label_content_type = ?, label_data = ?, load_id = (SELECT load_id FROM cartons WHERE id = carton_id),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(&dto.rate_id)
    .bind(&label.carrier)
    .bind(&label.service)
    .bind(label.rate)
    .bind(&label.currency)
    .bind(delivery)
    .bind(&label.tracking_number)
    .bind(&label.content_type)
    .bind(&label.data)
    .bind(user_id)
    .bind(id)
    .execute(&mut *trans)
    .await?;
    query("UPDATE cartons SET tracking_number = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(&label.tracking_number)
        .bind(user_id)
        .bind(carton_id)
        .execute(&mut *trans)
        .await?;
    let shipment = find_shipment(&mut trans, id).await?;
    trans.commit().await?;
    Ok(shipment)
}

/// Voids the carton's label with the provider (a refund of the postage), and clears the
/// carton's tracking number. 409 once it is manifested or delivered.
pub async fn void(app: &AppState, carton_id: i64, user_id: i64) -> FlowResult<ParcelShipment> {
    let provider = provider(app)?;
    let mut conn = app.pool.acquire().await?;
    let (id, s, shipment_id) = live_label(&mut conn, carton_id).await?.ok_or_else(|| FlowError::NotFound(format!("A label on carton {carton_id}")))?;
    if s != "LABELED" {
        return Err(FlowError::Conflict(format!("The label is {s}: it can't be voided")));
    }
    drop(conn);
    provider.void_label(&shipment_id).await?;
    let mut trans = crate::db::begin_write(&app.pool).await?;
    query("UPDATE parcel_shipments SET status = 'VOIDED', voided_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(id)
        .execute(&mut *trans)
        .await?;
    query("UPDATE cartons SET tracking_number = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(carton_id)
        .execute(&mut *trans)
        .await?;
    let shipment = find_shipment(&mut trans, id).await?;
    trans.commit().await?;
    Ok(shipment)
}

/// The carton's live label file: (content type, bytes).
pub async fn label_file(conn: &mut SqliteConnection, carton_id: i64) -> FlowResult<(String, Vec<u8>)> {
    let label: Option<(Option<String>, Option<Vec<u8>>)> = query_as(
        "SELECT label_content_type, label_data FROM parcel_shipments WHERE carton_id = ? AND active AND status IN ('LABELED', 'MANIFESTED', 'DELIVERED')",
    )
    .bind(carton_id)
    .fetch_optional(&mut *conn)
    .await?;
    match label {
        Some((t, Some(data))) => Ok((t.unwrap_or_else(|| "application/pdf".to_string()), data)),
        _ => Err(FlowError::NotFound(format!("A label on carton {carton_id}"))),
    }
}

// ------------------------------------------------------------------------------ manifest

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ManifestDto {
    pub warehouse_id: i64,
    /// As on the labels, e.g. USPS or UPS
    pub carrier: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParcelManifest {
    pub carrier: String,
    pub count: i64,
    pub manifest_id: String,
    /// The form the driver scans, from the provider
    pub manifest_url: Option<String>,
    pub tracking_numbers: Vec<String>,
}

/// Closes out the day for a carrier: every LABELED parcel of the warehouse goes on one
/// manifest and becomes MANIFESTED. 400 when there is none.
pub async fn manifest(app: &AppState, dto: &ManifestDto, user_id: i64) -> FlowResult<ParcelManifest> {
    let provider = provider(app)?;
    let mut conn = app.pool.acquire().await?;
    let labeled: Vec<(i64, String, Option<String>, String)> = query_as(
        "SELECT id, provider_shipment_id, tracking_number, carrier FROM parcel_shipments
         WHERE active AND status = 'LABELED' AND warehouse_id = ? AND UPPER(carrier) = UPPER(?) ORDER BY id",
    )
    .bind(dto.warehouse_id)
    .bind(dto.carrier.trim())
    .fetch_all(&mut *conn)
    .await?;
    if labeled.is_empty() {
        return Err(FlowError::Invalid(format!("No {} labels to manifest in this warehouse", dto.carrier.trim())));
    }
    drop(conn);
    let ids: Vec<String> = labeled.iter().map(|l| l.1.clone()).collect();
    let m = provider.end_of_day_manifest(&ids).await?;
    let mut trans = crate::db::begin_write(&app.pool).await?;
    for (id, ..) in &labeled {
        query("UPDATE parcel_shipments SET status = 'MANIFESTED', manifest_id = ?, manifest_url = ?, manifested_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(&m.id)
            .bind(&m.url)
            .bind(user_id)
            .bind(id)
            .execute(&mut *trans)
            .await?;
    }
    trans.commit().await?;
    Ok(ParcelManifest {
        carrier: labeled[0].3.clone(),
        count: labeled.len() as i64,
        manifest_id: m.id,
        manifest_url: m.url,
        tracking_numbers: labeled.into_iter().filter_map(|l| l.2).collect(),
    })
}

// ------------------------------------------------------------------------------ tracking

/// EasyPost's signature header: `hmac-sha256-hex=` and the hex HMAC-SHA256 of the body.
pub const SIGNATURE_HEADER: &str = "X-Hmac-Signature";

/// Checks a tracking webhook's signature in constant time.
pub fn signature_ok(secret: &str, body: &[u8], header: &str) -> bool {
    let Some(hex_sig) = header.trim().strip_prefix("hmac-sha256-hex=") else { return false };
    let Ok(sig) = hex::decode(hex_sig) else { return false };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(body);
    mac.verify_slice(&sig).is_ok()
}

/// A parcel the carrier delivered, for the `parcel.delivered` event.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeliveredParcel {
    pub carton_id: i64,
    pub sscc: Option<String>,
    pub order_id: i64,
    pub order_number: String,
    pub carrier: Option<String>,
    pub tracking_number: Option<String>,
    pub delivered_at: Option<DateTime<Utc>>,
}

/// Applies a tracker update (`{"result": {"tracking_code", "status"}}`): stores the status, and
/// on `delivered` marks the parcel DELIVERED. Returns the parcel when it was just delivered;
/// unknown tracking numbers are ignored.
pub async fn track(conn: &mut SqliteConnection, body: &serde_json::Value) -> FlowResult<Option<DeliveredParcel>> {
    let result = body.get("result").unwrap_or(body);
    let tracking = result.get("tracking_code").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
    let tracking_status = result.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");
    let Some(tracking) = tracking else { return Ok(None) };
    let found: Option<(i64, String)> = query_as(
        "SELECT id, status FROM parcel_shipments WHERE tracking_number = ? AND active AND status IN ('LABELED', 'MANIFESTED', 'DELIVERED') ORDER BY id DESC LIMIT 1",
    )
    .bind(tracking)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((id, current)) = found else { return Ok(None) };
    let delivered = tracking_status == "delivered" && current != "DELIVERED";
    query(
        "UPDATE parcel_shipments SET tracking_status = ?,
            status = CASE WHEN ? THEN 'DELIVERED' ELSE status END,
            delivered_at = CASE WHEN ? THEN CURRENT_TIMESTAMP ELSE delivered_at END,
            updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(tracking_status.chars().take(32).collect::<String>())
    .bind(delivered)
    .bind(delivered)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    if !delivered {
        return Ok(None);
    }
    let s = find_shipment(conn, id).await?;
    Ok(Some(DeliveredParcel {
        carton_id: s.carton_id,
        sscc: s.sscc,
        order_id: s.order_id,
        order_number: s.order_number,
        carrier: s.carrier,
        tracking_number: s.tracking_number,
        delivered_at: s.delivered_at,
    }))
}

/// The carrier and service of a carton's live label, for the ship confirmation.
pub async fn carton_service(conn: &mut SqliteConnection, carton_id: i64) -> FlowResult<Option<(Option<String>, Option<String>)>> {
    Ok(query_as("SELECT carrier, service FROM parcel_shipments WHERE carton_id = ? AND active AND status IN ('LABELED', 'MANIFESTED', 'DELIVERED')")
        .bind(carton_id)
        .fetch_optional(&mut *conn)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(id: &str, service: &str, price: f64, days: i64) -> Rate {
        Rate { id: id.into(), carrier: "USPS".into(), service: service.into(), rate: price, currency: "USD".into(), delivery_days: Some(days), delivery_date: None }
    }

    #[test]
    fn the_cheapest_rate_that_arrives_in_time_is_recommended() {
        let now = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z").unwrap().with_timezone(&Utc);
        let rates = vec![rate("ground", "GroundAdvantage", 5.0, 5), rate("priority", "Priority", 8.0, 2), rate("express", "Express", 30.0, 1)];
        // No date: the cheapest.
        assert_eq!(choose(&rates, None, None, now).1.as_deref(), Some("ground"));
        // Due in 3 days: Priority is the cheapest on time; Ground is late.
        let (options, best, note) = choose(&rates, None, Some(now + chrono::Duration::days(3)), now);
        assert_eq!(best.as_deref(), Some("priority"));
        assert!(note.is_none());
        assert_eq!(options.iter().find(|o| o.id == "ground").unwrap().meets_date, Some(false));
        // Due today: nothing arrives in time, so the soonest, with a note.
        let (_, best, note) = choose(&rates, None, Some(now), now);
        assert_eq!(best.as_deref(), Some("express"));
        assert!(note.is_some());
        // A named service level wins over price, matched by "carrier service" too.
        assert_eq!(choose(&rates, Some("usps express"), None, now).1.as_deref(), Some("express"));
        let (_, best, note) = choose(&rates, Some("Overnight"), None, now);
        assert!(best.is_none() && note.is_some());
    }

    #[test]
    fn webhook_signatures_must_match_the_body() {
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
        mac.update(b"{}");
        let good = format!("hmac-sha256-hex={}", hex::encode(mac.finalize().into_bytes()));
        assert!(signature_ok("secret", b"{}", &good));
        assert!(!signature_ok("secret", b"{ }", &good));
        assert!(!signature_ok("other", b"{}", &good));
        assert!(!signature_ok("secret", b"{}", "sha256=00"));
    }

    #[test]
    fn units_convert_to_ounces_and_inches() {
        assert_eq!(ounces_per("LB"), 16.0);
        assert!((ounces_per("KG") - 35.27).abs() < 0.01);
        assert!((10.0 * inches_per("CM") - 3.937).abs() < 0.001);
    }
}
