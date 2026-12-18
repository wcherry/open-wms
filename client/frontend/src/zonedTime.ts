/**
 * Times in a named time zone (a warehouse's), whatever the browser's zone: the dock schedule and
 * the carrier portal show and take times as the warehouse's clock reads them (design.md §19.1).
 */

function parts(date: Date, timeZone: string) {
  const p = new Intl.DateTimeFormat('en-CA', {
    timeZone, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).formatToParts(date);
  const get = (t: string) => p.find((x) => x.type === t)?.value ?? '00';
  return { date: `${get('year')}-${get('month')}-${get('day')}`, hour: Number(get('hour')), minute: Number(get('minute')) };
}

/** The local day (YYYY-MM-DD) and minutes after local midnight of a UTC time. */
export function localParts(iso: string | Date, timeZone: string): { date: string; minutes: number } {
  const p = parts(new Date(iso), timeZone);
  return { date: p.date, minutes: p.hour * 60 + p.minute };
}

/** HH:MM on the zone's clock. */
export function localHHMM(iso: string | Date, timeZone: string): string {
  const { minutes } = localParts(iso, timeZone);
  return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
}

/** A wall-clock time on a local day in the zone, as a UTC ISO string. */
export function zonedToUtc(date: string, hhmm: string, timeZone: string): string {
  const [y, mo, d] = date.split('-').map(Number);
  const [h, mi] = hhmm.split(':').map(Number);
  const wanted = Date.UTC(y, mo - 1, d, h, mi);
  // Guess, then correct by the zone's offset at the guess (twice, for DST edges)
  let t = wanted;
  for (let i = 0; i < 2; i++) {
    const p = parts(new Date(t), timeZone);
    const [py, pm, pd] = p.date.split('-').map(Number);
    const shown = Date.UTC(py, pm - 1, pd, p.hour, p.minute);
    t += wanted - shown;
  }
  return new Date(t).toISOString().replace('.000Z', 'Z');
}

/** Today in the zone. */
export function localToday(timeZone: string): string {
  return localParts(new Date(), timeZone).date;
}

/** The day `n` days after `date` (YYYY-MM-DD). */
export function addDays(date: string, n: number): string {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d + n)).toISOString().slice(0, 10);
}
