import React from 'react';
import { render, screen } from '@testing-library/react';
import { vi } from 'vitest';
import { CogsReport } from './ReportsPage';
import { Providers } from './ui/testing';

afterEach(() => { vi.restoreAllMocks(); });

test('cost of goods shipped lists what was shipped and what it cost', async () => {
  const urls: string[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any) => {
    urls.push(String(input));
    if (String(input).startsWith('/api/warehouses')) return Promise.resolve(new Response('[{"id":1,"name":"Main"}]', { status: 200, headers: { 'Content-Type': 'application/json' } }));
    const body = { rows: [{ warehouseId: 1, warehouse: 'Main', sku: 'S-1', name: 'Strawberries', qty: 80, cost: 1700, qtyWithoutCost: 0 }], totalQty: 80, totalCost: 1700 };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  render(<Providers><CogsReport /></Providers>);
  expect(await screen.findByText('Strawberries')).toBeInTheDocument();
  expect(screen.getAllByText('$1,700.00')).toHaveLength(2);
  expect(urls.find((u) => u.includes('cost-of-goods'))).toMatch(/^\/api\/reports\/cost-of-goods-shipped\?warehouseId=0&startDate=\d{4}-\d{2}-01&endDate=/);
});
