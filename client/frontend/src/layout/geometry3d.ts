/**
 * The 3D model of a plan, in millimetres on the floor (x across, y down the plan, z up). Slots
 * follow the server's generator (src/layout/generate.rs) exactly, so each box is one location:
 * same bay, level and position numbers, same place, same name.
 */
import type { MapTokens } from '../theme';
import { Kind, letters, NameParts, PlanObject, renderTemplate, Rect, toFloor } from './shapes';

/** One location's box. `position` is numbered as stored: side B of a back-to-back run continues after side A. */
export type SlotBox = {
  objectKey: string;
  bay: number;
  level: number;
  position: number;
  name: string;
  /** Floor rectangle and height span */
  rect: Rect;
  z: number;
  h: number;
};

/** Anything else drawn: walls, columns, zones, aisles, lanes, doors. */
export type SolidBox = { objectKey: string; kind: Kind; rect: Rect; z: number; h: number; color: string; opacity: number };

/** Box rectangles a little smaller than their cell, so neighbouring locations read apart. */
const GAP = 0.06;

/** The floor rectangle of a region of an object, given in its own frame. */
export function rectToFloor(o: PlanObject, u: number, v: number, w: number, d: number): Rect {
  const [x1, y1] = toFloor(o, u, v);
  const [x2, y2] = toFloor(o, u + w, v + d);
  return { x: Math.min(x1, x2), y: Math.min(y1, y2), w: Math.abs(x2 - x1), h: Math.abs(y2 - y1) };
}

function shrink(r: Rect, by = GAP): Rect {
  return { x: r.x + (r.w * by) / 2, y: r.y + (r.h * by) / 2, w: r.w * (1 - by), h: r.h * (1 - by) };
}

/** Level heights as the server shares them: the ones given, then the rest of the height evenly. */
export function levelHeights(levels: number, height: number, given: number[] = []): number[] {
  const set = given.filter((h) => h > 0).slice(0, levels);
  const used = set.reduce((a, b) => a + b, 0);
  const left = levels - set.length;
  const each = left > 0 ? Math.max(1, Math.floor(Math.max(0, height - used) / left)) : 0;
  return [...set, ...Array(left).fill(each)];
}

function nameOf(template: string, parts: NameParts): string {
  if (!template) return '';
  try {
    return renderTemplate(template, parts);
  } catch {
    return '';
  }
}

/** Every location box of an object (none for objects that don't make locations). */
export function slotBoxes(o: PlanObject): SlotBox[] {
  const p = o.props;
  const template = (p.namingTemplate ?? '').trim();
  const base: NameParts = { name: o.name.trim(), aisle: (p.aisle ?? '').trim() };
  const out: SlotBox[] = [];
  if (o.kind === 'RACK_RUN' || o.kind === 'SHELF_UNIT') {
    const bays = Math.max(1, p.bays ?? 1);
    const levels = Math.max(1, p.levels ?? 1);
    const positions = Math.max(1, p.positions ?? 1);
    const sides = p.backToBack ? 2 : 1;
    const heights = levelHeights(levels, o.height > 0 ? o.height : levels * 1500, p.levelHeights);
    const bayW = o.width / bays;
    const posW = bayW / positions;
    const sideD = o.depth / sides;
    for (let side = 1; side <= sides; side++) {
      const v0 = side === 1 ? o.depth - sideD : 0;
      for (let i = 1; i <= bays; i++) {
        const bay = p.countFrom === 'END' ? bays - i + 1 : i;
        let z = 0;
        for (let level = 1; level <= levels; level++) {
          const levelH = heights[level - 1];
          for (let pos = 1; pos <= positions; pos++) {
            const u0 = (i - 1) * bayW + (pos - 1) * posW;
            const name = nameOf(template, { ...base, bay, level, position: pos, side: sides === 2 ? letters(side) : '' });
            out.push({
              objectKey: o.objectKey, bay, level, position: (side - 1) * positions + pos, name,
              rect: shrink(rectToFloor(o, u0, v0, posW, sideD)), z: z + levelH * 0.04, h: levelH * 0.82,
            });
          }
          z += levelH;
        }
      }
    }
  } else if (o.kind === 'FLOOR_BLOCK') {
    const rows = Math.max(1, p.rows ?? 1);
    const cols = Math.max(1, p.columns ?? 1);
    const cellW = o.width / cols;
    const cellD = o.depth / rows;
    const h = o.height > 0 ? o.height : 1200 * Math.max(1, p.stack ?? 1);
    for (let row = 1; row <= rows; row++) {
      for (let col = 1; col <= cols; col++) {
        const name = nameOf(template, { ...base, bay: col, level: 1, position: row, row, col });
        out.push({
          objectKey: o.objectKey, bay: col, level: 1, position: row, name,
          rect: shrink(rectToFloor(o, (col - 1) * cellW, (row - 1) * cellD, cellW, cellD), 0.12), z: 0, h,
        });
      }
    }
  } else if (o.kind === 'STAGING_LANE' || o.kind === 'QUARANTINE_AREA') {
    const name = template ? nameOf(template, { ...base, bay: 0, level: 0, position: 0 }) : o.name;
    out.push({ objectKey: o.objectKey, bay: 0, level: 0, position: 0, name, rect: rectToFloor(o, 0, 0, o.width, o.depth), z: 0, h: 60 });
  }
  return out;
}

/** The objects that aren't locations, as boxes, in the theme's kind colours. `clearHeight` sizes walls and columns without a height. */
export function solidBoxes(objects: PlanObject[], clearHeight: number, kinds: MapTokens['kinds']): SolidBox[] {
  const tall = clearHeight > 0 ? clearHeight : 9000;
  return objects.flatMap((o): SolidBox[] => {
    const rect = rectToFloor(o, 0, 0, o.width, o.depth);
    const info = kinds[o.kind];
    const box = (z: number, h: number, opacity = 1, color = info.fill): SolidBox => ({ objectKey: o.objectKey, kind: o.kind, rect, z, h, color, opacity });
    switch (o.kind) {
      case 'WALL': return [box(0, o.height > 0 ? o.height : tall, 1, info.stroke)];
      case 'COLUMN': return [box(0, tall, 1, info.stroke)];
      case 'ZONE': return [box(0, 15, 0.25)];
      case 'AISLE': return [box(0, 10, 0.9)];
      case 'DOCK_DOOR': return [box(0, 3000, 0.85, info.stroke)];
      case 'SPACE': return [box(0, o.height > 0 ? o.height : 1500, 0.7)];
      case 'RACK_RUN':
      case 'SHELF_UNIT':
        // The frame's footprint on the floor, under the slots
        return [box(0, 20, 0.5, info.stroke)];
      default: return [];
    }
  });
}

/** The key that finds an overlay location for a slot. */
export function slotKey(objectKey: string, bay: number, level: number, position: number): string {
  return `${objectKey}|${bay}|${level}|${position}`;
}

/** The highest level any rack or shelf has, for the level filter. */
export function maxLevels(objects: PlanObject[]): number {
  return objects.reduce((m, o) => ((o.kind === 'RACK_RUN' || o.kind === 'SHELF_UNIT') ? Math.max(m, o.props.levels ?? 1) : m), 1);
}
