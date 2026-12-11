# Frontend Service Layer

All API calls go through `src/service.ts`. Never call `fetch` directly in components.

## Functions

```typescript
fetchOne(url, queryParams?, defaultResponse?)   // GET single resource
fetchAll(url, queryParams?, defaultResponse?)   // GET collection
create(url, data)                               // POST
update(url, data)                               // PUT
patch(url, data)                               // PATCH
remove(url)                                    // DELETE
```

## Usage in Components

```typescript
const workers = await fetchAll<Worker[]>('/api/workers', { warehouseId });
const id = await create('/api/workers', workerData);
```

- Service functions should use generic return types (`fetchAll<T>`)
- Current implementation returns `any` — prefer explicit type at call site
- service.ts handles 401 redirect, 500/404/400 logging centrally
