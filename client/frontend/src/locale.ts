/**
 * Dates and times in the warehouse's time zone and locale (design.md §15.9, KI-43).
 *
 * The server sends times as UTC. They are shown in the `time_zone` setting (an IANA name) and
 * formatted for the `country_code` setting (a locale such as en-US), not in the browser's zone,
 * so a 08:00 shift reads 08:00 wherever the office is.
 */
import { api } from './service';

export type LocaleSettings = { timeZone: string; locale: string };

const DEFAULTS: LocaleSettings = { timeZone: 'UTC', locale: 'en-US' };
let current: LocaleSettings = { ...DEFAULTS };

function valid(settings: Partial<LocaleSettings>): LocaleSettings {
  const next = { ...DEFAULTS, ...Object.fromEntries(Object.entries(settings).filter(([, v]) => v)) } as LocaleSettings;
  try {
    new Intl.DateTimeFormat(next.locale, { timeZone: next.timeZone });
    return next;
  } catch {
    return { ...DEFAULTS };
  }
}

export function configureLocale(settings: Partial<LocaleSettings>) {
  current = valid(settings);
}

export function localeSettings(): LocaleSettings {
  return current;
}

/** Reads the global (warehouse 0) time_zone and country_code settings. */
export async function loadLocale(): Promise<LocaleSettings> {
  const settings = await api<{ warehouseId: number; name: string; value: string }[]>('GET', '/api/settings');
  const global = (name: string) => settings.find((s) => s.warehouseId === 0 && s.name === name)?.value;
  configureLocale({ timeZone: global('time_zone'), locale: global('country_code') });
  return current;
}

/** The date and time parts of `value` in the configured zone. */
function parts(value: Date | string | number) {
  const date = new Date(value);
  const fields = new Intl.DateTimeFormat('en-CA', {
    timeZone: current.timeZone, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).formatToParts(date);
  const get = (t: string) => fields.find((f) => f.type === t)?.value ?? '';
  return { year: get('year'), month: get('month'), day: get('day'), hour: get('hour'), minute: get('minute') };
}

const empty = (value: unknown) => value === null || value === undefined || value === '' || Number.isNaN(new Date(value as string).getTime());

/** YYYY-MM-DD in the warehouse zone (sortable; used in tables). */
export function formatDate(value: Date | string | number | null | undefined): string {
  if (empty(value)) return '';
  const p = parts(value as Date);
  return `${p.year}-${p.month}-${p.day}`;
}

/** H:MM (24-hour) in the warehouse zone. */
export function formatTime(value: Date | string | number | null | undefined): string {
  if (empty(value)) return '';
  const p = parts(value as Date);
  return `${Number(p.hour)}:${p.minute}`;
}

export function formatDateTime(value: Date | string | number | null | undefined): string {
  if (empty(value)) return '';
  return `${formatDate(value)} ${formatTime(value)}`;
}

/** A long, locale-formatted date and time, e.g. for printouts. */
export function formatLong(value: Date | string | number | null | undefined): string {
  if (empty(value)) return '';
  return new Intl.DateTimeFormat(current.locale, { timeZone: current.timeZone, dateStyle: 'medium', timeStyle: 'short' }).format(new Date(value as Date));
}

/** A number formatted for the locale. */
export function formatNumber(n: number | null | undefined, options?: Intl.NumberFormatOptions): string {
  if (n === null || n === undefined) return '–';
  return n.toLocaleString(current.locale, options);
}
