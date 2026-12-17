import React from 'react';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router';
import { vi } from 'vitest';
import { AppThemeProvider } from '../theme';
import WarehouseStoragePage from '../WarehouseStoragePage';

function respond(body: unknown) {
  return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
}

describe('the storage page', () => {
  afterEach(() => vi.restoreAllMocks());

  it('opens the location named in ?storage=, as the 3D view links', async () => {
    vi.spyOn(globalThis, 'fetch').mockImplementation((input) => {
      const url = String(input);
      if (url.includes('/api/warehouses/3/storage')) {
        return respond([
          { id: 40, name: 'A-01-1A', scanCode: 'A-01-1A', spaceType: 'RACK', warehouseId: 3 },
          { id: 41, name: 'A-01-1B', scanCode: 'A-01-1B', spaceType: 'RACK', warehouseId: 3 },
        ]);
      }
      return respond([]);
    });
    render(
      <AppThemeProvider>
        <MemoryRouter initialEntries={['/warehouse/3/storage?storage=41']}>
          <Routes><Route path="/warehouse/:warehouseId/storage" element={<WarehouseStoragePage setNotification={() => undefined} />} /></Routes>
        </MemoryRouter>
      </AppThemeProvider>,
    );
    const dialog = await screen.findByRole('dialog');
    expect(dialog.querySelector('input[value="A-01-1B"]')).not.toBeNull();
  });
});
