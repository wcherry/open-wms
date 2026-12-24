/** The selected object's settings: size and place in the warehouse's units, and its kind's own settings. */
import React from 'react';
import {
  Alert, Box, Button, Checkbox, Divider, FormControlLabel, MenuItem, Stack, TextField, Typography,
} from '@mui/material';
import { Delete, RotateRight, BookmarkAdd } from '@mui/icons-material';
import { footprint, KINDS, PlanObject, previewNames, Props, slotCount, TEMPLATE_HELP } from './shapes';
import { fromDisplay, toDisplay, unitLabel, Units } from './units';
import { formatNumber } from '../ui';

type Option = { id: number; name: string };

/** A number field that applies its value when it loses focus or on Enter, so typing is one undo step. */
function NumberField({ label, value, onCommit, min, step, disabled, suffix, helperText }: {
  label: string; value: number | null | undefined; onCommit: (v: number | null) => void; min?: number; step?: number;
  disabled?: boolean; suffix?: string; helperText?: string;
}) {
  const [text, setText] = React.useState(value == null ? '' : String(value));
  React.useEffect(() => setText(value == null ? '' : String(value)), [value]);
  const commit = () => {
    const t = text.trim();
    if (t === '') return onCommit(null);
    const n = Number(t);
    if (Number.isNaN(n) || (min !== undefined && n < min)) {
      setText(value == null ? '' : String(value));
      return;
    }
    if (n !== value) onCommit(n);
  };
  return (
    <TextField size="small" label={suffix ? `${label} (${suffix})` : label} type="number" value={text} disabled={disabled} helperText={helperText}
      onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => { if (e.key === 'Enter') commit(); }}
      slotProps={{ htmlInput: { min, step: step ?? 'any' } }} fullWidth />
  );
}

/** A text field that applies its value when it loses focus or on Enter. */
function TextCommitField({ label, value, onCommit, helperText, error, disabled }: {
  label: string; value: string; onCommit: (v: string) => void; helperText?: React.ReactNode; error?: boolean; disabled?: boolean;
}) {
  const [text, setText] = React.useState(value);
  React.useEffect(() => setText(value), [value]);
  const commit = () => { if (text !== value) onCommit(text); };
  return (
    <TextField size="small" label={label} value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} disabled={disabled}
      onKeyDown={(e) => { if (e.key === 'Enter') commit(); }} helperText={helperText} error={error} fullWidth />
  );
}

export type PropertiesPanelProps = {
  object: PlanObject;
  units: Units;
  editable: boolean;
  docks: Option[];
  spaces: Option[];
  onChange: (next: PlanObject) => void;
  onDelete: () => void;
  onRotate: () => void;
  onSaveTemplate: () => void;
  /** Remembered so the next rack offers the same convention */
  onNamingTemplate?: (template: string) => void;
  problems: string[];
};

