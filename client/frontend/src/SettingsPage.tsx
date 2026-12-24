import React, { useEffect, useState } from 'react';
import { Button, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Setting, Warehouse } from './schema';
import { api } from './service';
import type { RulesRunResult } from './api-types';
import { AdjustmentReasonsEditor } from './Adjustments';
import Page from './components/Page';
import { ErrorAlert, Loading, PageHeader, SearchField, Section, SelectField, useNotify } from './ui';

/**
 * Edits the settings. Global settings (warehouse 0) apply everywhere; a warehouse can override
 * any of them. Saving takes effect at once: the server reloads its settings.
 */

export default function SettingsPage() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const settingsQuery = useQuery({ queryKey: ['settings'], queryFn: () => api<Setting[]>('GET', '/api/settings') });
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const settings = settingsQuery.data ?? [];
  const [scope, setScope] = useState(0);
  const [search, setSearch] = useState('');
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [newName, setNewName] = useState('');
  const [newValue, setNewValue] = useState('');
  const [error, setError] = useState<unknown>(null);

  const refresh = () => queryClient.invalidateQueries({ queryKey: ['settings'] });
  useEffect(() => setEdits({}), [scope]);

  const globals = new Map(settings.filter((s) => s.warehouseId === 0).map((s) => [s.name, s.value]));
  const overrides = new Map(settings.filter((s) => s.warehouseId === scope).map((s) => [s.name, s.value]));
  const needle = search.trim().toLowerCase();
  const names = [...new Set([...globals.keys(), ...(scope ? overrides.keys() : [])])].sort().filter((n) => !needle || n.toLowerCase().includes(needle));

  const run = async (work: () => Promise<unknown>, message: string) => {
    try {
      await work();
      notify(message);
      setError(null);
      await refresh();
      return true;
    } catch (e) {
      setError(e);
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
      notify(`Rules ran in ${(r.durationMs / 1000).toFixed(1)} s: ${r.openExceptions} open exceptions`);
      setError(null);
    } catch (e) {
      setError(e);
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
      <PageHeader title="Settings"
        subtitle={scope ? 'Values set here override the global value for this warehouse.' : 'Global settings apply everywhere. Changes take effect at once.'}
        actions={<Button variant="outlined" onClick={runRules} disabled={running}>{running ? 'Running rules…' : 'Run rules now'}</Button>}>
        <SelectField label="Applies to" value={scope} onChange={(v) => setScope(v ?? 0)} minWidth={240}
          options={[{ value: 0, label: 'All warehouses (global)' }, ...(warehouses.data ?? []).map((w) => ({ value: w.id, label: w.name }))]} />
        <SearchField value={search} onChange={setSearch} label="Search settings" />
      </PageHeader>
      <Stack spacing={2}>
        <Section>
          <ErrorAlert error={error ?? settingsQuery.error} onClose={error ? () => setError(null) : undefined} onRetry={error ? undefined : () => settingsQuery.refetch()} sx={{ mb: 1 }} />
          {settingsQuery.isPending ? <Loading label="Loading the settings" /> : (
            // An editable grid (a field in every row), so a plain table rather than DataTable.
            <Table size="small" aria-label="Settings">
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
                      <TableCell sx={{ fontWeight: overridden ? 700 : 400, fontFamily: 'monospace' }}>{name}</TableCell>
                      <TableCell>
                        <TextField size="small" value={value} onChange={(e) => setEdits({ ...edits, [name]: e.target.value })}
                          onKeyDown={(e) => { if (e.key === 'Enter' && changed) save(name, value); }}
                          slotProps={{ htmlInput: { 'aria-label': `Value of ${name}` } }} />
                      </TableCell>
                      {scope ? <TableCell>{globals.get(name) ?? '—'}</TableCell> : null}
                      <TableCell>
                        <Stack direction="row" spacing={1}>
                          <Button size="small" variant="outlined" disabled={!changed} onClick={() => save(name, value)} aria-label={`Save ${name}`}>Save</Button>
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
          )}
        </Section>
        <AdjustmentReasonsEditor />
      </Stack>
    </Page>
  );
}
