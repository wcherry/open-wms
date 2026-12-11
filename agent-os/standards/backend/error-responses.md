# API Error Responses

All errors use `ServiceError` which serializes to `{"error": "..."}`.

## Variants

| Variant | HTTP | When to use |
|---------|------|-------------|
| `InternalServerError(msg)` | 500 | DB failures, system errors |
| `BadRequest(msg)` | 400 | Invalid client input |
| `NotFound(msg)` | 404 | Record not found |
| `Conflict(msg)` | 409 | Duplicate/constraint violation |
| `_Unauthorized` | 401 | Auth failures (via JWT extractor) |

## Usage in Handlers

```rust
service::find_item(&pool, id)
    .await
    .map_err(|err| ServiceError::NotFound(err.to_string()))?

service::save_item(&pool, body)
    .await
    .map_err(|err| ServiceError::InternalServerError(err.to_string()))?
```

Never use manual `json!()` for error responses — always use `ServiceError`.

Note: `Conflict` variant needs to be added to `ServiceError` in `src/common.rs`.
