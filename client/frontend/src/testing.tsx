// Test helpers shared by component tests.
import React from 'react';
import { render, type RenderOptions } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';

/** A fresh query cache that doesn't retry, so a failed request shows at once. */
export const testQueryClient = () => new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });

/** Renders with a React Query provider, as the app does (pages load data through React Query). */
export function renderWithQuery(ui: React.ReactElement, options?: RenderOptions) {
  const client = testQueryClient();
  const wrapper = ({ children }: { children: React.ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>;
  return render(ui, { wrapper, ...options });
}
