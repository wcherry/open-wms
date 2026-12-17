/**
 * What can be placed on a layout plan, the built-in shape templates, and the same footprint and
 * naming rules as the server (src/layout/generate.rs), so the editor can preview names.
 */
import type { LayoutObject } from '../api-types';

export type Kind =
  | 'ZONE' | 'RACK_RUN' | 'SHELF_UNIT' | 'FLOOR_BLOCK' | 'AISLE' | 'DOCK_DOOR'
  | 'STAGING_LANE' | 'QUARANTINE_AREA' | 'WALL' | 'COLUMN' | 'SPACE';

/** The settings each kind keeps in `props`. */
export type Props = {
  bays?: number; levels?: number; positions?: number; backToBack?: boolean; levelHeights?: number[];
  countFrom?: 'START' | 'END'; aisle?: string; rows?: number; columns?: number; stack?: number;
  namingTemplate?: string; scanTemplate?: string; capacity?: number; temperature?: number | null;
  crossDock?: boolean; oneWay?: boolean; dockId?: number | null; storageId?: number | null; role?: string;
};

export type PlanObject = Omit<LayoutObject, 'props' | 'rotation' | 'height' | 'name'> & {
  kind: Kind; name: string; rotation: number; height: number; props: Props;
};

/** The plan's legend: fixed per kind, like the floor map's region colours, so a plan reads the same in every theme. */
type KindInfo = { label: string; fill: string; stroke: string; solid: boolean; generates: boolean; naming: boolean };

export const KINDS: Record<Kind, KindInfo> = {
  ZONE: { label: 'Zone', fill: '#90caf9', stroke: '#1e88e5', solid: false, generates: false, naming: false },
  RACK_RUN: { label: 'Rack run', fill: '#ffcc80', stroke: '#e65100', solid: true, generates: true, naming: true },
  SHELF_UNIT: { label: 'Shelf unit', fill: '#c5e1a5', stroke: '#558b2f', solid: true, generates: true, naming: true },
  FLOOR_BLOCK: { label: 'Floor block', fill: '#d7ccc8', stroke: '#6d4c41', solid: true, generates: true, naming: true },
  AISLE: { label: 'Aisle', fill: '#eeeeee', stroke: '#9e9e9e', solid: false, generates: false, naming: false },
  DOCK_DOOR: { label: 'Dock door', fill: '#546e7a', stroke: '#263238', solid: false, generates: false, naming: false },
  STAGING_LANE: { label: 'Staging lane', fill: '#b2ebf2', stroke: '#00838f', solid: true, generates: true, naming: false },
  QUARANTINE_AREA: { label: 'Quarantine area', fill: '#ef9a9a', stroke: '#c62828', solid: true, generates: true, naming: false },
  WALL: { label: 'Wall', fill: '#616161', stroke: '#212121', solid: true, generates: false, naming: false },
  COLUMN: { label: 'Column', fill: '#9e9e9e', stroke: '#424242', solid: true, generates: false, naming: false },
  SPACE: { label: 'Location', fill: '#e1bee7', stroke: '#6a1b9a', solid: true, generates: false, naming: false },
};

export type ShapeTemplate = { id: string; label: string; kind: Kind; width: number; depth: number; height: number; props: Props; saved?: number };

/** Typical sizes, in mm; every value can be changed once placed. */
export const BUILT_IN: ShapeTemplate[] = [
  { id: 'rack', label: 'Rack run', kind: 'RACK_RUN', width: 10 * 2700, depth: 1100, height: 7500, props: { bays: 10, levels: 5, positions: 2, countFrom: 'START', capacity: 1 } },
  { id: 'rack2', label: 'Rack run, back to back', kind: 'RACK_RUN', width: 10 * 2700, depth: 2200, height: 7500, props: { bays: 10, levels: 5, positions: 2, backToBack: true, countFrom: 'START', capacity: 1 } },
  { id: 'shelf', label: 'Shelf unit', kind: 'SHELF_UNIT', width: 5 * 1200, depth: 600, height: 2400, props: { bays: 5, levels: 5, positions: 4, countFrom: 'START', capacity: 1 } },
  { id: 'floor', label: 'Floor block', kind: 'FLOOR_BLOCK', width: 5 * 1200, depth: 4 * 1000, height: 0, props: { rows: 4, columns: 5, stack: 1 } },
  { id: 'aisle', label: 'Aisle, two way', kind: 'AISLE', width: 27_000, depth: 3500, height: 0, props: { oneWay: false } },
  { id: 'aisle1', label: 'Aisle, one way', kind: 'AISLE', width: 27_000, depth: 2400, height: 0, props: { oneWay: true } },
  { id: 'dock', label: 'Dock door', kind: 'DOCK_DOOR', width: 3000, depth: 600, height: 0, props: {} },
  { id: 'lane', label: 'Staging lane', kind: 'STAGING_LANE', width: 4000, depth: 1500, height: 0, props: { crossDock: true, capacity: 4 } },
  { id: 'quarantine', label: 'Quarantine area', kind: 'QUARANTINE_AREA', width: 4000, depth: 3000, height: 0, props: { capacity: 6 } },
  { id: 'zone', label: 'Zone', kind: 'ZONE', width: 20_000, depth: 12_000, height: 0, props: { role: 'RESERVE' } },
  { id: 'wall', label: 'Wall', kind: 'WALL', width: 10_000, depth: 200, height: 0, props: {} },
  { id: 'column', label: 'Column', kind: 'COLUMN', width: 400, depth: 400, height: 0, props: {} },
];

