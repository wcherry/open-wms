use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

/// What an exception is about. Stored as `exceptions.code`; the numbers never change
/// (agent_docs/design.md §14.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ExceptionCode {
    /// A lot is past, or close to, its best-by date (`ref_id` = lot id).
    LotExpiry = 1,
    /// A load is late arriving or late finishing loading (`ref_id` = load id).
    LoadOverdue = 2,
    /// No dock was free for a new load (`ref_id` = load id).
    NoDockAvailable = 3,
    /// No storage location can take a received pallet (`ref_id` = pallet id).
    NoStorageAvailable = 4,
    /// An item's stock in a warehouse is below its safety stock (`ref_id` = item id).
    LowStock = 5,
    /// A lot is stored somewhere outside its item's temperature range (`ref_id` = lot id).
    TemperatureMismatch = 6,
    /// A worker didn't clock in for a scheduled shift (`ref_id` = shift_workers id).
    MissedClockIn = 7,
    /// More than one load is at a dock at once (`ref_id` = dock id).
    DockOverCapacity = 8,
    /// A load has waited at its dock without unloading or loading starting (`ref_id` = load id).
    DockIdle = 9,
    /// A pallet was received but not put away in time (`ref_id` = pallet id).
    NotPutAway = 10,
    /// A load is due soon with no pallets (receiving) or no lines (shipping) (`ref_id` = load id).
    EmptyLoad = 11,
    /// A cycle count found different quantities than the system holds (`ref_id` = cycle count id).
    CycleCountVariance = 12,
    /// An order hasn't shipped by its requested ship date (`ref_id` = order id).
    OrderLate = 13,
    /// A picker found less than a pick task asked for (`ref_id` = work task id).
    ShortPick = 14,
    /// A released wave isn't picked within `wave_risk_margin_min` of its cutoff (`ref_id` = wave id).
    WaveAtRisk = 15,
    /// Cross-docked stock has sat in a cross-dock lane longer than `cross_dock_stale_hours` (`ref_id` = lot id).
    CrossDockStale = 16,
    /// A lot's inventory ledger doesn't add up to its quantity on hand (`ref_id` = lot id).
    LedgerMismatch = 17,
    /// A stock adjustment waits for a second person's approval (`ref_id` = adjustment id).
    AdjustmentApproval = 18,
    /// A pending pick is on stock that has since been put on hold (`ref_id` = pick id).
    PickOnHeldStock = 19,
    /// A lot has waited for its QC inspection longer than `qc_overdue_hours` (`ref_id` = hold id).
    QcOverdue = 20,
    /// A transfer is still in transit past its expected date plus `transfer_overdue_grace_hours` (`ref_id` = transfer id).
    TransferOverdue = 21,
    /// A return arrived without an RMA: refused, or an RMA made at the dock (`ref_id` = return arrival id; design.md §18.1).
    UnauthorizedReturn = 22,
    /// A returned lot has waited for its disposition longer than `return_disposition_overdue_hours` (`ref_id` = lot id; §18.2).
    ReturnNotDispositioned = 23,
    /// Stock to go back to its vendor has waited longer than `rtv_pending_days` (`ref_id` = lot id; §18.3).
    RtvPendingStale = 24,
    /// Recalled stock was moved somewhere other than quarantine (`ref_id` = lot id; §18.4). A guard.
    RecallStockMoved = 25,
    /// A booked truck hasn't arrived `appointment_no_show_min` after its appointment (`ref_id` = appointment id; design.md §19.1).
    AppointmentNoShow = 26,
    /// A completed receiving load's receipt differed from its ASN beyond tolerance (`ref_id` = load id; design.md §19.2).
    ReceiptDiscrepancy = 27,
    /// Stock arrived damaged and is on a DAMAGE hold (`ref_id` = the damaged lot's id; design.md §19.2).
    DamagedOnReceipt = 28,
    /// A trailer has been in the yard past its carrier's free time with loads not finished (`ref_id` = trailer id; design.md §19.3).
    TrailerDetention = 29,
    /// A storage region's positions or cube used is above `space_alert_pct` at the daily snapshot
    /// (`ref_id` = the region's first location; design.md §20.2).
    RegionNearlyFull = 30,
    TaskStalled = 31,
    /// A worker is clocked in with nothing going on for `worker_idle_minutes` (`ref_id` = user id; design.md §21.2).
    WorkerIdle = 32,
    /// A recall was activated: stock in the warehouse is held (`ref_id` = recall id; §18.4).
    RecallActivated = 33,
    /// A KPI was worse than its warning level (else its target) for a day; `ref_id` is yyyymmdd × 100 + the KPI's number
    KpiBelowTarget = 34,
}

