//! The parcel provider (agent_docs/design.md §17.9): rates, labels, voids and the end-of-day
//! manifest from an aggregator, so several carriers come from one integration. EasyPost is the
//! one implementation; tests run it against a mock server, never the real API.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;

use crate::common::FlowError;
use crate::config::ParcelConfig;

/// A ship-from or ship-to address, as the provider takes it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParcelAddress {
    pub name: Option<String>,
    pub street1: Option<String>,
    pub street2: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<String>,
    pub country: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

/// What address validation found.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddressCheck {
    /// The carrier can deliver to it
    pub verified: bool,
    /// Why not, or what was corrected
    pub messages: Vec<String>,
    /// The provider's corrected address, when it differs from the order's
    pub suggested: Option<ParcelAddress>,
}

/// A parcel's outer size in inches and weight in ounces.
#[derive(Debug, Clone, Copy)]
pub struct ParcelSize {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub weight_oz: f64,
}

/// A carrier service's price for the parcel.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    /// The provider's rate id; buy a label with it
    pub id: String,
    pub carrier: String,
    pub service: String,
    pub rate: f64,
    pub currency: String,
    pub delivery_days: Option<i64>,
    pub delivery_date: Option<DateTime<Utc>>,
}

/// The provider's shipment and its rates.
#[derive(Debug, Clone)]
pub struct Quote {
    pub shipment_id: String,
    pub rates: Vec<Rate>,
}

/// A bought label.
#[derive(Debug, Clone)]
pub struct Label {
    pub tracking_number: String,
    pub carrier: String,
    pub service: String,
    pub rate: f64,
    pub currency: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

/// An end-of-day manifest (EasyPost: a scan form) the driver scans at pickup.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub id: String,
    pub url: Option<String>,
}

/// Why a provider call failed.
#[derive(Debug)]
pub enum ProviderError {
    /// The provider refused the request (a 4xx): bad address, weight, rate. The packer can fix it.
    Rejected(String),
    /// The provider failed, timed out or couldn't be reached.
    Unavailable(String),
}

impl From<ProviderError> for FlowError {
    fn from(err: ProviderError) -> Self {
        match err {
            ProviderError::Rejected(m) => FlowError::Invalid(m),
            ProviderError::Unavailable(m) => FlowError::Upstream(m),
        }
    }
}

pub type ProviderResult<T> = Result<T, ProviderError>;

/// A parcel rating and label service.
#[allow(async_fn_in_trait)]
pub trait ParcelProvider {
    /// The name stored on each shipment, e.g. EASYPOST.
    fn name(&self) -> &'static str;
    async fn validate_address(&self, address: &ParcelAddress) -> ProviderResult<AddressCheck>;
    async fn rate(&self, from: &ParcelAddress, to: &ParcelAddress, parcel: ParcelSize, reference: &str) -> ProviderResult<Quote>;
    async fn buy_label(&self, shipment_id: &str, rate_id: &str) -> ProviderResult<Label>;
    async fn void_label(&self, shipment_id: &str) -> ProviderResult<()>;
    async fn end_of_day_manifest(&self, shipment_ids: &[String]) -> ProviderResult<Manifest>;
}

// ------------------------------------------------------------------------------ EasyPost

/// EasyPost's REST API (v2), authenticated with the API key as the basic-auth user.
pub struct EasyPost {
    client: reqwest::Client,
    api_key: String,
    api_url: String,
}

impl EasyPost {
    pub fn new(config: &ParcelConfig) -> ProviderResult<EasyPost> {
        let client = reqwest::Client::builder()
            .timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| ProviderError::Unavailable(format!("EasyPost: {e}")))?;
        Ok(EasyPost { client, api_key: config.api_key.clone(), api_url: config.api_url.clone() })
    }

    async fn post(&self, path: &str, body: Value) -> ProviderResult<Value> {
        let response = self
            .client
            .post(format!("{}{path}", self.api_url))
            .basic_auth(&self.api_key, Some(""))
            .json(&body)
            .send()
            .await
            .map_err(|e| ProviderError::Unavailable(if e.is_timeout() { "EasyPost didn't answer in time; try again".to_string() } else { format!("Couldn't reach EasyPost: {e}") }))?;
        let status = response.status();
        let value: Value = response.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(value);
        }
        let message = error_message(&value).unwrap_or_else(|| format!("answered {status}"));
        if status.is_client_error() && status.as_u16() != 401 && status.as_u16() != 429 {
            Err(ProviderError::Rejected(format!("EasyPost: {message}")))
        } else {
            Err(ProviderError::Unavailable(format!("EasyPost: {message}")))
        }
    }

    /// Downloads a label from the URL EasyPost gives (https, or the API's own host in tests).
    async fn download(&self, url: &str) -> ProviderResult<(String, Vec<u8>)> {
        if !(url.starts_with("https://") || url.starts_with(&self.api_url)) {
            return Err(ProviderError::Unavailable(format!("EasyPost gave a label address that isn't https: {url}")));
        }
        let response = self.client.get(url).send().await.map_err(|e| ProviderError::Unavailable(format!("Couldn't download the label: {e}")))?;
        if !response.status().is_success() {
            return Err(ProviderError::Unavailable(format!("Couldn't download the label: {}", response.status())));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or(v).trim().to_string())
            .unwrap_or_else(|| "application/pdf".to_string());
        let data = response.bytes().await.map_err(|e| ProviderError::Unavailable(format!("Couldn't download the label: {e}")))?;
        Ok((content_type, data.to_vec()))
    }
}

