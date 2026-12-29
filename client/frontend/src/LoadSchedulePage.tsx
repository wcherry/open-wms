import React, { useState } from 'react';
import { Button, Chip, Stack, Tooltip } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import { api } from './service';
import { formatShortTime } from './helper';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';
import Page from './components/Page';
import type { ShiftLoadSchedule } from './api-types';
import { DataTable, DateField, EmptyState, ErrorAlert, Loading, PageHeader, Section, StatusChip, WarehouseSelect, useNotify, type Column } from './ui';

type ScheduledLoad = ShiftLoadSchedule['loads'][number];

const columns: Column<ScheduledLoad>[] = [
  { id: 'loadId', header: 'Load', cell: (l) => `${String(l.loadId).padStart(6, '0')}${l.referenceNumber ? ` (${l.referenceNumber})` : ''}` },
  { id: 'loadType', header: 'Direction', cell: (l) => (l.loadType === 'SHIPPING' ? 'Shipping' : 'Receiving') },
  { id: 'status', header: 'Status', cell: (l) => <StatusChip status={l.status} kind="load" /> },
  { id: 'dockName', header: 'Dock', cell: (l) => l.dockName ?? '—' },
  { id: 'expectedDelivery', header: 'Expected', cell: (l) => formatShortTime(l.expectedDelivery) },
  { id: 'numberOfPallets', header: 'Pallets', numeric: true },
  { id: 'work', header: 'Work', cell: (l) => (l.startTime ? `${formatShortTime(l.startTime)}–${l.endTime ? formatShortTime(l.endTime) : '…'}` : 'Not scheduled') },
  { id: 'workers', header: 'Workers', cell: (l) => (
    <Stack direction="row" spacing={0.5} sx={{ flexWrap: 'wrap', rowGap: 0.5 }}>
      {l.workers.map((w) => (
        <Tooltip key={w.workerId} title={`${formatShortTime(w.startTime)}–${formatShortTime(w.endTime)}`}>
          <Chip size="small" variant="outlined" label={`${w.name} · ${w.units}`} />
        </Tooltip>
      ))}
    </Stack>
  ) },
];

/** Workforce → Load schedule: each shift's loads and who works them, built from the shift's crew. */
export default function LoadSchedulePage() {
  const notify = useNotify();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [date, setDate] = useState(() => localToday(localeSettings().timeZone));
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const shifts = useQuery({
    queryKey: ['load-schedule', warehouseId, date],
    enabled: !!warehouseId,
    queryFn: () => api<ShiftLoadSchedule[]>('GET', `/api/schedules/loads?warehouseId=${warehouseId}&date=${date}`),
  });

  const build = async (shift: ShiftLoadSchedule) => {
    setBusy(true);
    setError(null);
    try {
      const result = await api<{ message: string }>('POST', '/api/schedules/loads', { warehouseId, shiftId: shift.shiftCode });
      notify(result.message);
      await shifts.refetch();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Page>
      <PageHeader title="Load schedule">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
        <Button onClick={() => setDate(addDays(date, -1))}>Previous day</Button>
        <DateField label="Date" value={date} onChange={(d) => d && setDate(d)} />
        <Button onClick={() => setDate(addDays(date, 1))}>Next day</Button>
      </PageHeader>
      <ErrorAlert error={error ?? shifts.error} onClose={error ? () => setError(null) : undefined} onRetry={shifts.error ? () => shifts.refetch() : undefined} sx={{ mb: 2 }} />
      {shifts.isPending && warehouseId ? <Loading label="Loading the shifts" /> : shifts.data?.length === 0 ? (
        <EmptyState title="No shifts on this day." />
      ) : (
        <Stack spacing={2}>
          {(shifts.data ?? []).map((shift) => (
            <Section key={shift.shiftId} title={`Shift ${shift.shiftCode.split('-').pop()}`}
              subtitle={`${formatShortTime(shift.startTime)}–${formatShortTime(shift.endTime)} · ${shift.workers} workers · ${shift.loads.length} loads`}
              actions={<Button variant="contained" disabled={busy || shift.loads.length === 0 || shift.workers === 0} onClick={() => build(shift)}>Build schedule</Button>}>
              <DataTable label={`Loads in shift ${shift.shiftCode}`} columns={columns} rows={shift.loads} rowKey={(l) => l.loadId} empty="No loads in this shift." />
            </Section>
          ))}
        </Stack>
      )}
    </Page>
  );
}
