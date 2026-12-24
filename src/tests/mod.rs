//! Backend tests. `harness` builds an in-memory app; `smoke`, `mobile`, `security`, `timesheets`,
//! `data_correctness`, `robustness` and `cleanup` cover working endpoints; `broken_flows` covers the Phase 2 fixes (badge PINs, receiving, maintenance, health check);
//! `workflows` covers the Phase 1 features of features-suggested.md (design.md §13); `operations` covers
//! Phase 2 (design.md §14).

mod broken_flows;
mod cleanup;
mod data_correctness;
mod harness;
mod mobile;
mod robustness;
mod security;
mod smoke;
mod timesheets;
mod workflows;
mod operations;
mod ledger;
mod platform;
mod units;
mod orders;
mod pick_tasks;
mod packing;
mod waves;
mod freight;
mod cross_dock;
mod parcel;
mod adjustments;
mod quality;
mod moves;
mod replenishment;
mod containers;
mod serials;
mod kitting;
mod costing;
mod users;
mod layout;
mod unified_tasks;
mod appointments;
mod receipts;
mod yard;
mod labels;
mod slotting;
mod space;
mod velocity;
mod labor;
mod labor_plan;
mod e2e_hooks;
mod item_search;
mod returns;
