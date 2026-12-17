/** Layout sizes are stored in integer millimetres and shown in feet or metres (design.md §25). */
export type Units = 'FT' | 'M';

export const MM_PER_FT = 304.8;

/** The snapping step: 6 inches, or 100 mm. */
export function snapStep(units: Units): number {
  return units === 'FT' ? 152.4 : 100;
}

export function snap(mm: number, units: Units): number {
  const step = snapStep(units);
  return Math.round(Math.round(mm / step) * step);
}

/** A length for an input field: feet or metres, to 2 decimals, without trailing zeros. */
export function toDisplay(mm: number, units: Units): number {
  const value = units === 'FT' ? mm / MM_PER_FT : mm / 1000;
  return Math.round(value * 100) / 100;
}

export function fromDisplay(value: number, units: Units): number {
  return Math.round(units === 'FT' ? value * MM_PER_FT : value * 1000);
}

export function unitLabel(units: Units): string {
  return units === 'FT' ? 'ft' : 'm';
}

/** "12.5 ft" or "3.81 m". */
export function formatLength(mm: number, units: Units): string {
  return `${toDisplay(mm, units)} ${unitLabel(units)}`;
}
