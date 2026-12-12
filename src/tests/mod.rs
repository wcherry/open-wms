//! Backend tests. `harness` builds an in-memory app; `smoke`, `mobile`, `security`, `timesheets`,
//! `data_correctness`, `robustness` and `cleanup` cover working endpoints; `broken_flows` covers the Phase 2 fixes (badge PINs, receiving, maintenance, health check).

mod broken_flows;
mod cleanup;
mod data_correctness;
mod harness;
mod mobile;
mod robustness;
mod security;
mod smoke;
mod timesheets;
