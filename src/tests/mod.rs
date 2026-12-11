//! Backend tests. `harness` builds an in-memory app; `smoke`, `mobile`, `security` and `timesheets` cover
//! working endpoints; `broken_endpoints` holds known-failing tests for the endpoints Phase 2 will fix.

mod broken_endpoints;
mod data_correctness;
mod harness;
mod mobile;
mod robustness;
mod security;
mod smoke;
mod timesheets;
