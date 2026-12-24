/**
 * The 3D view of a layout (design.md §25.8), loaded only when its tab opens. Every location is one
 * instance of a single box mesh, so tens of thousands stay smooth. Orbit and zoom, or walk through
 * at eye height; hide the upper levels; click a slot to see its location. In a draft, a selected
 * object can be dragged across the floor (R rotates it, as on the plan).
 */
import React from 'react';
import { Canvas, ThreeEvent, useFrame, useThree } from '@react-three/fiber';
import { Line, OrbitControls, PointerLockControls } from '@react-three/drei';
import * as THREE from 'three';
import { Alert, Box, Button, Slider, Stack, Typography } from '@mui/material';
import { DirectionsWalk, ThreeSixty } from '@mui/icons-material';
import type { Overlay, Route } from '../api-types';
import { useAppTheme } from '../theme';
import type { ThemeTokens } from '../theme';
import { KINDS, PlanObject } from './shapes';
import { maxLevels, slotBoxes, SlotBox, slotKey, solidBoxes } from './geometry3d';
import { levelColor } from './PlanCanvas';
import { snap, Units } from './units';

const M = 1 / 1000;
const EYE = 1.7;
const FLOOR = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);

export type PickedSlot = SlotBox & { overlayLabel?: string };

export type View3DProps = {
  floor: { width: number; depth: number };
  clearHeight: number;
  objects: PlanObject[];
  units: Units;
  selected: string[];
  onSelect: (keys: string[]) => void;
  editable?: boolean;
  onChange?: (objects: PlanObject[], commit: boolean) => void;
  overlay?: Overlay;
  onPickSlot?: (slot: PickedSlot | null) => void;
  /** A pick route drawn on the floor */
  route?: Route;
  height?: number;
};

type Drag = { key: string; start: THREE.Vector3; origin: [number, number]; moved: boolean };

class WebGLBoundary extends React.Component<{ children: React.ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed
      ? <Alert severity="warning">The 3D view needs WebGL, which this browser doesn't offer. The 2D plan shows the same layout.</Alert>
      : this.props.children;
  }
}

export default function View3D(props: View3DProps) {
  const { tokens } = useAppTheme();
  const levels = React.useMemo(() => maxLevels(props.objects), [props.objects]);
  const [upTo, setUpTo] = React.useState(levels);
  const [walk, setWalk] = React.useState(false);
  React.useEffect(() => setUpTo((u) => Math.min(Math.max(u, 1), levels)), [levels]);
  // Grow the filter with new levels when it showed them all.
  const prevLevels = React.useRef(levels);
  React.useEffect(() => {
    if (upTo === prevLevels.current) setUpTo(levels);
    prevLevels.current = levels;
  }, [levels]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <WebGLBoundary>
      <Box sx={{ position: 'relative', height: props.height ?? 600, border: 1, borderColor: 'divider', borderRadius: 1, overflow: 'hidden' }}>
        <Canvas
          frameloop={walk ? 'always' : 'demand'}
          camera={{ fov: 50, near: 0.1, far: 2000, position: startCamera(props.floor) }}
          style={{ background: tokens.background }}
          onPointerMissed={() => { props.onSelect([]); props.onPickSlot?.(null); }}
        >
          <Scene {...props} upTo={upTo} walk={walk} tokens={tokens} />
        </Canvas>
        <Stack direction="row" spacing={1} sx={{ position: 'absolute', left: 8, top: 8, alignItems: 'center', bgcolor: 'background.paper', borderRadius: 1, boxShadow: 1, px: 1.5, py: 0.5 }}>
          {levels > 1 && (
            <>
              <Typography variant="caption" sx={{ whiteSpace: 'nowrap' }}>Levels 1–{upTo}</Typography>
              <Slider size="small" min={1} max={levels} step={1} value={upTo} onChange={(_, v) => setUpTo(v as number)} sx={{ width: 120 }}
                slotProps={{ input: { 'aria-label': 'Show levels up to' } }} />
            </>
          )}
          <Button size="small" startIcon={walk ? <ThreeSixty /> : <DirectionsWalk />} onClick={() => setWalk(!walk)}>
            {walk ? 'Orbit' : 'Walk'}
          </Button>
        </Stack>
        <Typography variant="caption" color="text.secondary" sx={{ position: 'absolute', left: 8, bottom: 6, bgcolor: 'background.paper', px: 1, borderRadius: 0.5 }}>
          {walk
            ? 'Click the view to look around with the mouse; W A S D to walk; Esc frees the mouse.'
            : `Drag to orbit, right-drag to pan, wheel to zoom.${props.editable ? ' Select an object, then drag it to move it; R rotates it.' : ''}`}
        </Typography>
      </Box>
    </WebGLBoundary>
  );
}

