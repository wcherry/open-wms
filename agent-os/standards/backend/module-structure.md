# Backend Module Structure

Each domain module lives in `src/<module>/` with these files:

- `domain.rs` — SQLx `FromRow` structs (DB row shapes)
- `dto.rs` — API request/response structs (no `FromRow`)
- `service.rs` — Business logic and DB queries (async fns)
- `mod.rs` — Actix-web HTTP handlers + `pub fn configure()`

Extra files are allowed for complex modules (e.g., `helper.rs`, `jwt_auth.rs`, rule-specific files).

## configure() Pattern

Every module exports:

```rust
pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(web::scope("/route").service(handler_fn));
}
```

Registered in `main.rs` via `.configure(module::configure)`.
