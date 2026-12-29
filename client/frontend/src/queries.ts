// Shared React Query hooks for data many pages read (design.md §24.4). A page's own data stays
// in the page; what several pages read lives here, so they share one cache entry.
import { useQuery } from '@tanstack/react-query';
import type { Warehouse } from './api-types';
import { api } from './service';

/** Every warehouse (cached under `['warehouses']`). */
export function useWarehouses() {
  return useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
}