function startCamera(floor: { width: number; depth: number }): [number, number, number] {
  const w = floor.width * M;
  const d = floor.depth * M;
  return [w * 0.5, Math.max(w, d) * 0.75, d * 1.35];
}

function Scene(props: View3DProps & { upTo: number; walk: boolean; tokens: ThemeTokens }) {
  const { floor, objects, clearHeight, selected, onSelect, editable, onChange, overlay, onPickSlot, route, units, upTo, walk, tokens } = props;
  // The drag lives in a ref (its end must commit exactly once) mirrored into state to re-render.
  const dragRef = React.useRef<Drag | null>(null);
  const [drag, setDragState] = React.useState<Drag | null>(null);
  const setDrag = (d: Drag | null) => {
    dragRef.current = d;
    setDragState(d);
  };
  const cache = React.useRef(new WeakMap<PlanObject, SlotBox[]>());
  const invalidate = useThree((s) => s.invalidate);

  // Each object's slots are worked out once and kept while the object is unchanged.
  const allSlots = React.useMemo(() => objects.flatMap((o) => {
    let boxes = cache.current.get(o);
    if (!boxes) {
      boxes = slotBoxes(o);
      cache.current.set(o, boxes);
    }
    return boxes;
  }), [objects]);
  const slots = React.useMemo(() => allSlots.filter((s) => s.level <= upTo), [allSlots, upTo]);
  const solids = React.useMemo(() => solidBoxes(objects, clearHeight, tokens.map.kinds), [objects, clearHeight, tokens.map.kinds]);

  const byKey = React.useMemo(() => {
    const map = new Map<string, Overlay['locations'][number]>();
    for (const l of overlay?.locations ?? []) if (l.objectKey && l.slot) map.set(slotKey(l.objectKey, l.slot.bay, l.slot.level, l.slot.position), l);
    return map;
  }, [overlay]);

  const colors = React.useMemo(() => {
    const top = Math.max(1e-9, overlay?.max ?? 0);
    const neutral = new THREE.Color(tokens.border);
    const kindOf = new Map(objects.map((o) => [o.objectKey, o.kind]));
    const white = new THREE.Color(tokens.map.scene.sky);
    return slots.map((s) => {
      const c = colorOf(s);
      // A selected object keeps its overlay colours, brightened; an outline marks it too.
      return selected.includes(s.objectKey) ? c.lerp(white, 0.35) : c;
    });
    function colorOf(s: SlotBox): THREE.Color {
      if (!overlay) return new THREE.Color(tokens.map.kinds[kindOf.get(s.objectKey) ?? 'RACK_RUN'].fill);
      const loc = byKey.get(slotKey(s.objectKey, s.bay, s.level, s.position));
      if (!loc) return neutral.clone();
      const c = new THREE.Color(levelColor(loc.level, tokens));
      // Heat maps fade from the floor colour to the full colour with the value.
      if (loc.level === 'NONE') return neutral.clone().lerp(c, Math.min(1, 0.15 + 0.85 * (loc.value / top)));
      return c;
    }
  }, [slots, selected, overlay, byKey, tokens, objects]);

  React.useEffect(() => invalidate(), [colors, slots, solids, invalidate]);

  const pick = (s: SlotBox) => {
    const loc = byKey.get(slotKey(s.objectKey, s.bay, s.level, s.position));
    onPickSlot?.({ ...s, overlayLabel: loc?.label });
  };

  const startDrag = (e: ThreeEvent<PointerEvent>, key: string) => {
    if (!editable || !selected.includes(key) || walk) return;
    const o = objects.find((x) => x.objectKey === key);
    if (!o) return;
    e.stopPropagation();
    // Where the pointer's ray meets the floor, not the top of the rack: the moves are
    // measured on the floor, so the start must be too.
    const start = e.ray.intersectPlane(FLOOR, new THREE.Vector3());
    if (!start) return;
    setDrag({ key, start, origin: [o.x, o.y], moved: false });
  };

  const onGroundMove = (e: ThreeEvent<PointerEvent>) => {
    if (!drag || !onChange) return;
    const dx = snap((e.point.x - drag.start.x) / M, units);
    const dy = snap((e.point.z - drag.start.z) / M, units);
    if (!drag.moved && dx === 0 && dy === 0) return;
    if (!drag.moved) setDrag({ ...drag, moved: true });
    onChange(objects.map((o) => (o.objectKey === drag.key ? { ...o, x: Math.max(0, drag.origin[0] + dx), y: Math.max(0, drag.origin[1] + dy) } : o)), false);
  };

  const latest = React.useRef(objects);
  latest.current = objects;
  const endDrag = React.useCallback(() => {
    const d = dragRef.current;
    if (!d) return;
    dragRef.current = null;
    setDragState(null);
    if (d.moved && onChange) onChange(latest.current, true);
  }, [onChange]);
  React.useEffect(() => {
    if (!drag) return;
    window.addEventListener('pointerup', endDrag);
    return () => window.removeEventListener('pointerup', endDrag);
  }, [drag, endDrag]);

  const cx = (floor.width * M) / 2;
  const cz = (floor.depth * M) / 2;
  const labelled = objects.length <= 80 ? objects.filter((o) => o.name && (KINDS[o.kind].generates || o.kind === 'ZONE' || o.kind === 'DOCK_DOOR')) : [];

  return (
    <>
      <ambientLight intensity={0.7} />
      <directionalLight position={[cx - 20, 40, cz - 30]} intensity={0.9} />
      <hemisphereLight args={[tokens.map.scene.sky, tokens.map.scene.ground, 0.35]} />
      {walk ? <WalkControls floor={floor} /> : <OrbitControls makeDefault target={[cx, 0, cz]} enabled={!drag} maxPolarAngle={Math.PI / 2 - 0.02} />}

      {/* The floor: also catches the pointer while an object is dragged */}
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[cx, 0, cz]} onPointerMove={onGroundMove} onPointerUp={endDrag}
        onClick={(e) => { if (e.delta <= 3 && !drag?.moved) { onSelect([]); onPickSlot?.(null); } }}>
        <planeGeometry args={[floor.width * M, floor.depth * M]} />
        <meshStandardMaterial color={tokens.surface} />
      </mesh>
      <gridHelper args={[Math.max(floor.width, floor.depth) * M, Math.round(Math.max(floor.width, floor.depth) / (units === 'FT' ? 3048 : 2000)), tokens.border, tokens.border]}
        position={[cx, 0.002, cz]} />
      {route && route.path.length > 1 && (
        <Line points={route.path.map((p) => [p[0] * M, 0.05, p[1] * M] as [number, number, number])} color={tokens.accent} lineWidth={4} />
      )}

      {solids.map((b, i) => (
        <mesh key={`${b.objectKey}-${i}`} position={[(b.rect.x + b.rect.w / 2) * M, (b.z + b.h / 2) * M + 0.003, (b.rect.y + b.rect.h / 2) * M]}
          onClick={(e) => { e.stopPropagation(); if (!drag?.moved) { onSelect([b.objectKey]); onPickSlot?.(null); } }}
          onPointerDown={(e) => startDrag(e, b.objectKey)}>
          <boxGeometry args={[b.rect.w * M, b.h * M, b.rect.h * M]} />
          <meshStandardMaterial color={b.color} transparent={b.opacity < 1} opacity={b.opacity} />
        </mesh>
      ))}

      <Slots slots={slots} colors={colors}
        onClick={(s) => { if (!drag?.moved) { onSelect([s.objectKey]); pick(s); } }}
        onPointerDown={(e, s) => startDrag(e, s.objectKey)} />

      {labelled.map((o) => {
        const f = { x: o.x, y: o.y, w: o.rotation % 180 ? o.depth : o.width, h: o.rotation % 180 ? o.width : o.depth };
        return <Label key={o.objectKey} text={o.name} position={[(f.x + f.w / 2) * M, Math.max(o.height, 300) * M + 0.6, (f.y + f.h / 2) * M]} tokens={tokens} />;
      })}
      {selected.map((key) => <Outline key={key} object={objects.find((o) => o.objectKey === key)} clearHeight={clearHeight} color={tokens.text} />)}
    </>
  );
}