export type Rect = { x: number; y: number; w: number; h: number };

/** At 90° and 270° an object's width and depth swap on the floor. */
export function footprint(o: Pick<PlanObject, 'x' | 'y' | 'width' | 'depth' | 'rotation'>): Rect {
  const turned = o.rotation % 180 !== 0;
  return { x: o.x, y: o.y, w: turned ? o.depth : o.width, h: turned ? o.width : o.depth };
}

export function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

/** A point in the object's frame (u along its width, v along its depth) on the floor. */
export function toFloor(o: PlanObject, u: number, v: number): [number, number] {
  const { x, y, width: w, depth: d } = o;
  switch (o.rotation) {
    case 90: return [x + d - v, y + u];
    case 180: return [x + w - u, y + d - v];
    case 270: return [x + v, y + w - u];
    default: return [x + u, y + v];
  }
}

export function newKey(): string {
  return typeof crypto !== 'undefined' && 'randomUUID' in crypto
    ? crypto.randomUUID()
    : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

/** A, B, … Z, AA, AB, … */
export function letters(n: number): string {
  let out = '';
  let m = Math.max(1, n);
  while (m > 0) {
    out = String.fromCharCode(65 + ((m - 1) % 26)) + out;
    m = Math.floor((m - 1) / 26);
  }
  return out;
}

export type NameParts = { name?: string; aisle?: string; bay?: number; level?: number; position?: number; side?: string; row?: number; col?: number };

export const TEMPLATE_HELP = '{aisle} {bay} {level} {pos} (A, B…) {position} (1, 2…) {side} {row} {col} {name}; pad a number with :2, as in {bay:02}';

/** Fills a naming template such as `{aisle}-{bay:02}-{level}{pos}`; throws on a bad placeholder. */
export function renderTemplate(template: string, parts: NameParts): string {
  return template.replace(/\{([^}]*)\}|\}/g, (whole, token: string | undefined) => {
    if (token === undefined) throw new Error('A stray } in the template');
    const [key, widthText] = token.split(':');
    const width = widthText === undefined ? 0 : Number(widthText);
    if (Number.isNaN(width)) throw new Error(`Bad width in {${token}}`);
    const num = (n = 0) => String(n).padStart(width, '0');
    switch (key) {
      case 'name': return parts.name ?? '';
      case 'aisle': return parts.aisle ?? '';
      case 'side': return parts.side ?? '';
      case 'pos': return letters(parts.position ?? 1);
      case 'position': return num(parts.position);
      case 'bay': return num(parts.bay);
      case 'level': return num(parts.level);
      case 'row': return num(parts.row);
      case 'col': return num(parts.col);
      default: throw new Error(`Unknown placeholder {${key}}`);
    }
  }).replace(/\{[^}]*$/, () => { throw new Error('An unclosed { in the template'); });
}

/** How many locations an object makes when published. */
export function slotCount(o: PlanObject): number {
  const p = o.props;
  switch (o.kind) {
    case 'RACK_RUN':
    case 'SHELF_UNIT':
      return Math.max(1, p.bays ?? 1) * Math.max(1, p.levels ?? 1) * Math.max(1, p.positions ?? 1) * (p.backToBack ? 2 : 1);
    case 'FLOOR_BLOCK':
      return Math.max(1, p.rows ?? 1) * Math.max(1, p.columns ?? 1);
    case 'STAGING_LANE':
    case 'QUARANTINE_AREA':
      return 1;
    default:
      return 0;
  }
}