impl ExceptionCode {
    pub const ALL: [ExceptionCode; 34] = [
        Self::LotExpiry,
        Self::LoadOverdue,
        Self::NoDockAvailable,
        Self::NoStorageAvailable,
        Self::LowStock,
        Self::TemperatureMismatch,
        Self::MissedClockIn,
        Self::DockOverCapacity,
        Self::DockIdle,
        Self::NotPutAway,
        Self::EmptyLoad,
        Self::CycleCountVariance,
        Self::OrderLate,
        Self::ShortPick,
        Self::WaveAtRisk,
        Self::CrossDockStale,
        Self::LedgerMismatch,
        Self::AdjustmentApproval,
        Self::PickOnHeldStock,
        Self::QcOverdue,
        Self::TransferOverdue,
        Self::UnauthorizedReturn,
        Self::ReturnNotDispositioned,
        Self::RtvPendingStale,
        Self::RecallStockMoved,
        Self::AppointmentNoShow,
        Self::ReceiptDiscrepancy,
        Self::DamagedOnReceipt,
        Self::TrailerDetention,
        Self::RegionNearlyFull,
        Self::TaskStalled,
        Self::WorkerIdle,
        Self::RecallActivated,
        Self::KpiBelowTarget,
    ];

    pub fn from_i32(code: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| *c as i32 == code)
    }

    /// A stable name, e.g. `LOW_STOCK`.
    pub fn name(self) -> &'static str {
        match self {
            Self::LotExpiry => "LOT_EXPIRY",
            Self::LoadOverdue => "LOAD_OVERDUE",
            Self::NoDockAvailable => "NO_DOCK_AVAILABLE",
            Self::NoStorageAvailable => "NO_STORAGE_AVAILABLE",
            Self::LowStock => "LOW_STOCK",
            Self::TemperatureMismatch => "TEMPERATURE_MISMATCH",
            Self::MissedClockIn => "MISSED_CLOCK_IN",
            Self::DockOverCapacity => "DOCK_OVER_CAPACITY",
            Self::DockIdle => "DOCK_IDLE",
            Self::NotPutAway => "NOT_PUT_AWAY",
            Self::EmptyLoad => "EMPTY_LOAD",
            Self::CycleCountVariance => "CYCLE_COUNT_VARIANCE",
            Self::OrderLate => "ORDER_LATE",
            Self::ShortPick => "SHORT_PICK",
            Self::WaveAtRisk => "WAVE_AT_RISK",
            Self::CrossDockStale => "CROSS_DOCK_STALE",
            Self::LedgerMismatch => "LEDGER_MISMATCH",
            Self::AdjustmentApproval => "ADJUSTMENT_APPROVAL",
            Self::PickOnHeldStock => "PICK_ON_HELD_STOCK",
            Self::QcOverdue => "QC_OVERDUE",
            Self::TransferOverdue => "TRANSFER_OVERDUE",
            Self::UnauthorizedReturn => "UNAUTHORIZED_RETURN",
            Self::ReturnNotDispositioned => "RETURN_NOT_DISPOSITIONED",
            Self::RtvPendingStale => "RTV_PENDING_STALE",
            Self::RecallStockMoved => "RECALL_STOCK_MOVED",
            Self::RecallActivated => "RECALL_ACTIVATED",
            Self::KpiBelowTarget => "KPI_BELOW_TARGET",
            Self::AppointmentNoShow => "APPOINTMENT_NO_SHOW",
            Self::ReceiptDiscrepancy => "RECEIPT_DISCREPANCY",
            Self::DamagedOnReceipt => "DAMAGED_ON_RECEIPT",
            Self::TrailerDetention => "TRAILER_DETENTION",
            Self::RegionNearlyFull => "REGION_NEARLY_FULL",
            Self::TaskStalled => "TASK_STALLED",
            Self::WorkerIdle => "WORKER_IDLE",
        }
    }

    /// What the exception means, for people.
    pub fn description(self) -> &'static str {
        match self {
            Self::LotExpiry => "A lot is past or close to its best-by date",
            Self::LoadOverdue => "A load is late",
            Self::NoDockAvailable => "No dock was free for a load",
            Self::NoStorageAvailable => "No storage location fits a received pallet",
            Self::LowStock => "Stock is below the item's safety stock",
            Self::TemperatureMismatch => "A lot is stored outside its temperature range",
            Self::MissedClockIn => "A worker didn't clock in for a scheduled shift",
            Self::DockOverCapacity => "More than one load is at a dock",
            Self::DockIdle => "A load is waiting at its dock",
            Self::NotPutAway => "A received pallet hasn't been put away",
            Self::EmptyLoad => "A load is due with nothing on it",
            Self::CycleCountVariance => "A cycle count found different quantities",
            Self::OrderLate => "An order hasn't shipped by its requested ship date",
            Self::ShortPick => "A picker found less than the pick asked for",
            Self::WaveAtRisk => "A released wave may not be picked by its cutoff",
            Self::CrossDockStale => "Cross-docked stock is waiting too long in its lane",
            Self::LedgerMismatch => "A lot's inventory ledger doesn't match its quantity",
            Self::AdjustmentApproval => "A stock adjustment waits for approval",
            Self::PickOnHeldStock => "A pending pick is on stock that is on hold",
            Self::QcOverdue => "A lot has waited too long for its QC inspection",
            Self::TransferOverdue => "A transfer between warehouses is late",
            Self::UnauthorizedReturn => "A return arrived without an RMA",
            Self::ReturnNotDispositioned => "A returned lot is waiting too long for its disposition",
            Self::RtvPendingStale => "Stock to go back to its vendor is waiting too long",
            Self::RecallStockMoved => "Recalled stock was moved somewhere other than quarantine",
            Self::RecallActivated => "A recall was activated: stock is held",
            Self::KpiBelowTarget => "A KPI was worse than its target for a day",
            Self::AppointmentNoShow => "A booked truck didn't arrive for its dock appointment",
            Self::ReceiptDiscrepancy => "A receipt differed from what the ASN said",
            Self::DamagedOnReceipt => "Stock arrived damaged",
            Self::TrailerDetention => "A trailer has waited in the yard past its carrier's free time",
            Self::RegionNearlyFull => "A storage region is nearly full, by positions or by volume",
            Self::TaskStalled => "A task has been in progress far longer than it should take",
            Self::WorkerIdle => "A worker is clocked in with no task, activity or scan for a while",
        }
    }

    /// What `ref_id` points at.
    pub fn ref_kind(self) -> &'static str {
        match self {
            Self::LotExpiry
            | Self::TemperatureMismatch
            | Self::LedgerMismatch
            | Self::CrossDockStale
            | Self::DamagedOnReceipt
            | Self::ReturnNotDispositioned
            | Self::RtvPendingStale
            | Self::RecallStockMoved => "LOT",
            Self::UnauthorizedReturn => "RETURN_ARRIVAL",
            Self::RecallActivated => "RECALL",
            Self::KpiBelowTarget => "KPI",
            Self::LoadOverdue | Self::NoDockAvailable | Self::DockIdle | Self::EmptyLoad | Self::ReceiptDiscrepancy => "LOAD",
            Self::NoStorageAvailable | Self::NotPutAway => "PALLET",
            Self::LowStock => "ITEM",
            Self::MissedClockIn => "SHIFT_ASSIGNMENT",
            Self::DockOverCapacity => "DOCK",
            Self::CycleCountVariance => "CYCLE_COUNT",
            Self::OrderLate => "ORDER",
            Self::ShortPick => "WORK_TASK",
            Self::WaveAtRisk => "WAVE",
            Self::AdjustmentApproval => "ADJUSTMENT",
            Self::PickOnHeldStock => "PICK",
            Self::QcOverdue => "HOLD",
            Self::TransferOverdue => "TRANSFER",
            Self::AppointmentNoShow => "APPOINTMENT",
            Self::TrailerDetention => "TRAILER",
            Self::RegionNearlyFull => "REGION",
            Self::TaskStalled => "TASK",
            Self::WorkerIdle => "USER",
        }
    }
}

