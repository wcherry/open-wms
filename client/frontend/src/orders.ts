/** Helpers for the orders pages (design.md §17.1–§17.4). */
import type { Order, OrderDto } from './api-types';

export const ORDER_STATUSES = ['NEW', 'ALLOCATED', 'PICKING', 'PICKED', 'PACKED', 'PARTIALLY_SHIPPED', 'SHIPPED', 'ON_HOLD', 'CANCELLED'] as const;
export const SHIP_METHODS = ['LTL', 'FTL', 'PARCEL', 'PICKUP'] as const;

export type ChipColor = 'default' | 'info' | 'primary' | 'secondary' | 'success' | 'warning' | 'error';

export function statusColor(status: string): ChipColor {
  switch (status) {
    case 'ALLOCATED': return 'info';
    case 'PICKING':
    case 'PICKED':
    case 'PACKED': return 'primary';
    case 'PARTIALLY_SHIPPED': return 'secondary';
    case 'SHIPPED': return 'success';
    case 'ON_HOLD': return 'warning';
    case 'CANCELLED': return 'default';
    default: return 'default';
  }
}

/** "planned 10 · allocated 10 · picked 4 · shipped 0 of 20" */
export function progress(o: Pick<Order, 'qtyOrdered' | 'qtyPlanned' | 'qtyAllocated' | 'qtyPicked' | 'qtyShipped'>): string {
  return `planned ${o.qtyPlanned} · allocated ${o.qtyAllocated} · picked ${o.qtyPicked} · shipped ${o.qtyShipped} of ${o.qtyOrdered}`;
}

/** Whether the order can still be held, released, cancelled or planned. */
export function canHold(status: string) { return status === 'NEW' || status === 'ALLOCATED'; }
export function canCancel(status: string) { return status !== 'SHIPPED' && status !== 'CANCELLED'; }
export function canPlan(status: string) { return !['SHIPPED', 'ON_HOLD', 'CANCELLED'].includes(status); }

export type OrderLineForm = { sku: string; qty: string; uom: string; minDaysToExpiry: string };
export type OrderForm = {
  warehouseId: number;
  orderNumber: string;
  customerCompanyId: number | '';
  customerPo: string;
  shipToName: string;
  shipToAddress1: string;
  shipToCity: string;
  shipToState: string;
  shipToPostalCode: string;
  /** For the carrier, printed on the bill of lading */
  deliveryInstructions?: string;
  requestedShipDate: string;
  priority: number;
  shipMethod: string;
  lines: OrderLineForm[];
};

export const emptyLine = (): OrderLineForm => ({ sku: '', qty: '1', uom: '', minDaysToExpiry: '' });

/** The form as the API's order; empty fields are left out and blank lines dropped. */
export function toOrderDto(form: OrderForm): OrderDto {
  const text = (v: string) => v.trim() || null;
  return {
    warehouseId: form.warehouseId,
    orderNumber: form.orderNumber.trim(),
    customerCompanyId: form.customerCompanyId === '' ? null : form.customerCompanyId,
    customerPo: text(form.customerPo),
    shipToName: text(form.shipToName),
    shipToAddress1: text(form.shipToAddress1),
    shipToCity: text(form.shipToCity),
    shipToState: text(form.shipToState),
    shipToPostalCode: text(form.shipToPostalCode),
    deliveryInstructions: text(form.deliveryInstructions ?? ''),
    requestedShipDate: form.requestedShipDate ? `${form.requestedShipDate}T12:00:00Z` : null,
    priority: form.priority,
    shipMethod: form.shipMethod || null,
    lines: form.lines
      .filter((l) => l.sku.trim())
      .map((l) => ({
        sku: l.sku.trim(),
        qty: Number(l.qty),
        uom: l.uom.trim().toUpperCase() || null,
        minDaysToExpiry: l.minDaysToExpiry === '' ? null : Number(l.minDaysToExpiry),
      })),
  } as OrderDto;
}
