use chrono::{DateTime, NaiveTime, Utc};
use serde::{self, Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobileTimecardDto {
    pub monday: Vec<MobilePunchTimeDto>,
    pub tuesday: Vec<MobilePunchTimeDto>,
    pub wenesday: Vec<MobilePunchTimeDto>,
    pub thursday: Vec<MobilePunchTimeDto>,
    pub friday: Vec<MobilePunchTimeDto>,
    pub saturday: Vec<MobilePunchTimeDto>,
    pub sunday: Vec<MobilePunchTimeDto>,
    pub normal_hours: f64,
    pub overtime_hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobilePunchTimeDto {
    pub clock_in: NaiveTime, //DateTime<Utc>,
    pub clock_out: Option<NaiveTime>,//Option<DateTime<Utc>>,
    pub hours: f32,
}