export default function PropertiesPanel({ object: o, units, editable, docks, spaces, onChange, onDelete, onRotate, onSaveTemplate, onNamingTemplate, problems }: PropertiesPanelProps) {
  const info = KINDS[o.kind];
  const u = unitLabel(units);
  const d = (mm: number) => toDisplay(mm, units);
  const m = (v: number | null) => fromDisplay(v ?? 0, units);
  const p = o.props;
  const setProps = (changes: Partial<Props>) => onChange({ ...o, props: { ...o.props, ...changes } });
  const r = footprint(o);
  const ro = !editable;
  const isRack = o.kind === 'RACK_RUN' || o.kind === 'SHELF_UNIT';
  const count = slotCount(o);
  const preview = info.generates ? previewNames(o) : null;
  const bays = Math.max(1, p.bays ?? 1);

  return (
    <Stack spacing={1.5} sx={{ p: 2 }} aria-label="Object properties">
      <Stack direction="row" sx={{ alignItems: 'center', gap: 1 }}>
        <Typography variant="h3" sx={{ flex: 1 }}>{info.label}</Typography>
        {editable && (
          <>
            <Button size="small" startIcon={<RotateRight />} onClick={onRotate}>Rotate</Button>
            <Button size="small" color="error" startIcon={<Delete />} onClick={onDelete}>Delete</Button>
          </>
        )}
      </Stack>
      {problems.map((msg) => <Alert key={msg} severity="error" sx={{ py: 0 }}>{msg}</Alert>)}
      <TextCommitField label="Name" value={o.name} onCommit={(name) => onChange({ ...o, name })} disabled={ro} />
      {o.kind !== 'WALL' && o.kind !== 'COLUMN' && o.kind !== 'AISLE' && o.kind !== 'DOCK_DOOR' && (
        <TextCommitField label="Region" value={o.region ?? ''} onCommit={(region) => onChange({ ...o, region })} disabled={ro}
          helperText={o.kind === 'ZONE' ? 'Locations inside the zone take this region' : info.generates ? 'Empty: the zone it is in decides' : undefined} />
      )}
      <Stack direction="row" spacing={1}>
        <NumberField label="X" suffix={u} value={d(o.x)} min={0} disabled={ro} onCommit={(v) => onChange({ ...o, x: m(v) })} />
        <NumberField label="Y" suffix={u} value={d(o.y)} min={0} disabled={ro} onCommit={(v) => onChange({ ...o, y: m(v) })} />
      </Stack>
      <Stack direction="row" spacing={1}>
        <NumberField label={isRack ? 'Length' : 'Width'} suffix={u} value={d(o.width)} min={0.01} disabled={ro} onCommit={(v) => onChange({ ...o, width: Math.max(1, m(v)) })} />
        <NumberField label="Depth" suffix={u} value={d(o.depth)} min={0.01} disabled={ro} onCommit={(v) => onChange({ ...o, depth: Math.max(1, m(v)) })} />
      </Stack>
      <Stack direction="row" spacing={1}>
        {(isRack || o.kind === 'FLOOR_BLOCK' || o.kind === 'WALL') && (
          <NumberField label="Height" suffix={u} value={d(o.height)} min={0} disabled={ro} onCommit={(v) => onChange({ ...o, height: m(v) })} />
        )}
        <TextField select size="small" label="Rotation" value={o.rotation} disabled={ro} fullWidth
          onChange={(e) => onChange({ ...o, rotation: Number(e.target.value) })}>
          {[0, 90, 180, 270].map((deg) => <MenuItem key={deg} value={deg}>{deg}°</MenuItem>)}
        </TextField>
      </Stack>
      <Typography variant="caption" color="text.secondary">On the floor: {d(r.w)} × {d(r.h)} {u}</Typography>

      {isRack && (
        <>
          <Divider />
          <Stack direction="row" spacing={1}>
            <NumberField label="Bays" value={bays} min={1} step={1} disabled={ro}
              onCommit={(v) => { const n = Math.max(1, Math.round(v ?? 1)); onChange({ ...o, width: Math.round((o.width / bays) * n), props: { ...p, bays: n } }); }} />
            <NumberField label="Bay width" suffix={u} value={d(o.width / bays)} min={0.01} disabled={ro}
              onCommit={(v) => onChange({ ...o, width: Math.round(m(v) * bays) })} />
          </Stack>
          <Stack direction="row" spacing={1}>
            <NumberField label="Levels" value={p.levels ?? 1} min={1} step={1} disabled={ro} onCommit={(v) => setProps({ levels: Math.max(1, Math.round(v ?? 1)) })} />
            <NumberField label={o.kind === 'SHELF_UNIT' ? 'Bins per bay' : 'Positions per bay'} value={p.positions ?? 1} min={1} step={1} disabled={ro}
              onCommit={(v) => setProps({ positions: Math.max(1, Math.round(v ?? 1)) })} />
          </Stack>
          <TextCommitField label={`Level heights (${u}, from the floor up)`} disabled={ro}
            value={(p.levelHeights ?? []).map((h) => d(h)).join(', ')}
            helperText="Optional, comma-separated; otherwise the height is shared evenly"
            onCommit={(text) => setProps({ levelHeights: text.split(',').map((t) => Number(t.trim())).filter((n) => n > 0).map((n) => m(n)) })} />
          <Stack direction="row" spacing={1}>
            <TextField select size="small" label="Bays count from" value={p.countFrom ?? 'START'} disabled={ro} fullWidth
              onChange={(e) => setProps({ countFrom: e.target.value as 'START' | 'END' })}>
              <MenuItem value="START">The start</MenuItem>
              <MenuItem value="END">The end</MenuItem>
            </TextField>
            <NumberField label={o.kind === 'SHELF_UNIT' ? 'Cases per bin' : 'Pallets per position'} value={p.capacity ?? 1} min={1} step={1} disabled={ro}
              onCommit={(v) => setProps({ capacity: Math.max(1, Math.round(v ?? 1)) })} />
          </Stack>
          <FormControlLabel control={<Checkbox checked={!!p.backToBack} disabled={ro} onChange={(e) => setProps({ backToBack: e.target.checked })} />}
            label="Back to back (two faces, sides A and B)" />
          <TextCommitField label="Aisle code" value={p.aisle ?? ''} onCommit={(aisle) => setProps({ aisle })} disabled={ro} helperText="Used as {aisle} in the templates" />
        </>
      )}
      {o.kind === 'FLOOR_BLOCK' && (
        <>
          <Divider />
          <Stack direction="row" spacing={1}>
            <NumberField label="Rows" value={p.rows ?? 1} min={1} step={1} disabled={ro} onCommit={(v) => setProps({ rows: Math.max(1, Math.round(v ?? 1)) })} />
            <NumberField label="Columns" value={p.columns ?? 1} min={1} step={1} disabled={ro} onCommit={(v) => setProps({ columns: Math.max(1, Math.round(v ?? 1)) })} />
            <NumberField label="Stack" value={p.stack ?? 1} min={1} step={1} disabled={ro} onCommit={(v) => setProps({ stack: Math.max(1, Math.round(v ?? 1)) })} />
          </Stack>
          <TextCommitField label="Aisle code" value={p.aisle ?? ''} onCommit={(aisle) => setProps({ aisle })} disabled={ro} />
        </>
      )}
      {(o.kind === 'STAGING_LANE' || o.kind === 'QUARANTINE_AREA') && (
        <>
          <Divider />
          <NumberField label="Capacity (pallets)" value={p.capacity ?? 1} min={1} step={1} disabled={ro} onCommit={(v) => setProps({ capacity: Math.max(1, Math.round(v ?? 1)) })} />
          {o.kind === 'STAGING_LANE' && (
            <FormControlLabel control={<Checkbox checked={p.crossDock ?? true} disabled={ro} onChange={(e) => setProps({ crossDock: e.target.checked })} />}
              label="Cross-dock lane" />
          )}
        </>
      )}
      {info.generates && (
        <>
          <TextCommitField label={info.naming ? 'Naming template' : 'Naming template (optional)'} value={p.namingTemplate ?? ''} disabled={ro}
            error={!!preview?.error}
            helperText={TEMPLATE_HELP}
            onCommit={(namingTemplate) => { setProps({ namingTemplate }); if (namingTemplate.trim()) onNamingTemplate?.(namingTemplate.trim()); }} />
          <TextCommitField label="Scan code template" value={p.scanTemplate ?? ''} disabled={ro} helperText="Empty: the same as the name"
            onCommit={(scanTemplate) => setProps({ scanTemplate })} />
          <NumberField label="Temperature" value={p.temperature ?? null} disabled={ro} onCommit={(v) => setProps({ temperature: v })}
            helperText="Empty: the zone it is in decides" />
          <Box aria-label="Location names">
            <Typography variant="body2" sx={{ fontWeight: 600 }}>{formatNumber(count)} location{count === 1 ? '' : 's'}</Typography>
            {preview?.error
              ? <Typography variant="body2" color="error">{preview.error}</Typography>
              : <Typography variant="body2" color="text.secondary" sx={{ fontFamily: 'monospace' }}>
                  {preview && preview.names.length > 6 ? `${preview.names.slice(0, 3).join(', ')} … ${preview.names.slice(3).join(', ')}` : preview?.names.join(', ')}
                </Typography>}
          </Box>
        </>
      )}
      {o.kind === 'AISLE' && (
        <FormControlLabel control={<Checkbox checked={!!p.oneWay} disabled={ro} onChange={(e) => setProps({ oneWay: e.target.checked })} />} label="One way" />
      )}
      {o.kind === 'ZONE' && (
        <>
          <TextField select size="small" label="Role" value={p.role ?? 'RESERVE'} disabled={ro} onChange={(e) => setProps({ role: e.target.value })}>
            {['PICK', 'RESERVE', 'STAGING', 'QUARANTINE'].map((role) => <MenuItem key={role} value={role}>{role[0] + role.slice(1).toLowerCase()}</MenuItem>)}
          </TextField>
          <NumberField label="Temperature" value={p.temperature ?? null} disabled={ro} onCommit={(v) => setProps({ temperature: v })} />
        </>
      )}
      {o.kind === 'DOCK_DOOR' && (
        <TextField select size="small" label="Dock" value={p.dockId ?? ''} disabled={ro} helperText="Docks are added on the warehouse page"
          onChange={(e) => setProps({ dockId: e.target.value === '' ? null : Number(e.target.value) })}>
          <MenuItem value="">None</MenuItem>
          {docks.map((dk) => <MenuItem key={dk.id} value={dk.id}>{dk.name}</MenuItem>)}
        </TextField>
      )}
      {o.kind === 'SPACE' && (
        <TextField select size="small" label="Location" value={p.storageId ?? ''} disabled={ro} helperText="A location made by hand on the storage page"
          onChange={(e) => setProps({ storageId: e.target.value === '' ? null : Number(e.target.value) })}>
          <MenuItem value="">None</MenuItem>
          {spaces.map((sp) => <MenuItem key={sp.id} value={sp.id}>{sp.name}</MenuItem>)}
        </TextField>
      )}
      {editable && o.kind !== 'SPACE' && o.kind !== 'DOCK_DOOR' && (
        <Button size="small" startIcon={<BookmarkAdd />} onClick={onSaveTemplate} sx={{ alignSelf: 'flex-start' }}>Save as a template</Button>
      )}
    </Stack>
  );
}
