import React from 'react';
import { render, screen } from '@testing-library/react';
import { vi } from 'vitest';
import { CogsReport } from './ReportsPage';

afterEach(() => { vi.restoreAllMocks(); });

test('cost of goods shipped lists what was shipped and what it cost', async () => {
  const urls: string[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any) => {
    urls.push(String(input));
    const body = { rows: [{ warehouseId: 1, warehouse: 'Main', sku: 'S-1', name: 'Strawberries', qty: 80, cost: 1700, qtyWithoutCost: 0 }], totalQty: 80, totalCost: 1700 };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  render(<CogsReport warehouses={[{ id: 1, name: 'Main' } as any]} />);
  expect(await screen.findByText('Strawberries')).toBeInTheDocument();
  expect(screen.getAllByText('$1,700.00')).toHaveLength(2);
  expect(urls[0]).toMatch(/^\/api\/reports\/cost-of-goods-shipped\?warehouseId=0&startDate=\d{4}-\d{2}-01&endDate=/);
});
