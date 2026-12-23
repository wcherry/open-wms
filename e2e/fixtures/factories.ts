/**
 * Test data made through the API, unique per call (roadmap principle 4). Each factory returns what
 * a spec needs to drive the UI and check the result. Seeded reference data (warehouses, docks) is
 * read by name, never by id.
 */
import type { Api } from './api';
import { unique } from './base';

export type Warehouse = { id: number; name: string };

/** A warehouse from the demo data, by name (Fresno is the main one). */
export async function warehouse(api: Api, name = 'Fresno'): Promise<Warehouse> {
  const all = await api.get<Warehouse[]>('/api/warehouses');
  const found = all.find((w) => w.name === name);
  if (!found) throw new Error(`No warehouse named ${name}: ${all.map((w) => w.name).join(', ')}`);
  return found;
}

export type Item = { sku: string; name: string };

/** A new item in base unit EA, with size and weight so cube and cartons work. */
export async function item(api: Api, warehouseId: number, extra: Record<string, unknown> = {}): Promise<Item> {
  const sku = unique('SKU');
  const name = `E2E item ${sku}`;
  await api.post('/api/items', {
    sku, name, defaultUom: 'EA', preferedWarehouseId: warehouseId, unitCost: 2.5,
    defaultUomWeight: 1, defaultUomHeight: 5, defaultUomWidth: 5, defaultUomDepth: 5, ...extra,
  });
  // The base unit's own size and weight, which packing and cube read.
  await api.put(`/api/items/${encodeURIComponent(sku)}/uoms`, [{ uomCode: 'EA', qtyInBase: 1, isBase: true, weight: 1, height: 5, width: 5, depth: 5 }]);
  return { sku, name };
}

export type Location = { id: number; name: string; scanCode: string };

/** A new location: a shelf that holds a few pallets, no temperature. */
export async function location(api: Api, warehouseId: number, extra: Record<string, unknown> = {}): Promise<Location> {
  const code = unique('LOC');
  const body = {
    warehouseId, name: `E2E ${code}`, scanCode: code, spaceType: 'SHELF', capacity: 4,
    storageRegion: code, shelfWidth: 48, shelfHeight: 48, shelfDepth: 48, ...extra,
  };
  const created = await api.post<{ id: number }>(`/api/warehouses/${warehouseId}/storage`, body);
  return { id: created.id, name: body.name as string, scanCode: code };
}

export type Pallet = { id: number; scanCode: string };
export type ReceivingLoad = { id: number; reference: string; pallets: Pallet[] };

/** A scheduled receiving load (an ASN): one pallet per entry, each with lots of (sku, qty). */
export async function receivingLoad(
  api: Api,
  warehouseId: number,
  pallets: { sku: string; qty: number }[][],
  extra: Record<string, unknown> = {},
): Promise<ReceivingLoad> {
  const reference = unique('PO');
  const body = {
    load: { type: 'RECEIVING', warehouseId, referenceNumber: reference, expectedDelivery: new Date(Date.now() + 3600_000).toISOString(), ...extra },
    pallets: pallets.map((lots, i) => ({ scanCode: `${reference}-${i + 1}`, lots: lots.map((l) => ({ sku: l.sku, itemQty: l.qty })) })),
  };
  const { id } = await api.post<{ id: number }>('/api/loads', body);
  const made: Pallet[] = [];
  for (const p of body.pallets) {
    const scanned = await api.get<{ id: number }>(`/api/pallets/scan/${encodeURIComponent(p.scanCode)}`);
    made.push({ id: scanned.id, scanCode: p.scanCode });
  }
  return { id, reference, pallets: made };
}

/** Stock on hand: a received pallet of `qty` put away into `into` (a new location if none). */
export async function stock(api: Api, warehouseId: number, sku: string, qty: number, into?: Location) {
  const where = into ?? (await location(api, warehouseId));
  const load = await receivingLoad(api, warehouseId, [[{ sku, qty }]]);
  const pallet = load.pallets[0];
  await api.put(`/api/loads/${load.id}/receive/${pallet.id}`);
  await api.put(`/api/pallets/${pallet.id}/putaway`, { storageScanCode: where.scanCode });
  return { location: where, pallet, load };
}

export type Order = { id: number; orderNumber: string };

/** A new customer order of (sku, qty) lines, to ship tomorrow. */
export async function order(api: Api, warehouseId: number, lines: { sku: string; qty: number }[], extra: Record<string, unknown> = {}): Promise<Order> {
  const orderNumber = unique('SO');
  const tomorrow = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  const { id } = await api.post<{ id: number }>('/api/orders', {
    warehouseId, orderNumber, shipToName: 'E2E Customer', shipToCity: 'Springfield',
    requestedShipDate: `${tomorrow}T15:00:00Z`, lines, ...extra,
  });
  return { id, orderNumber };
}

export type SkuLedger = {
  balances: { warehouseId: number; onHand: number; ledger: number }[];
  transactions: { txnType: string; qtyDelta: number; refType?: string | null; toStatus?: string | null }[];
};

/** A SKU's ledger: per-warehouse on hand next to the ledger's balance, and its rows (newest first). */
export async function ledger(api: Api, sku: string): Promise<SkuLedger> {
  return api.get<SkuLedger>(`/api/inventory/${encodeURIComponent(sku)}/ledger`);
}

/** On hand of a SKU in a warehouse, checking that the ledger agrees with the stock. */
export async function onHand(api: Api, sku: string, warehouseId: number): Promise<number> {
  const book = await ledger(api, sku);
  const row = book.balances.find((b) => b.warehouseId === warehouseId);
  if (row && row.ledger !== row.onHand) throw new Error(`${sku}: the ledger says ${row.ledger}, the stock ${row.onHand}`);
  return row?.onHand ?? 0;
}
