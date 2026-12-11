//! Backend tests. `harness` builds an in-memory app; `smoke` covers working endpoints;
//! `broken_endpoints` holds known-failing tests for the endpoints Phase 2 will fix.

mod broken_endpoints;
mod harness;
mod smoke;
