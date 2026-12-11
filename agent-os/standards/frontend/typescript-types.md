# TypeScript Types

## schema.ts — Domain Types

All domain/API types live in `src/schema.ts`:

```typescript
// schema.ts
export type Worker = { id?: number; firstName: string; ... };
export type Warehouse = { id: number; name: string; ... };
export interface BaseProps { setNotification: (msg: string) => void; }
```

Import from schema.ts in components:
```typescript
import { Worker, Warehouse, BaseProps } from './schema';
```

## Component Prop Interfaces — Co-located

Component-specific prop interfaces are defined in the component file:

```typescript
// WorkerDetailsModal.tsx
interface WorkerDetailsModalProps extends BaseProps {
  value: Worker | null;
  show: boolean;
  onClose?: () => void;
}
```

Rule: if the type is an API shape or reused across components → `schema.ts`. If it's component-specific props → co-locate.
