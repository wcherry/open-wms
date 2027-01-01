/**
 * Dates and times in the warehouse's time zone and locale (design.md §15.9, KI-43).
 *
 * The server sends times as UTC. They are shown in the `time_zone` setting (an IANA name) and
 * formatted for the `country_code` setting (a locale such as en-US), not in the browser's zone,
 * so a 08:00 shift reads 08:00 wherever the office is.
 *
 * A warehouse may override `time_zone` (KI-52). Pass the warehouse a time belongs to, and it shows
 * in that warehouse's zone; without one it shows in the global zone.
 */
import { api } from './service';

export type LocaleSettings = { timeZone: string; locale: string };

const DEFAULTS: LocaleSettings = { timeZone: 'UTC', locale: 'en-US' };
let current: LocaleSettings = { ...DEFAULTS };
/** Each warehouse's own `time_zone`, where it overrides the global one. */
let warehouseZones: Record<number, string> = {};

const validZone = (zone: string) => {
  try {
    new Intl.DateTimeFormat('en-US', { timeZone: zone });
    return true;
  } catch {
    return false;
  }
};

function valid(settings: Partial<LocaleSettings>): LocaleSettings {
  const next = { ...DEFAULTS, ...Object.fromEntries(Object.entries(settings).filter(([, v]) => v)) } as LocaleSettings;
  try {
    new Intl.DateTimeFormat(next.locale, { timeZone: next.timeZone });
    return next;
  } catch {
    return { ...DEFAULTS };
  }
}

export function configureLocale(settings: Partial<LocaleSettings>, zones: Record<number, string> = {}) {
  current = valid(settings);
  warehouseZones = Object.fromEntries(Object.entries(zones).filter(([, z]) => z && validZone(z)));
}

/** The zone times of [warehouseId] show in: its own override, else the global zone. */
export function timeZoneFor(warehouseId?: number | null): string {
  return (warehouseId != null && warehouseZones[warehouseId]) || current.timeZone;
}

export function localeSettings(): LocaleSettings {
  return current;
}

/** Reads the global (warehouse 0) time_zone and country_code settings, and each warehouse's time_zone. */
export async function loadLocale(): Promise<LocaleSettings> {
  const settings = await api<{ warehouseId: number; name: string; value: string }[]>('GET', '/api/settings');
  const global = (name: string) => settings.find((s) => s.warehouseId === 0 && s.name === name)?.value;
  const zones = Object.fromEntries(settings.filter((s) => s.warehouseId !== 0 && s.name === 'time_zone' && s.value).map((s) => [s.warehouseId, s.value]));
  configureLocale({ timeZone: global('time_zone'), locale: global('country_code') }, zones);
  return current;
}

type When = Date | string | number | null | undefined;

/** The date and time parts of `value` in the warehouse's zone. */
function parts(value: Date | string | number, warehouseId?: number | null) {
  const date = new Date(value);
  const fields = new Intl.DateTimeFormat('en-CA', {
    timeZone: timeZoneFor(warehouseId), year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).formatToParts(date);
  const get = (t: string) => fields.find((f) => f.type === t)?.value ?? '';
  return { year: get('year'), month: get('month'), day: get('day'), hour: get('hour'), minute: get('minute') };
}

const empty = (value: unknown) => value === null || value === undefined || value === '' || Number.isNaN(new Date(value as string).getTime());

/** YYYY-MM-DD in the warehouse zone (sortable; used in tables). */
export function formatDate(value: When, warehouseId?: number | null): string {
  if (empty(value)) return '';
  const p = parts(value as Date, warehouseId);
  return `${p.year}-${p.month}-${p.day}`;
}

/** H:MM (24-hour) in the warehouse zone. */
export function formatTime(value: When, warehouseId?: number | null): string {
  if (empty(value)) return '';
  const p = parts(value as Date, warehouseId);
  return `${Number(p.hour)}:${p.minute}`;
}

export function formatDateTime(value: When, warehouseId?: number | null): string {
  if (empty(value)) return '';
  return `${formatDate(value, warehouseId)} ${formatTime(value, warehouseId)}`;
}

/** A long, locale-formatted date and time, e.g. for printouts. */
export function formatLong(value: When, warehouseId?: number | null): string {
  if (empty(value)) return '';
  return new Intl.DateTimeFormat(current.locale, { timeZone: timeZoneFor(warehouseId), dateStyle: 'medium', timeStyle: 'short' }).format(new Date(value as Date));
}

/** A number formatted for the locale. */
export function formatNumber(n: number | null | undefined, options?: Intl.NumberFormatOptions): string {
  if (n === null || n === undefined) return '–';
  return n.toLocaleString(current.locale, options);
}
