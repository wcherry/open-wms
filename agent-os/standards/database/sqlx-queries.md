# SQLx Query Patterns

## Read vs Write Functions

```rust
// Reads — use query_as() to map rows to a struct
query_as("SELECT * FROM users WHERE id = ?")
    .bind(user_id)
    .fetch_one(&pool)
    .await?

// Writes — use query() and call .execute()
query("INSERT INTO items (sku, name) VALUES (?, ?)")
    .bind(&body.sku)
    .bind(&body.name)
    .execute(&pool)
    .await?
```

- Always use `?` placeholders (never string interpolation)
- Chain `.bind()` calls in column declaration order
- Use `&` references for String binds to avoid ownership moves

## Transactions

Use transactions for any write that touches more than one row or table:

```rust
let mut conn = app_state.pool.begin().await?;
query("INSERT INTO items ...").execute(&mut conn).await?;
query("INSERT INTO lots ...").execute(&mut conn).await?;
conn.commit().await?;
```

Single-row inserts/updates may use `&pool` directly.

## Upsert Pattern

```rust
query("INSERT OR REPLACE INTO items (id, sku, ...) VALUES (?, ?, ...)")
```
