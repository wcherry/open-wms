//! The load lifecycle (agent_docs/design.md §13).
//!
//! - RECEIVING: `SCHEDULED` → `IN_TRANSIT` → `AT_DOCK` → `UNLOADING` → `COMPLETED`
//! - SHIPPING:  `SCHEDULED` → `PICKING`    → `AT_DOCK` → `LOADING`   → `COMPLETED`
//!
//! A load moves forward only, and may skip steps (a carrier that never reported "in transit"
//! can go straight to the dock). Any load that isn't finished can be `CANCELLED`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const RECEIVING: &str = "RECEIVING";
pub const SHIPPING: &str = "SHIPPING";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LoadStatus {
    Scheduled,
    InTransit,
    Picking,
    AtDock,
    Unloading,
    Loading,
    Completed,
    Cancelled,
}

impl LoadStatus {
    pub const ALL: [LoadStatus; 8] = [
        LoadStatus::Scheduled,
        LoadStatus::InTransit,
        LoadStatus::Picking,
        LoadStatus::AtDock,
        LoadStatus::Unloading,
        LoadStatus::Loading,
        LoadStatus::Completed,
        LoadStatus::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            LoadStatus::Scheduled => "SCHEDULED",
            LoadStatus::InTransit => "IN_TRANSIT",
            LoadStatus::Picking => "PICKING",
            LoadStatus::AtDock => "AT_DOCK",
            LoadStatus::Unloading => "UNLOADING",
            LoadStatus::Loading => "LOADING",
            LoadStatus::Completed => "COMPLETED",
            LoadStatus::Cancelled => "CANCELLED",
        }
    }

    /// The statuses a load of this type passes through, in order (`CANCELLED` excluded).
    pub fn path(load_type: &str) -> &'static [LoadStatus] {
        use LoadStatus::*;
        if load_type == SHIPPING {
            &[Scheduled, Picking, AtDock, Loading, Completed]
        } else {
            &[Scheduled, InTransit, AtDock, Unloading, Completed]
        }
    }

    pub fn is_final(self) -> bool {
        matches!(self, LoadStatus::Completed | LoadStatus::Cancelled)
    }

    /// The statuses a load of this type can move to from `self`.
    pub fn next(self, load_type: &str) -> Vec<LoadStatus> {
        if self.is_final() {
            return vec![];
        }
        let path = Self::path(load_type);
        let mut next: Vec<LoadStatus> = match path.iter().position(|s| *s == self) {
            Some(i) => path[i + 1..].to_vec(),
            // A status from the other load type's path: let it rejoin this path anywhere.
            None => path.iter().copied().filter(|s| *s != LoadStatus::Scheduled).collect(),
        };
        next.push(LoadStatus::Cancelled);
        next
    }

    pub fn can_move_to(self, to: LoadStatus, load_type: &str) -> bool {
        self.next(load_type).contains(&to)
    }
}

impl fmt::Display for LoadStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LoadStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim().to_ascii_uppercase();
        LoadStatus::ALL
            .into_iter()
            .find(|status| status.as_str() == s)
            .ok_or_else(|| format!("Unknown load status {s}; expected one of {}", LoadStatus::ALL.map(|s| s.as_str()).join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::LoadStatus::*;
    use super::*;

    #[test]
    fn loads_move_forward_and_may_skip_steps() {
        assert!(Scheduled.can_move_to(AtDock, RECEIVING));
        assert!(AtDock.can_move_to(Unloading, RECEIVING));
        assert!(!Unloading.can_move_to(AtDock, RECEIVING));
        assert!(!Scheduled.can_move_to(Loading, RECEIVING));
        assert!(Picking.can_move_to(Loading, SHIPPING));
        assert!(!Scheduled.can_move_to(InTransit, SHIPPING));
    }

    #[test]
    fn finished_loads_stay_finished() {
        assert!(Completed.next(RECEIVING).is_empty());
        assert!(Cancelled.next(SHIPPING).is_empty());
        assert!(Unloading.can_move_to(Cancelled, RECEIVING));
    }

    #[test]
    fn statuses_parse_case_insensitively() {
        assert_eq!("at_dock".parse::<LoadStatus>(), Ok(AtDock));
        assert!("TRANSIT".parse::<LoadStatus>().is_err());
    }
}