/** The first and last few location names an object makes, or the template's error. */
export function previewNames(o: PlanObject, count = 3): { names: string[]; error?: string } {
  const p = o.props;
  const base: NameParts = { name: o.name.trim(), aisle: (p.aisle ?? '').trim() };
  const template = (p.namingTemplate ?? '').trim();
  try {
    if (o.kind === 'STAGING_LANE' || o.kind === 'QUARANTINE_AREA') {
      return { names: [template ? renderTemplate(template, { ...base, bay: 0, level: 0, position: 0 }) : base.name ?? ''] };
    }
    if (!template) return { names: [], error: 'Needs a naming template' };
    if (p.backToBack && o.kind !== 'FLOOR_BLOCK' && !template.includes('{side')) {
      return { names: [], error: 'Back to back: put {side} in the template to tell side A from side B' };
    }
    const parts: NameParts[] = [];
    if (o.kind === 'FLOOR_BLOCK') {
      const rows = Math.max(1, p.rows ?? 1);
      const cols = Math.max(1, p.columns ?? 1);
      for (let r = 1; r <= rows; r++) for (let c = 1; c <= cols; c++) parts.push({ ...base, row: r, col: c, bay: c, level: 1, position: r });
    } else {
      const bays = Math.max(1, p.bays ?? 1);
      const levels = Math.max(1, p.levels ?? 1);
      const positions = Math.max(1, p.positions ?? 1);
      const sides = p.backToBack ? 2 : 1;
      const total = bays * levels * positions * sides;
      // Only the first and last few, without walking every slot of a big rack. As on the server,
      // each side numbers its positions from 1; {side} tells them apart.
      const at = (i: number): NameParts => {
        const pos = (i % positions) + 1;
        const level = (Math.floor(i / positions) % levels) + 1;
        const bayIndex = Math.floor(i / (positions * levels)) % bays;
        const side = Math.floor(i / (positions * levels * bays)) + 1;
        const bay = p.countFrom === 'END' ? bays - bayIndex : bayIndex + 1;
        return { ...base, bay, level, position: pos, side: sides === 2 ? letters(side) : '' };
      };
      const idx = total <= count * 2 ? [...Array(total).keys()] : [...Array(count).keys(), ...[...Array(count).keys()].map((k) => total - count + k)];
      return { names: idx.map((i) => renderTemplate(template, at(i))) };
    }
    const idx = parts.length <= count * 2 ? parts : [...parts.slice(0, count), ...parts.slice(-count)];
    return { names: idx.map((pp) => renderTemplate(template, pp)) };
  } catch (e) {
    return { names: [], error: e instanceof Error ? e.message : String(e) };
  }
}

/** A plan object from a server object, with defaults filled in. */
export function fromServer(o: LayoutObject): PlanObject {
  return { ...o, kind: o.kind as Kind, name: o.name ?? '', rotation: o.rotation ?? 0, height: o.height ?? 0, region: o.region ?? null, props: (o.props ?? {}) as Props };
}

export function toServer(o: PlanObject): LayoutObject {
  return { ...o, region: o.region?.trim() ? o.region.trim() : null, props: o.props as Record<string, unknown> };
}

/** A new object from a template, centred on a floor point. */
export function place(t: ShapeTemplate, centre: [number, number], snapTo: (mm: number) => number, namingTemplate?: string): PlanObject {
  const props: Props = { ...t.props };
  if (KINDS[t.kind].naming && !props.namingTemplate && namingTemplate) props.namingTemplate = namingTemplate;
  return {
    objectKey: newKey(),
    kind: t.kind,
    name: '',
    x: Math.max(0, snapTo(centre[0] - t.width / 2)),
    y: Math.max(0, snapTo(centre[1] - t.depth / 2)),
    rotation: 0,
    width: t.width,
    depth: t.depth,
    height: t.height,
    region: null,
    props,
  };
}

/** Rotate a quarter turn clockwise about the footprint's centre. */
export function rotate(o: PlanObject): PlanObject {
  const before = footprint(o);
  const rotation = (o.rotation + 90) % 360;
  const after = footprint({ ...o, rotation });
  const cx = before.x + before.w / 2;
  const cy = before.y + before.h / 2;
  return { ...o, rotation, x: Math.max(0, Math.round(cx - after.w / 2)), y: Math.max(0, Math.round(cy - after.h / 2)) };
}
