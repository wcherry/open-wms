# Service Method Naming

Service functions in `service.rs` follow these verb conventions:

| Verb | Returns | Example |
|------|---------|---------|
| `find_xxx` | `Result<T, DbError>` or `Result<Vec<T>, DbError>` | `find_all_inventory()` |
| `save_xxx` | `Result<i64, DbError>` (new row ID) | `save_item()` |
| `update_xxx` | `Result<u64, DbError>` (rows affected) | `update_worker()` |

## Error Mapping

Services return `DbError` (or `sqlx::Error`). Handlers must map to `ServiceError`:

```rust
service::find_item(&pool, id)
    .await
    .map_err(|err| ServiceError::NotFound(err.to_string()))?
```

Never propagate `DbError` directly from a handler.
