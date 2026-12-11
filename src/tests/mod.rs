//! Backend tests. `harness` builds an in-memory app; `smoke`, `mobile` and `timesheets` cover
//! working endpoints; `broken_endpoints` holds known-failing tests for the endpoints Phase 2 will fix.

mod broken_endpoints;
mod harness;
mod mobile;
mod smoke;
mod timesheets;