/// EasyPost's `{"error": {"message", "errors": [{"message"}]}}`.
fn error_message(value: &Value) -> Option<String> {
    let error = value.get("error")?;
    let mut message = error.get("message")?.as_str()?.to_string();
    let details: Vec<&str> = error.get("errors").and_then(Value::as_array).map(|e| e.iter().filter_map(|d| d.get("message").and_then(Value::as_str)).collect()).unwrap_or_default();
    if !details.is_empty() {
        message = format!("{message} ({})", details.join("; "));
    }
    Some(message)
}

/// A two-letter country code: addresses often say USA or United States; empty is US.
fn country_code(country: Option<&str>) -> String {
    let c = country.map(str::trim).unwrap_or("").to_uppercase();
    match c.as_str() {
        "" | "USA" | "UNITED STATES" | "UNITED STATES OF AMERICA" => "US".to_string(),
        "CANADA" | "CAN" => "CA".to_string(),
        "MEXICO" | "MEX" => "MX".to_string(),
        _ => c,
    }
}

fn address_json(a: &ParcelAddress) -> Value {
    json!({
        "name": a.name, "street1": a.street1, "street2": a.street2, "city": a.city, "state": a.state,
        "zip": a.zip, "country": country_code(a.country.as_deref()), "phone": a.phone, "email": a.email,
    })
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

fn address_from(v: &Value) -> ParcelAddress {
    ParcelAddress {
        name: text(v, "name"),
        street1: text(v, "street1"),
        street2: text(v, "street2"),
        city: text(v, "city"),
        state: text(v, "state"),
        zip: text(v, "zip"),
        country: text(v, "country"),
        phone: text(v, "phone"),
        email: text(v, "email"),
    }
}

/// EasyPost sends money as strings ("7.58").
fn money(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::String(s) => s.parse().ok(),
        Value::Number(n) => n.as_f64(),
        _ => None,
    }
}

fn parse_rate(r: &Value) -> Option<Rate> {
    Some(Rate {
        id: text(r, "id")?,
        carrier: text(r, "carrier")?,
        service: text(r, "service")?,
        rate: money(r.get("rate"))?,
        currency: text(r, "currency").unwrap_or_else(|| "USD".to_string()),
        delivery_days: r.get("delivery_days").and_then(Value::as_i64),
        delivery_date: text(r, "delivery_date").and_then(|d| DateTime::parse_from_rfc3339(&d).ok().map(|d| d.with_timezone(&Utc))),
    })
}

/// Same address, ignoring case and spacing (a corrected ZIP+4 counts as a change).
fn same_place(a: &ParcelAddress, b: &ParcelAddress) -> bool {
    let norm = |v: &Option<String>| v.as_deref().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    norm(&a.street1) == norm(&b.street1) && norm(&a.street2) == norm(&b.street2) && norm(&a.city) == norm(&b.city) && norm(&a.state) == norm(&b.state) && norm(&a.zip) == norm(&b.zip)
}

