import { QueryClient } from '@tanstack/react-query';
import { ApiError } from './service';

/** Server data cache (design.md §15.10): 30 s fresh, no retries on 4xx answers. */
export function makeQueryClient() {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,
        refetchOnWindowFocus: true,
        retry: (count, error) => !(error instanceof ApiError && error.status < 500) && count < 2,
      },
    },
  });
}
