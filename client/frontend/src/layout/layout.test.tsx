import React from 'react';
import { act, fireEvent, render, renderHook, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider, Session } from '../auth';
import { AppThemeProvider } from '../theme';
import { useHistory } from './history';
import PlanCanvas from './PlanCanvas';
import LayoutPage from './LayoutPage';
import { footprint, PlanObject, previewNames, renderTemplate, rotate, slotCount } from './shapes';
import { fromDisplay, snap, toDisplay } from './units';

const rack = (over: Partial<PlanObject> = {}): PlanObject => ({
  objectKey: 'r1', kind: 'RACK_RUN', name: 'Run A', x: 1000, y: 1000, rotation: 0, width: 27_000, depth: 1100, height: 7500, region: null,
  props: { bays: 10, levels: 5, positions: 2, aisle: 'A', namingTemplate: '{aisle}-{bay:02}-{level}{pos}' }, ...over,
});

describe('layout shapes', () => {
  it('fills naming templates like the server', () => {
    expect(renderTemplate('{aisle}-{bay:02}-{level}{pos}', { aisle: 'C', bay: 7, level: 3, position: 2 })).toBe('C-07-3B');
    expect(renderTemplate('R{row}C{col:03}', { row: 2, col: 4 })).toBe('R2C004');
    expect(() => renderTemplate('{shelf}', {})).toThrow('Unknown placeholder {shelf}');
  });

  it('previews the first and last names and counts the locations', () => {
    const o = rack();
    expect(slotCount(o)).toBe(100);
    expect(previewNames(o).names).toEqual(['A-01-1A', 'A-01-1B', 'A-01-2A', 'A-10-4B', 'A-10-5A', 'A-10-5B']);
    expect(previewNames(rack({ props: { ...o.props, countFrom: 'END' } })).names[0]).toBe('A-10-1A');
    expect(previewNames(rack({ props: { bays: 1 } })).error).toBe('Needs a naming template');
    expect(slotCount(rack({ props: { ...o.props, backToBack: true } }))).toBe(200);
  });

  it('rotates about the centre, swapping the footprint', () => {
    const turned = rotate(rack({ x: 10_000, y: 10_000, width: 4000, depth: 1000 }));
    expect(turned.rotation).toBe(90);
    expect(footprint(turned)).toEqual({ x: 11_500, y: 8500, w: 1000, h: 4000 });
  });

  it('snaps to 6 inches or 100 mm and converts units', () => {
    expect(snap(1000, 'FT')).toBe(1067);
    expect(snap(900, 'FT')).toBe(914);
    expect(snap(1049, 'M')).toBe(1000);
    expect(toDisplay(30_480, 'FT')).toBe(100);
    expect(fromDisplay(2.5, 'M')).toBe(2500);
  });
});

describe('history', () => {
  it('makes a drag one undo step', () => {
    const { result } = renderHook(() => useHistory(0));
    act(() => result.current.set(1, false));
    act(() => result.current.set(2, false));
    act(() => result.current.set(3, true));
    expect(result.current.value).toBe(3);
    act(() => result.current.undo());
    expect(result.current.value).toBe(0);
    act(() => result.current.redo());
    expect(result.current.value).toBe(3);
    act(() => result.current.reset(9));
    expect(result.current.canUndo).toBe(false);
  });
});

describe('PlanCanvas', () => {
  // jsdom has no layout: 1 px on screen is 1 mm on the plan.
  beforeAll(() => {
    Object.defineProperty(SVGElement.prototype, 'getBoundingClientRect', {
      configurable: true, value: () => ({ left: 0, top: 0, width: 1000, height: 600, right: 1000, bottom: 600, x: 0, y: 0, toJSON: () => ({}) }),
    });
  });

  it('drags an object by snapped steps and commits once at the end', () => {
    const onChange = vi.fn();
    const onSelect = vi.fn();
    const o = rack({ objectKey: 'r1', x: 0, y: 0, width: 300, depth: 100 });
    render(<PlanCanvas floor={{ width: 1000, depth: 600 }} objects={[o]} units="M" selected={['r1']} onSelect={onSelect} editable onChange={onChange} />);
    const shape = screen.getByTestId('object-r1');
    // The canvas falls back to the bounding box: scale = max(view / box), the floor padded by 4%.
    fireEvent.pointerDown(shape, { clientX: 100, clientY: 50, pointerId: 1 });
    const svg = screen.getByRole('application');
    fireEvent.pointerMove(svg, { clientX: 300, clientY: 50, pointerId: 1 });
    const live = onChange.mock.calls.at(-1)!;
    expect(live[1]).toBe(false);
    const moved = live[0][0] as PlanObject;
    expect(moved.x % 100).toBe(0);
    expect(moved.x).toBeGreaterThan(0);
    expect(moved.y).toBe(0);
    fireEvent.pointerUp(svg, { pointerId: 1 });
    expect(onChange.mock.calls.at(-1)![1]).toBe(true);
  });

  it('selects on click and clears on the empty floor', () => {
    const onSelect = vi.fn();
    render(<PlanCanvas floor={{ width: 1000, depth: 600 }} objects={[rack({ width: 300, depth: 100, x: 0, y: 0 })]} units="M" selected={[]} onSelect={onSelect} />);
    fireEvent.pointerDown(screen.getByTestId('object-r1'), { clientX: 10, clientY: 10 });
    expect(onSelect).toHaveBeenLastCalledWith(['r1']);
    const svg = screen.getByRole('application');
    fireEvent.pointerDown(svg, { clientX: 900, clientY: 500 });
    fireEvent.pointerUp(svg);
    expect(onSelect).toHaveBeenLastCalledWith([]);
  });
});