impl ParcelProvider for EasyPost {
    fn name(&self) -> &'static str {
        "EASYPOST"
    }

    async fn validate_address(&self, address: &ParcelAddress) -> ProviderResult<AddressCheck> {
        let body = json!({ "address": address_json(address) });
        match self.post("/addresses/create_and_verify", body).await {
            Ok(v) => {
                let found = address_from(v.get("address").unwrap_or(&v));
                let corrected = !same_place(address, &found);
                Ok(AddressCheck {
                    verified: true,
                    messages: if corrected { vec!["The carrier corrected the address".to_string()] } else { vec![] },
                    suggested: corrected.then_some(ParcelAddress { name: address.name.clone(), phone: address.phone.clone(), email: address.email.clone(), ..found }),
                })
            }
            // An address that can't be verified is a finding, not a failure: the packer decides.
            Err(ProviderError::Rejected(m)) => Ok(AddressCheck { verified: false, messages: vec![m], suggested: None }),
            Err(e) => Err(e),
        }
    }

    async fn rate(&self, from: &ParcelAddress, to: &ParcelAddress, parcel: ParcelSize, reference: &str) -> ProviderResult<Quote> {
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let body = json!({ "shipment": {
            "from_address": address_json(from),
            "to_address": address_json(to),
            "parcel": { "length": round(parcel.length), "width": round(parcel.width), "height": round(parcel.height), "weight": round(parcel.weight_oz) },
            "reference": reference,
            "options": { "label_format": "PDF" },
        }});
        let v = self.post("/shipments", body).await?;
        let shipment_id = text(&v, "id").ok_or_else(|| ProviderError::Unavailable("EasyPost: the shipment has no id".to_string()))?;
        let rates: Vec<Rate> = v.get("rates").and_then(Value::as_array).map(|r| r.iter().filter_map(parse_rate).collect()).unwrap_or_default();
        if rates.is_empty() {
            let why: Vec<String> = v.get("messages").and_then(Value::as_array).map(|m| m.iter().filter_map(|m| text(m, "message")).collect()).unwrap_or_default();
            return Err(ProviderError::Rejected(format!("EasyPost has no rates for this parcel{}", if why.is_empty() { String::new() } else { format!(": {}", why.join("; ")) })));
        }
        Ok(Quote { shipment_id, rates })
    }

    async fn buy_label(&self, shipment_id: &str, rate_id: &str) -> ProviderResult<Label> {
        let v = self.post(&format!("/shipments/{shipment_id}/buy"), json!({ "rate": { "id": rate_id } })).await?;
        let tracking_number = text(&v, "tracking_code").ok_or_else(|| ProviderError::Unavailable("EasyPost: the label has no tracking number".to_string()))?;
        let selected = v.get("selected_rate").cloned().unwrap_or(Value::Null);
        let label = v.get("postage_label").cloned().unwrap_or(Value::Null);
        let url = text(&label, "label_pdf_url").or_else(|| text(&label, "label_url")).ok_or_else(|| ProviderError::Unavailable("EasyPost: the label has no file".to_string()))?;
        let (content_type, data) = self.download(&url).await?;
        Ok(Label {
            tracking_number,
            carrier: text(&selected, "carrier").unwrap_or_default(),
            service: text(&selected, "service").unwrap_or_default(),
            rate: money(selected.get("rate")).unwrap_or(0.0),
            currency: text(&selected, "currency").unwrap_or_else(|| "USD".to_string()),
            content_type,
            data,
        })
    }

    async fn void_label(&self, shipment_id: &str) -> ProviderResult<()> {
        let v = self.post(&format!("/shipments/{shipment_id}/refund"), json!({})).await?;
        match text(&v, "refund_status").as_deref() {
            Some("rejected") | Some("not_applicable") => Err(ProviderError::Rejected("EasyPost refused to void the label (the carrier may already have scanned it)".to_string())),
            _ => Ok(()),
        }
    }

    async fn end_of_day_manifest(&self, shipment_ids: &[String]) -> ProviderResult<Manifest> {
        let shipments: Vec<Value> = shipment_ids.iter().map(|id| json!({ "id": id })).collect();
        let v = self.post("/scan_forms", json!({ "shipments": shipments })).await?;
        Ok(Manifest {
            id: text(&v, "id").ok_or_else(|| ProviderError::Unavailable("EasyPost: the scan form has no id".to_string()))?,
            url: text(&v, "form_url"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_and_errors_parse_from_easypost_json() {
        let r = parse_rate(&json!({"id": "rate_1", "carrier": "USPS", "service": "Priority", "rate": "7.58", "currency": "USD", "delivery_days": 2, "delivery_date": "2026-12-15T00:00:00Z"})).unwrap();
        assert_eq!((r.rate, r.delivery_days), (7.58, Some(2)));
        assert!(r.delivery_date.is_some());
        assert!(parse_rate(&json!({"id": "rate_1"})).is_none());
        let e = json!({"error": {"code": "ADDRESS.VERIFY.FAILURE", "message": "Unable to verify address.", "errors": [{"message": "Address not found"}]}});
        assert_eq!(error_message(&e).unwrap(), "Unable to verify address. (Address not found)");
    }

    #[test]
    fn a_corrected_zip_counts_as_a_change_but_case_does_not() {
        let a = ParcelAddress { street1: Some("1 Main St".into()), city: Some("Springfield".into()), state: Some("IL".into()), zip: Some("62701".into()), ..Default::default() };
        let mut b = a.clone();
        b.city = Some("SPRINGFIELD".into());
        assert!(same_place(&a, &b));
        b.zip = Some("62701-1234".into());
        assert!(!same_place(&a, &b));
        assert_eq!((country_code(Some("USA")), country_code(None), country_code(Some("de"))), ("US".to_string(), "US".to_string(), "DE".to_string()));
    }
}