/** A name over an object: a sprite drawn on a canvas, so it always faces the camera. */
function Label({ text, position, tokens }: { text: string; position: [number, number, number]; tokens: ThemeTokens }) {
  const { texture, aspect } = React.useMemo(() => {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    const font = '600 40px system-ui, sans-serif';
    let width = 200;
    if (ctx) {
      ctx.font = font;
      width = Math.ceil(ctx.measureText(text).width) + 32;
    }
    canvas.width = width;
    canvas.height = 60;
    if (ctx) {
      ctx.font = font;
      ctx.fillStyle = tokens.surface;
      ctx.globalAlpha = 0.85;
      ctx.beginPath();
      ctx.roundRect(0, 0, width, 60, 12);
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.fillStyle = tokens.text;
      ctx.textBaseline = 'middle';
      ctx.fillText(text, 16, 32);
    }
    const t = new THREE.CanvasTexture(canvas);
    t.colorSpace = THREE.SRGBColorSpace;
    return { texture: t, aspect: width / 60 };
  }, [text, tokens.surface, tokens.text]);
  React.useEffect(() => () => texture.dispose(), [texture]);
  const h = 0.9;
  return (
    <sprite position={position} scale={[h * aspect, h, 1]} renderOrder={10}>
      <spriteMaterial map={texture} depthTest={false} transparent />
    </sprite>
  );
}