/// An exception code, for the API (`GET /exceptions/codes`).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionCodeInfo {
    pub code: i32,
    pub name: &'static str,
    pub description: &'static str,
    /// What `refId` points at: LOT, LOAD, PALLET, ITEM, SHIFT_ASSIGNMENT, DOCK, CYCLE_COUNT, ORDER, WORK_TASK, WAVE, ADJUSTMENT, PICK, HOLD, TRANSFER, APPOINTMENT, TRAILER, TASK, USER, RETURN_ARRIVAL or RECALL
    pub ref_kind: &'static str,
}

impl From<ExceptionCode> for ExceptionCodeInfo {
    fn from(code: ExceptionCode) -> Self {
        Self { code: code as i32, name: code.name(), description: code.description(), ref_kind: code.ref_kind() }
    }
}

/// How serious an exception is. Stored as `exceptions.level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ExceptionLevel {
    Error = 0,
    Warning = 1,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Exception {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
    pub id: Option<i64>,
    pub status: String,
    pub message: String,
    pub warehouse_id: i64,
    pub level: i32,
    pub code: i32,
    pub ref_id: Option<i64>,
    /// METADATA: Created at timestamp
    #[serde(rename = "timestamp")]
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<i64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<i64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}

impl PartialEq for Exception {
    fn eq(&self, other: &Self) -> bool {
        self.warehouse_id == other.warehouse_id
            && self.level == other.level
            && self.code == other.code
            && self.ref_id == other.ref_id
            && (self.active.unwrap_or(true) == other.active.unwrap_or(true))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAction {
    pub text: String,
    pub action_id: i32,
    pub ref_id: i64,
}

impl ResolveAction {
    pub fn new(action_id: i32, ref_id: i64, text: impl Into<String>) -> Self {
        Self { text: text.into(), action_id, ref_id }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveActionResponse {
    pub action_id: i32,
    pub ref_id: i64,
    pub note: Option<String>,
}
