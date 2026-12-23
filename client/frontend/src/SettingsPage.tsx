import React, { useEffect, useState } from 'react';
import {
  Alert, Button, FormControl, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell, TableHead,
  TableRow, TextField, Typography,
} from '@mui/material';
import { BaseProps, Setting, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import type { RulesRunResult } from './api-types';
import Title from './components/Title';
import { AdjustmentReasonsEditor } from './Adjustments';
import Page from './components/Page';

/**
 * Edits the settings. Global settings (warehouse 0) apply everywhere; a warehouse can override
 * any of them. Saving takes effect at once: the server reloads its settings.
 */

export default function SettingsPage({ setNotification }: BaseProps) {
  const [settings, setSettings] = useState<Setting[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [scope, setScope] = useState(0);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [newName, setNewName] = useState('');
  const [newValue, setNewValue] = useState('');
  const [error, setError] = useState('');

  const refresh = async () => setSettings(await fetchAll('/api/settings'));

  useEffect(() => {
    refresh();
    fetchAll('/api/warehouses').then(setWarehouses);
  }, []);
  useEffect(() => setEdits({}), [scope]);

  const globals = new Map(settings.filter((s) => s.warehouseId === 0).map((s) => [s.name, s.value]));
  const overrides = new Map(settings.filter((s) => s.warehouseId === scope).map((s) => [s.name, s.value]));
  const names = [...new Set([...globals.keys(), ...(scope ? overrides.keys() : [])])].sort();

  const run = async (work: () => Promise<unknown>, message: string) => {
    try {
      await work();
      setNotification(message);
      setError('');
      await refresh();
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    }
  };

  const save = async (name: string, value: string) => {
    if (await run(() => api('PUT', '/api/settings', { warehouseId: scope, name, value }), `Saved ${name}`)) {
      setEdits(({ [name]: _, ...rest }) => rest);
    }
  };

  const reset = (name: string) =>
    run(() => api('DELETE', `/api/settings/${scope}/${encodeURIComponent(name)}`), `${name} uses the global value again`);

  // One rules pass now (POST /api/rules/run), instead of waiting for the next timed run.
  const [running, setRunning] = useState(false);
  const runRules = async () => {
    setRunning(true);
    try {
      const r = await api<RulesRunResult>('POST', '/api/rules/run');
      setNotification(`Rules ran in ${(r.durationMs / 1000).toFixed(1)} s: ${r.openExceptions} open exceptions`);
      setError('');
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setRunning(false);
    }
  };

  const add = async () => {
    if (await run(() => api('PUT', '/api/settings', { warehouseId: scope, name: newName.trim(), value: newValue }), `Added ${newName.trim()}`)) {
      setNewName('');
      setNewValue('');
    }
  };

  return (
    <Page>
    <Paper sx={{ maxWidth: 900 }}>
      <Title>Settings</Title>
      <Stack direction="row" spacing={2} sx={{ p: 2, alignItems: 'center' }}>
        <FormControl sx={{ minWidth: 240 }}>
          <InputLabel id="settings-scope">Applies to</InputLabel>
          <Select labelId="settings-scope" label="Applies to" value={scope} onChange={(e) => setScope(Number(e.target.value))}>
            <MenuItem value={0}>All warehouses (global)</MenuItem>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
        <Button variant="outlined" onClick={runRules} disabled={running} sx={{ ml: 'auto !important' }}>
          {running ? 'Running rules…' : 'Run rules now'}
        </Button>
        <Typography variant="body2" color="text.secondary">
          {scope ? 'Values set here override the global value for this warehouse.' : 'Changes take effect at once.'}
        </Typography>
      </Stack>
      {error && <Alert severity="error" sx={{ mx: 2 }} onClose={() => setError('')}>{error}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Name</TableCell><TableCell>Value</TableCell>{scope ? <TableCell>Global value</TableCell> : null}<TableCell /></TableRow>
        </TableHead>
        <TableBody>
          {names.map((name) => {
            const overridden = scope !== 0 && overrides.has(name);
            const current = scope ? overrides.get(name) ?? globals.get(name) ?? '' : globals.get(name) ?? '';
            const value = edits[name] ?? current;
            const changed = edits[name] !== undefined && edits[name] !== current;
            return (
              <TableRow key={name}>
                <TableCell sx={{ fontWeight: overridden ? 700 : 400 }}>{name}</TableCell>
                <TableCell>
                  <TextField size="small" value={value} onChange={(e) => setEdits({ ...edits, [name]: e.target.value })}
                    onKeyDown={(e) => { if (e.key === 'Enter' && changed) save(name, value); }}
                    slotProps={{ htmlInput: { 'aria-label': `Value of ${name}` } }} />
                </TableCell>
                {scope ? <TableCell>{globals.get(name) ?? '–'}</TableCell> : null}
                <TableCell>
                  <Stack direction="row" spacing={1}>
                    <Button size="small" variant="contained" disabled={!changed} onClick={() => save(name, value)} aria-label={`Save ${name}`}>Save</Button>
                    {overridden && <Button size="small" onClick={() => reset(name)} aria-label={`Reset ${name} to global`}>Reset to global</Button>}
                  </Stack>
                </TableCell>
              </TableRow>
            );
          })}
          <TableRow>
            <TableCell><TextField size="small" placeholder="new_setting_name" value={newName} onChange={(e) => setNewName(e.target.value)} slotProps={{ htmlInput: { 'aria-label': 'New setting name' } }} /></TableCell>
            <TableCell><TextField size="small" placeholder="value" value={newValue} onChange={(e) => setNewValue(e.target.value)} slotProps={{ htmlInput: { 'aria-label': 'New setting value' } }} /></TableCell>
            {scope ? <TableCell /> : null}
            <TableCell><Button size="small" disabled={!newName.trim()} onClick={add}>Add</Button></TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </Paper>
    <AdjustmentReasonsEditor setNotification={setNotification} />
    </Page>
  );
}
