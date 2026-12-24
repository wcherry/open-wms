# Frontend service layer

API calls go through `api()` in `client/frontend/src/service.ts`. Never call `fetch` in a component (`ReportsPage`'s `download()` for files is the exception).

```typescript
api<T>(method, url, body?)   // JSON in and out; a Blob body is sent as is
errorMessage(error)          // the text to show for a thrown error
```

`api()` throws an `ApiError` (`status`, `code`, and the server's `message`) when the call fails, and sends the user to `/login` on a 401.

## Reading and writing

- **Read with TanStack Query:** `useQuery({ queryKey: ['loads', warehouseId], queryFn: () => api<Load[]>('GET', url) })`. Show `isPending` with `Loading` or `DataTable`'s `loading`, and `error` with `ErrorAlert` (and `onRetry={() => q.refetch()}`).
- **Write with `api()`** (or `useMutation`), then `queryClient.invalidateQueries({ queryKey: [...] })` for what changed, and `notify(...)` what was done.
- **In a `FormDialog`**, let the error throw: the dialog shows it. Elsewhere, catch it and show it with `notify.error(errorMessage(e))` or an `ErrorAlert`.
- **Types** come from `api-types.ts`, generated from the OpenAPI document (`cargo run -- --generate-clients`); `schema.ts` holds older hand-written types.

The older `fetchAll`, `fetchOne`, `create`, `update`, `patch` and `remove` helpers in `service.ts` swallow errors and return `undefined`. No page uses them any more; don't bring them back.