function respond(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
}

const version = (over: object) => ({
  id: 5, warehouseId: 3, version: 1, status: 'DRAFT', units: 'FT', floorWidth: 30_480, floorDepth: 18_288, clearHeight: 0,
  revision: 0, createdBy: 1, ...over,
});

function wrap(permissions: Session['permissions']) {
  const session: Session = { user: { id: 1, username: 'admin', emailAddress: 'a@example.com', role: 'admin', firstName: 'A', lastName: 'B' }, permissions, tenant: 'default' };
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <AppThemeProvider>
        <MemoryRouter initialEntries={['/warehouse/3/layout']}>
          <AuthProvider initial={session}>
            <Routes><Route path="/warehouse/:warehouseId/layout" element={<LayoutPage setNotification={() => undefined} />} /></Routes>
          </AuthProvider>
        </MemoryRouter>
      </AppThemeProvider>
    </QueryClientProvider>,
  );
}

describe('LayoutPage', () => {
  afterEach(() => vi.restoreAllMocks());

  it('places a rack from the palette, undoes it, and saves with the revision', async () => {
    const saves: unknown[] = [];
    vi.spyOn(globalThis, 'fetch').mockImplementation((input, init) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/api/warehouses/3/layouts')) return respond([version({})]);
      if (url.endsWith('/api/layouts/5') && method === 'GET') return respond({ version: version({}), objects: [] });
      if (url.endsWith('/api/layouts/5/objects')) {
        saves.push(JSON.parse(String(init?.body)));
        return respond({ version: version({ revision: 1 }), objects: [] });
      }
      if (url.endsWith('/layout')) return respond({ warehouseId: 3, storage: [], docks: [] });
      if (url.includes('/docks') || url.includes('layout-templates')) return respond([]);
      return respond({ name: 'San Jose' });
    });
    wrap(['MANAGE_SETTINGS']);
    const user = userEvent.setup();
    expect(await screen.findByRole('button', { name: /^Save$/ })).toBeDisabled();

    await user.click(screen.getByText('Rack run'));
    fireEvent.pointerDown(screen.getByRole('application'), { clientX: 500, clientY: 300 });
    expect(await screen.findByText('100 locations')).toBeInTheDocument();
    expect(screen.getByText(/1 objects/)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /Undo/ }));
    expect(screen.getByText(/0 objects/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /Redo/ }));
    expect(screen.getByText(/1 objects/)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /^Save$/ }));
    await waitFor(() => expect(saves).toHaveLength(1));
    const body = saves[0] as { revision: number; objects: { kind: string; props: { bays: number } }[] };
    expect(body.revision).toBe(0);
    expect(body.objects[0].kind).toBe('RACK_RUN');
    expect(body.objects[0].props.bays).toBe(10);
  });

  it('shows the published plan read-only to users without settings', async () => {
    vi.spyOn(globalThis, 'fetch').mockImplementation((input) => {
      const url = String(input);
      if (url.endsWith('/api/warehouses/3/layouts')) return respond([version({ status: 'PUBLISHED' })]);
      if (url.endsWith('/api/layouts/5')) return respond({ version: version({ status: 'PUBLISHED' }), objects: [rack()] });
      if (url.endsWith('/layout')) return respond({ warehouseId: 3, storage: [{ id: 1, name: 'A-01-1A', scanCode: 'A', capacity: 2, occupied: 1, layoutObjectKey: 'r1' }], docks: [] });
      return respond({ name: 'San Jose' });
    });
    wrap(['FLOOR_WORK']);
    expect(await screen.findByText(/Run A · 50% full/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Edit layout/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /Publish/ })).toBeNull();
  });
});