/** Edges round a selected object's whole volume. */
function Outline({ object, clearHeight, color }: { object?: PlanObject; clearHeight: number; color: string }) {
  const turned = (object?.rotation ?? 0) % 180 !== 0;
  const w = ((turned ? object?.depth : object?.width) ?? 0) * M;
  const d = ((turned ? object?.width : object?.depth) ?? 0) * M;
  const tall = object?.kind === 'WALL' || object?.kind === 'COLUMN' ? clearHeight || 9000 : 300;
  const h = Math.max(object && object.height > 0 ? object.height : tall, 50) * M;
  const edges = React.useMemo(() => {
    const box = new THREE.BoxGeometry(w * 1.01, h * 1.01, d * 1.01);
    const e = new THREE.EdgesGeometry(box);
    box.dispose();
    return e;
  }, [w, h, d]);
  React.useEffect(() => () => edges.dispose(), [edges]);
  if (!object) return null;
  return (
    <lineSegments position={[object.x * M + w / 2, h / 2, object.y * M + d / 2]} geometry={edges}>
      <lineBasicMaterial color={color} />
    </lineSegments>
  );
}

/** Every location as one instance of a box: one draw call however many there are. */
function Slots({ slots, colors, onClick, onPointerDown }: {
  slots: SlotBox[]; colors: THREE.Color[]; onClick: (s: SlotBox) => void; onPointerDown: (e: ThreeEvent<PointerEvent>, s: SlotBox) => void;
}) {
  const ref = React.useRef<THREE.InstancedMesh>(null);
  // Room for growth, so adding a bay doesn't rebuild the mesh each time.
  const capacity = Math.max(64, 2 ** Math.ceil(Math.log2(Math.max(1, slots.length))));
  React.useLayoutEffect(() => {
    const mesh = ref.current;
    if (!mesh) return;
    const m = new THREE.Matrix4();
    slots.forEach((s, i) => {
      m.makeScale(Math.max(0.001, s.rect.w * M), Math.max(0.001, s.h * M), Math.max(0.001, s.rect.h * M));
      m.setPosition((s.rect.x + s.rect.w / 2) * M, (s.z + s.h / 2) * M, (s.rect.y + s.rect.h / 2) * M);
      mesh.setMatrixAt(i, m);
      mesh.setColorAt(i, colors[i]);
    });
    mesh.count = slots.length;
    mesh.instanceMatrix.needsUpdate = true;
    if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    mesh.computeBoundingSphere();
  }, [slots, colors]);
  return (
    <instancedMesh key={capacity} ref={ref} args={[undefined, undefined, capacity]}
      onClick={(e) => { e.stopPropagation(); if (e.instanceId !== undefined && slots[e.instanceId]) onClick(slots[e.instanceId]); }}
      onPointerDown={(e) => { if (e.instanceId !== undefined && slots[e.instanceId]) onPointerDown(e, slots[e.instanceId]); }}>
      <boxGeometry args={[1, 1, 1]} />
      <meshStandardMaterial />
    </instancedMesh>
  );
}

/** First-person walking at eye height: the mouse looks (once the view is clicked), W A S D move. */
function WalkControls({ floor }: { floor: { width: number; depth: number } }) {
  const camera = useThree((s) => s.camera);
  const keys = React.useRef(new Set<string>());
  React.useEffect(() => {
    camera.position.set((floor.width * M) / 2, EYE, floor.depth * M - 1);
    camera.lookAt((floor.width * M) / 2, EYE, 0);
    const down = (e: KeyboardEvent) => keys.current.add(e.key.toLowerCase());
    const up = (e: KeyboardEvent) => keys.current.delete(e.key.toLowerCase());
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
    };
  }, [camera, floor.width, floor.depth]);
  const forward = React.useMemo(() => new THREE.Vector3(), []);
  const side = React.useMemo(() => new THREE.Vector3(), []);
  useFrame((_, delta) => {
    const k = keys.current;
    if (k.size === 0) return;
    const speed = (k.has('shift') ? 6 : 2.5) * delta;
    camera.getWorldDirection(forward);
    forward.y = 0;
    forward.normalize();
    side.crossVectors(forward, camera.up).normalize();
    if (k.has('w')) camera.position.addScaledVector(forward, speed);
    if (k.has('s')) camera.position.addScaledVector(forward, -speed);
    if (k.has('d')) camera.position.addScaledVector(side, speed);
    if (k.has('a')) camera.position.addScaledVector(side, -speed);
    camera.position.x = Math.min(Math.max(camera.position.x, 0), floor.width * M);
    camera.position.z = Math.min(Math.max(camera.position.z, 0), floor.depth * M);
    camera.position.y = EYE;
  });
  return <PointerLockControls />;
}
