# API URL Naming

## Routes

Use **plural nouns** for all resource routes:

```
GET    /api/warehouses              — list
GET    /api/warehouses/{id}         — single
POST   /api/warehouses              — create
PUT    /api/warehouses/{id}         — replace
PATCH  /api/warehouses/{id}         — partial update
DELETE /api/warehouses/{id}         — delete
```

Note: existing code inconsistently uses singular for mutations (POST /warehouse). New routes should use plural.

## Query Parameters

Always camelCase: `warehouseId`, `pageNumber`, `pageSize`, `startWeek`.
