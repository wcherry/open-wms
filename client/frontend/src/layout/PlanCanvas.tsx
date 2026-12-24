/**
 * The 2D plan: the floor drawn to scale in millimetres, with pan (drag the floor), zoom (wheel or
 * the buttons), a grid, and in edit mode dragging, corner resize handles and placing templates.
 */
import React from 'react';
import { Box, IconButton, Stack, Tooltip } from '@mui/material';
import { Add, CenterFocusStrong, Remove } from '@mui/icons-material';
import { footprint, KINDS, PlanObject, Rect, ShapeTemplate, toFloor } from './shapes';
import { snap, snapStep, Units } from './units';
import { useAppTheme } from '../theme';
import type { ThemeTokens } from '../theme';
import type { Level, Route } from '../api-types';
import { RouteLayer } from './route';

/**
 * How an overlay shades an object: `ratio` (0–1) fills it from the bottom like a gauge;
 * otherwise the whole object is tinted, `intensity` (0–1) strong. The colour comes from the level.
 */
export type Shade = { level: Level; label: string; ratio?: number; intensity: number };

export function levelColor(level: Level, tokens: ThemeTokens): string {
  switch (level) {
    case 'ALERT': return tokens.error;
    case 'WARN': return tokens.warning;
    case 'OK': return tokens.success;
    default: return tokens.info;
  }
}

export type Viewport = { x: number; y: number; w: number; h: number };

type Drag =
  | { mode: 'move'; start: [number, number]; origin: Map<string, [number, number]>; moved: boolean }
  | { mode: 'resize'; key: string; corner: 'nw' | 'ne' | 'sw' | 'se'; start: [number, number]; rect: Rect }
  | { mode: 'pan'; startClient: [number, number]; view: Viewport; moved: boolean };

export type PlanCanvasProps = {
  floor: { width: number; depth: number };
  objects: PlanObject[];
  units: Units;
  selected: string[];
  onSelect: (keys: string[]) => void;
  editable?: boolean;
  /** Live while dragging (`commit` false), then once more when the drag ends */
  onChange?: (objects: PlanObject[], commit: boolean) => void;
  /** A template waiting to be placed with a click */
  placing?: ShapeTemplate | null;
  onPlace?: (template: ShapeTemplate, at: [number, number]) => void;
  /** Templates dragged from the palette, by id */
  onDropTemplate?: (templateId: string, at: [number, number]) => void;
  /** Objects with problems, drawn in red */
  flagged?: Set<string>;
  /** A live overlay's shading per object */
  shade?: Map<string, Shade>;
  /** A pick route drawn over the plan */
  route?: Route;
  height?: number | string;
};

/** Keeps the pointer events coming while dragging off the shape; some browsers refuse an unknown pointer. */
function capture(e: React.PointerEvent) {
  try {
    (e.target as Element).setPointerCapture?.(e.pointerId);
  } catch {
    // Dragging still works while the pointer stays over the plan.
  }
}

function grid(units: Units): { minor: number; major: number } {
  return units === 'FT' ? { minor: 5 * 304.8, major: 50 * 304.8 } : { minor: 1000, major: 10_000 };
}

function fitView(floor: { width: number; depth: number }): Viewport {
  const pad = Math.max(floor.width, floor.depth) * 0.04;
  return { x: -pad, y: -pad, w: floor.width + pad * 2, h: floor.depth + pad * 2 };
}

