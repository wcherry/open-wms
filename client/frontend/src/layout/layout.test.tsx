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
import type { View3DProps } from './View3D';
import { ConfirmProvider, NotificationProvider } from '../ui';

// jsdom has no WebGL: a stand-in shows what the 3D view was given and can pick a slot.
vi.mock('./View3D', () => ({
  default: (p: View3DProps) => (
    <div data-testid="view-3d">
      {p.objects.length} objects, overlay {p.overlay?.kind ?? 'none'}, {p.editable ? 'editable' : 'read-only'}{p.route ? `, route of ${p.route.stops.length} stops` : ''}
      <button onClick={() => p.onPickSlot?.({ objectKey: 'r1', bay: 1, level: 1, position: 1, name: 'A-01-1A', rect: { x: 0, y: 0, w: 1, h: 1 }, z: 0, h: 1, overlayLabel: '2 of 2 pallet places' })}>
        pick a slot
      </button>
    </div>
  ),
}));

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
    expect(previewNames(rack({ props: { ...o.props, backToBack: true } })).error).toMatch(/\{side\}/);
    expect(previewNames(rack({ props: { ...o.props, backToBack: true, namingTemplate: '{aisle}{side}-{bay}-{level}{pos}' } })).names.at(-1)).toBe('AB-10-5B');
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
          <AuthProvider initial={session}><NotificationProvider><ConfirmProvider>
            <Routes><Route path="/warehouse/:warehouseId/layout" element={<LayoutPage />} /></Routes>
          </ConfirmProvider></NotificationProvider></AuthProvider>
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

  const overlayOf = (kind: string) => ({
    kind, period: kind === 'ACTIVITY' ? '24h' : null, unit: '%', max: 100, generatedAt: '2026-12-17T10:00:00Z',
    objects: [{ objectKey: 'r1', value: 50, label: '2 of 4 pallet places used', level: 'WARN', locations: 2 }],
    locations: [
      { storageId: 1, name: 'A-01-1A', objectKey: 'r1', value: 100, label: '2 of 2 pallet places', level: 'ALERT' },
      { storageId: 2, name: 'A-01-1B', objectKey: 'r1', value: 0, label: 'Empty', level: 'OK' },
    ],
  });

  const wave = { id: 7, warehouseId: 3, name: 'W-7', status: 'RELEASED', strategy: 'DISCRETE', clusterSize: 4, orders: 2 };
  const route = {
    stops: [
      { storageId: 1, name: 'A-01-1A', taskIds: [11, 12], x: 1675, y: 2100 },
      { storageId: 2, name: 'A-05-1A', taskIds: [13], x: 12_475, y: 2100 },
      { storageId: 3, name: 'FLOOR-9', taskIds: [14], x: null, y: null },
    ],
    path: [[1675, 2100], [1675, 3500], [12_475, 3500], [12_475, 2100]],
    length: 13_600, walkOrderLength: 27_200, usesAisles: true,
  };

  function published(requests: string[], bodies: unknown[] = []) {
    vi.spyOn(globalThis, 'fetch').mockImplementation((input, init) => {
      const url = String(input);
      requests.push(url);
      if (url.includes('/api/waves?')) return respond([wave]);
      if (url.endsWith('/layout/route')) {
        bodies.push(JSON.parse(String(init?.body)));
        return respond(route);
      }
      if (url.endsWith('/api/warehouses/3/layouts')) return respond([version({ status: 'PUBLISHED' })]);
      if (url.endsWith('/api/layouts/5')) return respond({ version: version({ status: 'PUBLISHED' }), objects: [rack()] });
      if (url.includes('/layout/overlay')) return respond(overlayOf(new URL(url, 'http://x').searchParams.get('kind') ?? ''));
      if (url.endsWith('/layout')) return respond({ warehouseId: 3, storage: [], docks: [] });
      return respond({ name: 'San Jose' });
    });
  }

  it('shows the published plan read-only, with the occupancy overlay', async () => {
    const requests: string[] = [];
    published(requests);
    wrap(['FLOOR_WORK']);
    expect(await screen.findByText(/Run A · 2 of 4 pallet places used/)).toBeInTheDocument();
    expect(screen.getByTestId('shade-r1')).toBeInTheDocument();
    expect(screen.getByLabelText('Overlay legend')).toHaveTextContent('Full');
    expect(screen.getByLabelText('Overlay summary')).toHaveTextContent('1 location: full');
    expect(screen.queryByRole('button', { name: /Edit layout/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /Publish/ })).toBeNull();

    // Selecting the rack lists its locations, worst first.
    fireEvent.pointerDown(screen.getByTestId('object-r1'), { clientX: 10, clientY: 10 });
    const list = await screen.findByLabelText('Overlay locations');
    expect(list.querySelectorAll('li')[0]).toHaveTextContent('A-01-1A');
    expect(requests.some((u) => u.endsWith('/layout/overlay?kind=OCCUPANCY'))).toBe(true);
  });

  it('asks for the activity period and hides value without financials', async () => {
    const requests: string[] = [];
    published(requests);
    wrap(['FLOOR_WORK']);
    const user = userEvent.setup();
    await screen.findByTestId('shade-r1');
    await user.click(screen.getByLabelText('Overlay'));
    expect(screen.queryByRole('option', { name: 'Value' })).toBeNull();
    await user.click(screen.getByRole('option', { name: 'Pick activity' }));
    await waitFor(() => expect(requests.some((u) => u.endsWith('kind=ACTIVITY&period=24h'))).toBe(true));
    await user.click(screen.getByLabelText('Period'));
    await user.click(screen.getByRole('option', { name: 'Last 7 days' }));
    await waitFor(() => expect(requests.some((u) => u.endsWith('kind=ACTIVITY&period=7d'))).toBe(true));
    await user.click(screen.getByLabelText('Overlay'));
    await user.click(screen.getByRole('option', { name: 'None' }));
    await waitFor(() => expect(screen.queryByTestId('shade-r1')).toBeNull());
  });

  it('offers the value overlay with financials', async () => {
    published([]);
    wrap(['FLOOR_WORK', 'VIEW_FINANCIALS']);
    await screen.findByTestId('shade-r1');
    await userEvent.setup().click(screen.getByLabelText('Overlay'));
    expect(screen.getByRole('option', { name: 'Value' })).toBeInTheDocument();
  });
  it('switches to the 3D view, which gets the overlay and links a picked slot to its location', async () => {
    vi.spyOn(globalThis, 'fetch').mockImplementation((input) => {
      const url = String(input);
      if (url.includes('/api/waves?')) return respond([]);
      if (url.endsWith('/api/warehouses/3/layouts')) return respond([version({ status: 'PUBLISHED' })]);
      if (url.endsWith('/api/layouts/5')) return respond({ version: version({ status: 'PUBLISHED' }), objects: [rack()] });
      if (url.includes('/layout/overlay')) return respond(overlayOf('OCCUPANCY'));
      if (url.endsWith('/layout')) return respond({ warehouseId: 3, storage: [{ id: 41, name: 'A-01-1A', scanCode: 'A', capacity: 2, occupied: 2, layoutObjectKey: 'r1' }], docks: [] });
      return respond({ name: 'San Jose' });
    });
    wrap(['FLOOR_WORK']);
    const user = userEvent.setup();
    await screen.findByTestId('shade-r1');
    await user.click(screen.getByRole('button', { name: '3D view' }));
    const view = await screen.findByTestId('view-3d');
    expect(view).toHaveTextContent('1 objects, overlay OCCUPANCY, read-only');
    await user.click(screen.getByRole('button', { name: 'pick a slot' }));
    const panel = screen.getByLabelText('Selected location');
    expect(panel).toHaveTextContent('A-01-1A');
    expect(panel).toHaveTextContent('Bay 1, level 1, position 1');
    expect(panel).toHaveTextContent('2 of 2 pallet places');
    expect(screen.getByRole('link', { name: 'Open the location' })).toHaveAttribute('href', '/warehouse/3/storage?storage=41');
    await user.click(screen.getByRole('button', { name: '2D plan' }));
    expect(screen.queryByTestId('view-3d')).toBeNull();
    expect(screen.getByTestId('shade-r1')).toBeInTheDocument();
  });

  it('draws a wave\'s route on the plan and in 3D, with its stops in walking order', async () => {
    const requests: string[] = [];
    const bodies: unknown[] = [];
    published(requests, bodies);
    wrap(['FLOOR_WORK']);
    const user = userEvent.setup();
    await screen.findByTestId('shade-r1');
    expect(screen.queryByTestId('route')).toBeNull();
    expect(requests.some((u) => u.endsWith('/api/waves?warehouseId=3&status=PLANNED,RELEASED,PICKING'))).toBe(true);

    await user.click(screen.getByLabelText('Route'));
    await user.click(screen.getByRole('option', { name: 'Wave W-7' }));
    const panel = await screen.findByLabelText('Pick route');
    await waitFor(() => expect(panel).toHaveTextContent('3 stops'));
    expect(bodies).toEqual([{ waveId: 7 }]);
    expect(panel).toHaveTextContent('Route for wave W-7');
    expect(panel).toHaveTextContent('50% shorter than the walk order');
    expect(panel).toHaveTextContent('1 not on the plan, visited last');
    const stops = panel.querySelectorAll('li');
    expect([...stops].map((li) => li.textContent)).toEqual(['A-01-1A (2 picks)', 'A-05-1A', 'FLOOR-9']);
    const drawn = screen.getByTestId('route');
    expect(drawn.querySelector('polyline')?.getAttribute('points')).toBe('1675,2100 1675,3500 12475,3500 12475,2100');
    expect(drawn.querySelectorAll('circle')).toHaveLength(2);

    await user.click(screen.getByRole('button', { name: '3D view' }));
    expect(await screen.findByTestId('view-3d')).toHaveTextContent('route of 3 stops');
    await user.click(screen.getByRole('button', { name: '2D plan' }));
    await user.click(screen.getByLabelText('Route'));
    await user.click(screen.getByRole('option', { name: 'None' }));
    expect(screen.queryByTestId('route')).toBeNull();
  });

  it('offers no route without floor work', async () => {
    published([]);
    wrap([]);
    await screen.findByTestId('shade-r1');
    expect(screen.queryByLabelText('Route')).toBeNull();
  });
});
