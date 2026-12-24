import { floorReady } from '../theme/themes/floorReady';
import { levelHeights, maxLevels, slotBoxes, solidBoxes } from './geometry3d';
import { PlanObject, previewNames, slotCount } from './shapes';

const rack = (over: Partial<PlanObject> = {}, props: PlanObject['props'] = {}): PlanObject => ({
  objectKey: 'r', kind: 'RACK_RUN', name: 'Run', x: 1000, y: 2000, rotation: 0, width: 27_000, depth: 1100, height: 7500, region: null,
  props: { bays: 10, levels: 5, positions: 2, aisle: 'C', namingTemplate: '{aisle}-{bay:02}-{level}{pos}', ...props }, ...over,
});

const centre = (b: { rect: { x: number; y: number; w: number; h: number } }) => [b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2];

describe('3D slots', () => {
  it('makes one box per location the server generates, with the same names', () => {
    const o = rack();
    const boxes = slotBoxes(o);
    expect(boxes).toHaveLength(slotCount(o));
    const names = boxes.map((b) => b.name);
    expect(new Set(names).size).toBe(names.length);
    // The server's own example (generate.rs): bay 7, level 3, position 2.
    expect(boxes.find((b) => b.bay === 7 && b.level === 3 && b.position === 2)?.name).toBe('C-07-3B');
    const preview = previewNames(o).names;
    expect(names).toEqual(expect.arrayContaining(preview));
  });

  it('numbers side B after side A, as the locations are stored', () => {
    const boxes = slotBoxes(rack({ depth: 2200 }, { bays: 1, levels: 1, positions: 2, backToBack: true, namingTemplate: '{side}{position}' }));
    expect(boxes.map((b) => [b.position, b.name])).toEqual([[1, 'A1'], [2, 'A2'], [3, 'B1'], [4, 'B2']]);
    // Side A faces the front (the far half of the depth), side B the back.
    expect(centre(boxes[0])[1]).toBeGreaterThan(centre(boxes[2])[1]);
  });

  it('turns with the run, like the server', () => {
    // generate.rs: at 90° bay 1's centre is at (1000 + 550, 2000 + 1350).
    const boxes = slotBoxes(rack({ rotation: 90 }, { bays: 10, levels: 1, positions: 1, namingTemplate: '{bay}' }));
    expect(centre(boxes[0])).toEqual([1550, 3350]);
  });

  it('stacks levels by their heights and counts bays from the end', () => {
    expect(levelHeights(3, 5000, [1000])).toEqual([1000, 2000, 2000]);
    const boxes = slotBoxes(rack({ height: 5000 }, { bays: 3, levels: 3, positions: 1, levelHeights: [1000], countFrom: 'END', namingTemplate: '{bay}-{level}' }));
    const firstBay = boxes.filter((b) => b.rect.x < 2000);
    expect(firstBay.map((b) => b.bay)).toEqual([3, 3, 3]);
    expect(firstBay.map((b) => Math.round(b.z))).toEqual([40, 1080, 3080]);
  });

  it('covers floor blocks and lanes, and draws the rest as solids', () => {
    const block: PlanObject = { ...rack(), kind: 'FLOOR_BLOCK', props: { rows: 3, columns: 4, stack: 2, namingTemplate: 'F{row}{col}' } };
    expect(slotBoxes(block)).toHaveLength(12);
    const lane: PlanObject = { ...rack(), kind: 'STAGING_LANE', name: 'XD-1', props: {} };
    expect(slotBoxes(lane).map((b) => b.name)).toEqual(['XD-1']);
    const wall: PlanObject = { ...rack(), objectKey: 'w', kind: 'WALL', height: 0, props: {} };
    expect(slotBoxes(wall)).toEqual([]);
    expect(solidBoxes([wall], 8000, floorReady.palettes.light.map.kinds)[0].h).toBe(8000);
    expect(maxLevels([rack(), block])).toBe(5);
  });
});
