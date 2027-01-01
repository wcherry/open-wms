import { formatDay, formatDuration, formatLength, formatMoney, formatPercent, formatQty, formatWeight, humanize, humanizeTitle } from './format';
import { configureLocale, formatDateTime, formatLong, loadLocale, localeSettings, timeZoneFor } from '../locale';

it('humanizes enum values', () => {
  expect(humanize('IN_PROGRESS')).toBe('in progress');
  expect(humanize('PARTIALLY_SHIPPED')).toBe('partially shipped');
  expect(humanizeTitle('AT_DOCK')).toBe('At dock');
  expect(humanize(null)).toBe('');
});

it('writes quantities and measures with their units, and unknown as a dash', () => {
  expect(formatQty(12, 'EA')).toBe('12 ea');
  expect(formatQty(1200)).toBe('1,200');
  expect(formatQty(null, 'ea')).toBe('—');
  expect(formatQty(0, 'ea')).toBe('0 ea');
  expect(formatWeight(350.25)).toBe('350.3 lb');
  expect(formatLength(48)).toBe('48 in');
  expect(formatWeight(undefined)).toBe('—');
  expect(formatPercent(41.6)).toBe('42%');
  expect(formatPercent(null)).toBe('—');
});

it('writes durations', () => {
  expect(formatDuration(45)).toBe('45 min');
  expect(formatDuration(125)).toBe('2 h 05 min');
  expect(formatDuration(120)).toBe('2 h');
  expect(formatDuration(null)).toBe('—');
});

describe('money and days', () => {
  const before = localeSettings();
  afterEach(() => configureLocale(before));
  it('formats money and keeps unknown as a dash', () => {
    expect(formatMoney(1204.5)).toBe('$1,204.50');
    expect(formatMoney(null)).toBe('—');
  });
  it('never shifts a calendar day through a time zone', () => {
    configureLocale({ timeZone: 'Pacific/Kiritimati', locale: 'en-US' });
    expect(formatDay('2026-12-23')).toBe('Dec 23, 2026');
    expect(formatDay('2026-12-23', { weekday: 'short', month: 'numeric', day: 'numeric' })).toBe('Wed, 12/23');
    expect(formatDay(new Date(2026, 0, 2))).toBe('Jan 2, 2026');
    expect(formatDay(undefined)).toBe('—');
  });
});

describe('warehouse time zones (KI-52)', () => {
  const before = localeSettings();
  afterEach(() => { configureLocale(before); vi.restoreAllMocks(); });
  const at = '2027-01-15T14:30:00Z';
  it('shows a time in its warehouse\'s own zone, else the global one', () => {
    configureLocale({ timeZone: 'America/New_York', locale: 'en-US' }, { 2: 'America/Los_Angeles', 3: 'Not/AZone' });
    expect(formatDateTime(at)).toBe('2027-01-15 9:30');
    expect(formatDateTime(at, 1)).toBe('2027-01-15 9:30');
    expect(formatDateTime(at, 2)).toBe('2027-01-15 6:30');
    expect(formatLong(at, 2)).toContain('6:30');
    // An unknown zone is ignored, never an error
    expect(timeZoneFor(3)).toBe('America/New_York');
    expect(timeZoneFor(null)).toBe('America/New_York');
  });
  it('reads each warehouse\'s time_zone override with the global settings', async () => {
    const settings = [
      { warehouseId: 0, name: 'time_zone', value: 'Europe/London' },
      { warehouseId: 0, name: 'country_code', value: 'en-GB' },
      { warehouseId: 2, name: 'time_zone', value: 'Asia/Tokyo' },
      { warehouseId: 2, name: 'pick_strategy', value: 'FEFO' },
    ];
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response(JSON.stringify(settings), { status: 200, headers: { 'Content-Type': 'application/json' } }));
    await loadLocale();
    expect(timeZoneFor(undefined)).toBe('Europe/London');
    expect(timeZoneFor(1)).toBe('Europe/London');
    expect(timeZoneFor(2)).toBe('Asia/Tokyo');
    expect(formatDateTime(at, 2)).toBe('2027-01-15 23:30');
  });
});
