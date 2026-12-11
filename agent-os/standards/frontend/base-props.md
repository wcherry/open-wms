# BaseProps Pattern

`BaseProps` in `schema.ts` is the shared interface for all page-level components:

```typescript
// schema.ts
export interface BaseProps {
  setNotification: (notification: string) => void;
  // Add app-level concerns shared by all pages here
}
```

## Page Components

All page-level components extend `BaseProps`:

```typescript
export default function InventoryPage(props: BaseProps) { ... }
export default function WorkersPage(props: BaseProps) { ... }
```

Registered in `App.tsx`:
```typescript
<Route path="/inventory" element={<InventoryPage setNotification={applyNotification} />} />
```

## Modal Components

Modals do NOT extend BaseProps. Receive `setNotification` as an explicit prop if needed:

```typescript
interface WorkerDetailsModalProps {
  value: Worker | null;
  show: boolean;
  onClose?: () => void;
  setNotification: (msg: string) => void;  // explicit, not via BaseProps
}
```
