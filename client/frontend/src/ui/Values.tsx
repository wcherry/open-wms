import React from 'react';
import { Tooltip } from '@mui/material';
import { timeZoneFor } from '../locale';
import { formatDate, formatDateTime, formatDuration, formatLong, formatQty, formatTime } from './format';

/**
 * A quantity in its unit, and in the base unit when converted: "2 cs (24 ea)". "—" when unknown.
 */
export function Quantity({ qty, uom, base }: { qty: number | null | undefined; uom?: string | null; base?: { qty: number; uom: string } }) {
  const main = formatQty(qty, uom);
  return <span style={{ fontVariantNumeric: 'tabular-nums' }}>{main}{base && qty != null && base.uom.toLowerCase() !== uom?.toLowerCase() ? ` (${formatQty(base.qty, base.uom)})` : ''}</span>;
}

/**
 * A date or time in the warehouse's time zone (never the browser's, KI-43), with the long form and
 * the zone in a tooltip. With `warehouseId`, in that warehouse's own zone where it has one (KI-52).
 */
export function DateTime({ value, show = 'datetime', warehouseId }: { value: string | Date | null | undefined; show?: 'date' | 'time' | 'datetime'; warehouseId?: number | null }) {
  if (!value) return <span>—</span>;
  const text = show === 'date' ? formatDate(value, warehouseId) : show === 'time' ? formatTime(value, warehouseId) : formatDateTime(value, warehouseId);
  const iso = typeof value === 'string' ? value : value.toISOString();
  return (
    <Tooltip title={`${formatLong(value, warehouseId)} (${timeZoneFor(warehouseId)})`}>
      <time dateTime={iso} style={{ fontVariantNumeric: 'tabular-nums' }}>{text}</time>
    </Tooltip>
  );
}

/** A length of time from minutes: "2 h 05 min". */
export function Duration({ minutes }: { minutes: number | null | undefined }) {
  return <span style={{ fontVariantNumeric: 'tabular-nums' }}>{formatDuration(minutes)}</span>;
}
