# Rules Engine

## Overview

Rules run as a background Tokio task polling at `POLLING_INTERVAL` minutes (default: 60). All rule groups execute concurrently via `tokio::try_join!()`.

## Rule Output: Exceptions Only

Rules never directly modify data, send emails, or trigger external systems. They **only create exceptions** via `add_unique_exception()`, which deduplicates automatically.

The exception system is the abstraction layer — humans review and resolve exceptions. Future rules may auto-resolve or trigger downstream actions, but current design requires human review.

## Adding a New Rule

### 1. Create `src/rules/your_rules.rs`

```rust
use crate::common::{AppState, DbError};
use crate::exceptions::service::{add_unique_exception, ExceptionDto};

async fn check_something(app_state: &AppState) -> Result<(), DbError> {
    info!("....Running check_something Rule");

    let results = sqlx::query_as::<_, (i64, i64, String)>("SELECT ...")
        .fetch_all(&app_state.pool).await?;

    let exceptions: Vec<ExceptionDto> = results
        .into_iter()
        .map(|it| ExceptionDto::new(
            it.2,          // message
            it.0,          // warehouse_id
            0,             // level: 0=error, 1=warning
            99,            // code: unique number for this rule (document it!)
            it.1,          // ref_id: ID of the problematic record
        ))
        .collect();

    for ex in exceptions {
        add_unique_exception(ex, app_state).await?;
    }
    Ok(())
}

pub async fn your_rules(app_state: &AppState) -> Result<(), DbError> {
    info!("..Running Your Rules");
    check_something(app_state).await?;
    Ok(())
}
```

### 2. Register in `src/rules/mod.rs`

```rust
mod your_rules;

// In run_perodic_rules():
let res = tokio::try_join!(
    inventory_rules::inventory_rules(&self.app_state),
    loading_rules::loading_rules(&self.app_state),
    your_rules::your_rules(&self.app_state),  // add here
);
```

## Exception Codes (document when adding a new rule)

| Code | Rule |
|------|------|
| 1 | Best-by date near or past |
| 2 | Overdue load unload |

Note: codes are not defined in an enum (tech debt). Add new codes to this table.

## Settings Lookup

```rust
let days = app_state.get_setting_as_i64_or_default(warehouse_id, "key_name", 7);
```

Lookup order: warehouse-specific setting → global setting (warehouse_id=0) → hardcoded default.
