# Database Schema Conventions

## Table Naming

- Plural snake_case: `users`, `warehouses`, `items`, `load_pallets`
- Primary key: `id INTEGER PRIMARY KEY AUTOINCREMENT` (SQLite) / `id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT` (MySQL)

## Column Naming

- All columns: snake_case (`email_address`, `warehouse_id`, `created_at`)
- FK columns: `{singular_table_name}_id` (e.g. `warehouse_id`, `user_id`)
- Exception: role-semantic FKs when multiple FKs point to the same table (e.g. `assigned_to`, `resolved_by`, `assigned_by` all referencing `workers`)

## Audit Fields

Every table (including junction tables) must include:

```sql
created_at  timestamp DEFAULT CURRENT_TIMESTAMP,
updated_at  timestamp DEFAULT CURRENT_TIMESTAMP,
created_by  BIGINT UNSIGNED NOT NULL DEFAULT 0,
updated_by  BIGINT UNSIGNED NOT NULL DEFAULT 0,
active      BOOL NOT NULL DEFAULT true
```

Note: `load_pallets`, `container_loads`, `timeclock` currently missing audit fields (tech debt).
