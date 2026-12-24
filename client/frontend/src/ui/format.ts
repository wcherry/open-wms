/**
 * How values are written on screen (ui-ux-standards.md §2 and §11). Dates come from locale.ts,
 * in the warehouse's time zone; this adds enums, quantities and measures.
 */
export { formatDate, formatTime, formatDateTime, formatLong, formatNumber } from '../locale';
import { formatNumber, localeSettings } from '../locale';

/** An enum value in words: `IN_PROGRESS` → "in progress", `AT_DOCK` → "at dock". */
export function humanize(value: string | null | undefined): string {
  if (!value) return '';
  return value.toLowerCase().replace(/_/g, ' ');
}

/** The same, starting with a capital, for a value that starts a sentence or a heading. */
export function humanizeTitle(value: string | null | undefined): string {
  const words = humanize(value);
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const MISSING = '—';

/** "12 ea", "4 cs"; a missing quantity is "—", never 0 (unknown is not zero). */
export function formatQty(qty: number | null | undefined, uom?: string | null): string {
  if (qty === null || qty === undefined || Number.isNaN(qty)) return MISSING;
  return uom ? `${formatNumber(qty)} ${uom.toLowerCase()}` : formatNumber(qty);
}

/** "350 lb"; one decimal at most. */
export function formatWeight(value: number | null | undefined, unit = 'lb'): string {
  if (value === null || value === undefined || Number.isNaN(value)) return MISSING;
  return `${formatNumber(value, { maximumFractionDigits: 1 })} ${unit}`;
}

/** "48 in"; one decimal at most. */
export function formatLength(value: number | null | undefined, unit = 'in'): string {
  if (value === null || value === undefined || Number.isNaN(value)) return MISSING;
  return `${formatNumber(value, { maximumFractionDigits: 1 })} ${unit}`;
}

/** "42%", rounded to a whole number (§11). */
export function formatPercent(value: number | null | undefined): string {
  if (value === null || value === undefined || Number.isNaN(value)) return MISSING;
  return `${Math.round(value)}%`;
}

/** "2 h 05 min", "45 min" from minutes. */
export function formatDuration(minutes: number | null | undefined): string {
  if (minutes === null || minutes === undefined || Number.isNaN(minutes)) return MISSING;
  const m = Math.round(minutes);
  if (Math.abs(m) < 60) return `${m} min`;
  const h = Math.trunc(m / 60);
  const rest = Math.abs(m % 60);
  return rest ? `${h} h ${String(rest).padStart(2, '0')} min` : `${h} h`;
}

/** An amount of money: "$1,204.50". Unknown is "—", not $0.00. */
export function formatMoney(value: number | null | undefined, currency = 'USD'): string {
  if (value === null || value === undefined) return MISSING;
  return formatNumber(value, { style: 'currency', currency });
}

/**
 * A calendar day (a YYYY-MM-DD string, or a Date's own year, month and day) in the locale's short
 * form. A day is not a moment: it is never moved through a time zone, so it can't shift by one.
 */
export function formatDay(day: string | Date | null | undefined, options: Intl.DateTimeFormatOptions = { year: 'numeric', month: 'short', day: 'numeric' }): string {
  if (!day) return MISSING;
  const [y, m, d] = typeof day === 'string' ? day.slice(0, 10).split('-').map(Number) : [day.getFullYear(), day.getMonth() + 1, day.getDate()];
  if (!y || !m || !d) return MISSING;
  return new Intl.DateTimeFormat(localeSettings().locale, { ...options, timeZone: 'UTC' }).format(new Date(Date.UTC(y, m - 1, d)));
}