export default function PlanCanvas(props: PlanCanvasProps) {
  const { floor, objects, units, selected, onSelect, editable, onChange, placing, onPlace, onDropTemplate, flagged, shade, route } = props;
  const { tokens } = useAppTheme();
  const svgRef = React.useRef<SVGSVGElement>(null);
  const [view, setView] = React.useState<Viewport>(() => fitView(floor));
  const [drag, setDrag] = React.useState<Drag | null>(null);
  const [pxWidth, setPxWidth] = React.useState(1000);

  React.useEffect(() => setView(fitView(floor)), [floor.width, floor.depth]);
  React.useEffect(() => {
    const el = svgRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(([e]) => setPxWidth(e.contentRect.width || 1000));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // The viewBox keeps the floor's proportions; the SVG letterboxes it.
  const mmPerPx = view.w / Math.max(1, pxWidth);
  const font = 13 * mmPerPx;

  const toPlan = (clientX: number, clientY: number): [number, number] => {
    const el = svgRef.current;
    const ctm = el?.getScreenCTM?.();
    if (el && ctm && typeof el.createSVGPoint === 'function') {
      const pt = el.createSVGPoint();
      pt.x = clientX;
      pt.y = clientY;
      const p = pt.matrixTransform(ctm.inverse());
      return [p.x, p.y];
    }
    const r = el?.getBoundingClientRect();
    const w = r?.width || 1000;
    const h = r?.height || 600;
    const scale = Math.max(view.w / w, view.h / h);
    return [view.x + (clientX - (r?.left ?? 0)) * scale, view.y + (clientY - (r?.top ?? 0)) * scale];
  };

  const zoom = (factor: number, around?: [number, number]) => {
    setView((v) => {
      const [cx, cy] = around ?? [v.x + v.w / 2, v.y + v.h / 2];
      const w = Math.min(Math.max(v.w * factor, 2000), Math.max(floor.width, floor.depth) * 4);
      const h = v.h * (w / v.w);
      return { x: cx - (cx - v.x) * (w / v.w), y: cy - (cy - v.y) * (h / v.h), w, h };
    });
  };

  // A native listener: React's wheel handler is passive and can't stop the page scrolling.
  const wheel = React.useRef<(e: WheelEvent) => void>(() => undefined);
  wheel.current = (e: WheelEvent) => {
    e.preventDefault();
    zoom(e.deltaY > 0 ? 1.15 : 1 / 1.15, toPlan(e.clientX, e.clientY));
  };
  React.useEffect(() => {
    const el = svgRef.current;
    if (!el) return;
    const listener = (e: WheelEvent) => wheel.current(e);
    el.addEventListener('wheel', listener, { passive: false });
    return () => el.removeEventListener('wheel', listener);
  }, []);

  const s = (mm: number) => snap(mm, units);

  const startMove = (e: React.PointerEvent, o: PlanObject) => {
    e.stopPropagation();
    if (placing) return;
    const additive = e.shiftKey || e.metaKey || e.ctrlKey;
    let keys = selected;
    if (additive) {
      keys = selected.includes(o.objectKey) ? selected.filter((k) => k !== o.objectKey) : [...selected, o.objectKey];
      onSelect(keys);
    } else if (!selected.includes(o.objectKey)) {
      keys = [o.objectKey];
      onSelect(keys);
    }
    if (!editable || !keys.includes(o.objectKey)) return;
    capture(e);
    const origin = new Map(objects.filter((x) => keys.includes(x.objectKey)).map((x) => [x.objectKey, [x.x, x.y] as [number, number]]));
    setDrag({ mode: 'move', start: toPlan(e.clientX, e.clientY), origin, moved: false });
  };

  const startResize = (e: React.PointerEvent, o: PlanObject, corner: 'nw' | 'ne' | 'sw' | 'se') => {
    e.stopPropagation();
    capture(e);
    setDrag({ mode: 'resize', key: o.objectKey, corner, start: toPlan(e.clientX, e.clientY), rect: footprint(o) });
  };

  const startPan = (e: React.PointerEvent) => {
    if (placing && onPlace) {
      onPlace(placing, toPlan(e.clientX, e.clientY));
      return;
    }
    capture(e);
    setDrag({ mode: 'pan', startClient: [e.clientX, e.clientY], view, moved: false });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!drag) return;
    if (drag.mode === 'pan') {
      const r = svgRef.current?.getBoundingClientRect();
      const scale = Math.max(drag.view.w / (r?.width || 1000), drag.view.h / (r?.height || 600));
      const dx = (e.clientX - drag.startClient[0]) * scale;
      const dy = (e.clientY - drag.startClient[1]) * scale;
      if (Math.abs(e.clientX - drag.startClient[0]) + Math.abs(e.clientY - drag.startClient[1]) > 3) {
        setView({ ...drag.view, x: drag.view.x - dx, y: drag.view.y - dy });
        if (!drag.moved) setDrag({ ...drag, moved: true });
      }
      return;
    }
    if (!onChange) return;
    const [px, py] = toPlan(e.clientX, e.clientY);
    if (drag.mode === 'move') {
      const dx = s(px - drag.start[0]);
      const dy = s(py - drag.start[1]);
      if (!drag.moved && dx === 0 && dy === 0) return;
      if (!drag.moved) setDrag({ ...drag, moved: true });
      onChange(objects.map((o) => {
        const from = drag.origin.get(o.objectKey);
        return from ? { ...o, x: Math.max(0, from[0] + dx), y: Math.max(0, from[1] + dy) } : o;
      }), false);
      return;
    }
    const r = drag.rect;
    const min = snapStep(units);
    let { x, y } = r;
    let right = r.x + r.w;
    let bottom = r.y + r.h;
    if (drag.corner.includes('w')) x = Math.min(s(px), right - min);
    if (drag.corner.includes('e')) right = Math.max(s(px), x + min);
    if (drag.corner.includes('n')) y = Math.min(s(py), bottom - min);
    if (drag.corner.includes('s')) bottom = Math.max(s(py), y + min);
    x = Math.max(0, x);
    y = Math.max(0, y);
    onChange(objects.map((o) => {
      if (o.objectKey !== drag.key) return o;
      const w = Math.round(right - x);
      const h = Math.round(bottom - y);
      const turned = o.rotation % 180 !== 0;
      return { ...o, x: Math.round(x), y: Math.round(y), width: turned ? h : w, depth: turned ? w : h };
    }), false);
  };

  const onPointerUp = () => {
    if (!drag) return;
    if (drag.mode === 'pan' && !drag.moved) onSelect([]);
    if (drag.mode === 'move' && drag.moved && onChange) onChange(objects, true);
    if (drag.mode === 'resize' && onChange) onChange(objects, true);
    setDrag(null);
  };

  const onDrop = (e: React.DragEvent) => {
    const id = e.dataTransfer.getData('application/x-layout-template');
    if (id && onDropTemplate) {
      e.preventDefault();
      onDropTemplate(id, toPlan(e.clientX, e.clientY));
    }
  };

  const g = grid(units);
  const gridLines: React.ReactNode[] = [];
  for (let x = 0; x <= floor.width; x += g.minor) gridLines.push(<line key={`x${x}`} x1={x} y1={0} x2={x} y2={floor.depth} strokeWidth={x % g.major < 1 ? 2 * mmPerPx : mmPerPx} />);
  for (let y = 0; y <= floor.depth; y += g.minor) gridLines.push(<line key={`y${y}`} x1={0} y1={y} x2={floor.width} y2={y} strokeWidth={y % g.major < 1 ? 2 * mmPerPx : mmPerPx} />);

  // Zones under everything, then aisles, then the rest.
  const order = (o: PlanObject) => (o.kind === 'ZONE' ? 0 : o.kind === 'AISLE' ? 1 : 2);
  const drawn = [...objects].sort((a, b) => order(a) - order(b));
  const single = editable && selected.length === 1 ? objects.find((o) => o.objectKey === selected[0]) : undefined;

  return (
    <Box sx={{ position: 'relative', height: props.height ?? 560, border: 1, borderColor: 'divider', borderRadius: 1, overflow: 'hidden', bgcolor: 'action.hover' }}>
      <svg
        ref={svgRef}
        role="application"
        aria-label="Warehouse layout plan"
        viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`}
        style={{ width: '100%', height: '100%', display: 'block', touchAction: 'none', cursor: placing ? 'crosshair' : drag?.mode === 'pan' ? 'grabbing' : 'grab' }}
        onPointerDown={startPan}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onDragOver={(e) => { if (onDropTemplate) e.preventDefault(); }}
        onDrop={onDrop}
      >
        <rect x={0} y={0} width={floor.width} height={floor.depth} fill={tokens.surface} stroke={tokens.textMuted} strokeWidth={3 * mmPerPx} />
        <g stroke={tokens.border} strokeOpacity={0.6} pointerEvents="none">{gridLines}</g>
        {drawn.map((o) => (
          <PlanShape key={o.objectKey} tokens={tokens} o={o} font={font} mmPerPx={mmPerPx} selected={selected.includes(o.objectKey)}
            flagged={flagged?.has(o.objectKey) ?? false} shade={shade?.get(o.objectKey)} onPointerDown={(e) => startMove(e, o)} editable={!!editable} />
        ))}
        {route && <RouteLayer route={route} mmPerPx={mmPerPx} color={tokens.accent} text={tokens.accentContrast} />}
        {single && (['nw', 'ne', 'sw', 'se'] as const).map((corner) => {
          const r = footprint(single);
          const hx = corner.includes('w') ? r.x : r.x + r.w;
          const hy = corner.includes('n') ? r.y : r.y + r.h;
          const size = 10 * mmPerPx;
          return (
            <rect key={corner} data-testid={`handle-${corner}`} x={hx - size / 2} y={hy - size / 2} width={size} height={size}
              fill={tokens.surface} stroke={tokens.primary} strokeWidth={2 * mmPerPx} style={{ cursor: corner === 'nw' || corner === 'se' ? 'nwse-resize' : 'nesw-resize' }}
              onPointerDown={(e) => startResize(e, single, corner)} />
          );
        })}
      </svg>
      <Stack direction="column" sx={{ position: 'absolute', right: 8, top: 8, bgcolor: 'background.paper', borderRadius: 1, boxShadow: 1 }}>
        <Tooltip title="Zoom in" placement="left"><IconButton size="small" aria-label="Zoom in" onClick={() => zoom(1 / 1.4)}><Add fontSize="small" /></IconButton></Tooltip>
        <Tooltip title="Zoom out" placement="left"><IconButton size="small" aria-label="Zoom out" onClick={() => zoom(1.4)}><Remove fontSize="small" /></IconButton></Tooltip>
        <Tooltip title="Fit the floor" placement="left"><IconButton size="small" aria-label="Fit the floor" onClick={() => setView(fitView(floor))}><CenterFocusStrong fontSize="small" /></IconButton></Tooltip>
      </Stack>
    </Box>
  );
}

function PlanShape({ tokens, o, font, mmPerPx, selected, flagged, shade, onPointerDown, editable }: {
  tokens: ThemeTokens; o: PlanObject; font: number; mmPerPx: number; selected: boolean; flagged: boolean; shade?: Shade;
  onPointerDown: (e: React.PointerEvent) => void; editable: boolean;
}) {
  const info = KINDS[o.kind] ?? KINDS.SPACE;
  const colors = tokens.map.kinds[o.kind] ?? tokens.map.kinds.SPACE;
  const r = footprint(o);
  const stroke = flagged ? tokens.error : selected ? tokens.primary : colors.stroke;
  const strokeWidth = (selected || flagged ? 3 : 1.5) * mmPerPx;
  const label = o.name || info.label;
  const p = o.props;
  const lines: React.ReactNode[] = [];

  if ((o.kind === 'RACK_RUN' || o.kind === 'SHELF_UNIT') && (p.bays ?? 1) <= 400) {
    const bays = Math.max(1, p.bays ?? 1);
    for (let i = 1; i < bays; i++) {
      const [x1, y1] = toFloor(o, (o.width / bays) * i, 0);
      const [x2, y2] = toFloor(o, (o.width / bays) * i, o.depth);
      lines.push(<line key={`b${i}`} x1={x1} y1={y1} x2={x2} y2={y2} stroke={colors.stroke} strokeWidth={mmPerPx} />);
    }
    if (p.backToBack) {
      const [x1, y1] = toFloor(o, 0, o.depth / 2);
      const [x2, y2] = toFloor(o, o.width, o.depth / 2);
      lines.push(<line key="spine" x1={x1} y1={y1} x2={x2} y2={y2} stroke={colors.stroke} strokeWidth={2 * mmPerPx} />);
    }
    // The front face, where the locations are reached from
    const [fx1, fy1] = toFloor(o, 0, o.depth);
    const [fx2, fy2] = toFloor(o, o.width, o.depth);
    lines.push(<line key="front" x1={fx1} y1={fy1} x2={fx2} y2={fy2} stroke={colors.stroke} strokeWidth={4 * mmPerPx} />);
  }
  if (o.kind === 'FLOOR_BLOCK') {
    const rows = Math.max(1, p.rows ?? 1);
    const cols = Math.max(1, p.columns ?? 1);
    for (let i = 1; i < cols && cols <= 200; i++) {
      const [x1, y1] = toFloor(o, (o.width / cols) * i, 0);
      const [x2, y2] = toFloor(o, (o.width / cols) * i, o.depth);
      lines.push(<line key={`c${i}`} x1={x1} y1={y1} x2={x2} y2={y2} stroke={colors.stroke} strokeWidth={mmPerPx} />);
    }
    for (let i = 1; i < rows && rows <= 200; i++) {
      const [x1, y1] = toFloor(o, 0, (o.depth / rows) * i);
      const [x2, y2] = toFloor(o, o.width, (o.depth / rows) * i);
      lines.push(<line key={`r${i}`} x1={x1} y1={y1} x2={x2} y2={y2} stroke={colors.stroke} strokeWidth={mmPerPx} />);
    }
  }
  if (o.kind === 'AISLE') {
    const along = r.w >= r.h;
    lines.push(along
      ? <line key="c" x1={r.x} y1={r.y + r.h / 2} x2={r.x + r.w} y2={r.y + r.h / 2} stroke={tokens.map.guide} strokeDasharray={`${8 * mmPerPx} ${6 * mmPerPx}`} strokeWidth={mmPerPx} />
      : <line key="c" x1={r.x + r.w / 2} y1={r.y} x2={r.x + r.w / 2} y2={r.y + r.h} stroke={tokens.map.guide} strokeDasharray={`${8 * mmPerPx} ${6 * mmPerPx}`} strokeWidth={mmPerPx} />);
    if (p.oneWay) {
      // One way runs along the centre line: along the width from 0 when wider than deep, else along the depth
      const lengthwise = o.width >= o.depth;
      const [ax, ay] = toFloor(o, o.width / 2, o.depth / 2);
      const [bx, by] = lengthwise
        ? toFloor(o, o.width / 2 + Math.min(o.width / 4, 3000), o.depth / 2)
        : toFloor(o, o.width / 2, o.depth / 2 + Math.min(o.depth / 4, 3000));
      lines.push(<line key="arrow" x1={ax} y1={ay} x2={bx} y2={by} stroke={tokens.map.arrow} strokeWidth={3 * mmPerPx} />);
      lines.push(<circle key="tip" cx={bx} cy={by} r={4 * mmPerPx} fill={tokens.map.arrow} />);
    }
  }

  const opacity = o.kind === 'ZONE' ? 0.15 : o.kind === 'AISLE' ? 0.8 : 0.55;
  return (
    <g data-testid={`object-${o.objectKey}`} onPointerDown={onPointerDown} style={{ cursor: editable ? 'move' : 'pointer' }}>
      <title>{`${info.label}${o.name ? `: ${o.name}` : ''}${shade ? ` · ${shade.label}` : ''}`}</title>
      <rect x={r.x} y={r.y} width={r.w} height={r.h} fill={colors.fill} fillOpacity={opacity} stroke={stroke} strokeWidth={strokeWidth}
        strokeDasharray={o.kind === 'ZONE' ? `${10 * mmPerPx} ${6 * mmPerPx}` : undefined} />
      {shade && shade.ratio !== undefined && shade.ratio > 0 && (
        <rect data-testid={`shade-${o.objectKey}`} x={r.x} y={r.y + r.h * (1 - Math.min(1, shade.ratio))} width={r.w} height={r.h * Math.min(1, shade.ratio)}
          fill={levelColor(shade.level, tokens)} fillOpacity={0.55} pointerEvents="none" />
      )}
      {shade && shade.ratio === undefined && (
        <rect data-testid={`shade-${o.objectKey}`} x={r.x} y={r.y} width={r.w} height={r.h}
          fill={levelColor(shade.level, tokens)} fillOpacity={0.15 + 0.6 * Math.min(1, Math.max(0, shade.intensity))} pointerEvents="none" />
      )}
      {lines}
      {(r.w > font * 3 && r.h > font * 1.2) && (
        <text x={r.x + font * 0.4} y={r.y + font * 1.1} fontSize={font} fontWeight={600} fill={o.kind === 'WALL' || o.kind === 'DOCK_DOOR' ? tokens.map.onDark : tokens.text} pointerEvents="none">
          {label}
        </text>
      )}
    </g>
  );
}
