import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, FormControl, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, Typography,
} from '@mui/material';
import { DatePicker } from '@mui/x-date-pickers';
import dayjs, { Dayjs } from 'dayjs';
import { BaseProps, ShiftLoadSchedule, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { formatShortTime } from './helper';
import { StatusChip } from './LoadDetailsModal';
import Title from './components/Title';
import Page from './components/Page';

/**
 * The loads in each shift of a day and the workers scheduled to them. "Build schedule" shares a
 * shift's pallets among its workers (design.md §13.5) and replaces the shift's earlier schedule.
 */
export default function LoadSchedulePage({ setNotification }: BaseProps) {
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [date, setDate] = useState<Dayjs | null>(dayjs());
  const [shifts, setShifts] = useState<ShiftLoadSchedule[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    fetchAll('/api/warehouses').then((list: Warehouse[]) => {
      setWarehouses(list);
      if (list.length > 0) setWarehouseId(list[0].id);
    });
  }, []);

  const refresh = async () => {
    if (!warehouseId || !date) return;
    try {
      setShifts(await api<ShiftLoadSchedule[]>('GET', `/api/schedules/loads?warehouseId=${warehouseId}&date=${date.format('YYYY-MM-DD')}`));
      setError('');
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  useEffect(() => { refresh(); }, [warehouseId, date]);

  const build = async (shift: ShiftLoadSchedule) => {
    setBusy(true);
    try {
      const result = await api<{ message: string }>('POST', '/api/schedules/loads', { warehouseId, shiftId: shift.shiftCode });
      setNotification(result.message);
      await refresh();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Page display="column" width="calc(100% - 360px)">
      <Paper sx={{ mt: 2 }}>
        <Title>Load Schedule</Title>
        <Stack direction="row" spacing={2} sx={{ p: 2, alignItems: 'center' }}>
          <FormControl sx={{ minWidth: 180 }}>
            <InputLabel id="ls-warehouse">Warehouse</InputLabel>
            <Select labelId="ls-warehouse" label="Warehouse" value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </Select>
          </FormControl>
          <Button onClick={() => setDate((d) => d?.subtract(1, 'day') ?? null)}>Previous day</Button>
          <DatePicker label="Date" value={date} onChange={setDate} />
          <Button onClick={() => setDate((d) => d?.add(1, 'day') ?? null)}>Next day</Button>
        </Stack>
        {error && <Alert severity="error" sx={{ mx: 2, mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
        {shifts.length === 0 && <Typography sx={{ p: 2 }}>No shifts on this day.</Typography>}
        {shifts.map((shift) => (
          <Box key={shift.shiftId} sx={{ p: 2, borderTop: 1, borderColor: 'divider' }}>
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 1 }}>
              <Typography variant="h6">Shift {shift.shiftCode.split('-').pop()}</Typography>
              <Typography color="text.secondary">
                {formatShortTime(shift.startTime)}–{formatShortTime(shift.endTime)} · {shift.workers} workers · {shift.loads.length} loads
              </Typography>
              <span style={{ flexGrow: 1 }} />
              <Button variant="contained" disabled={busy || shift.loads.length === 0 || shift.workers === 0} onClick={() => build(shift)}>
                Build schedule
              </Button>
            </Stack>
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>Load</TableCell><TableCell>Type</TableCell><TableCell>Status</TableCell><TableCell>Dock</TableCell>
                  <TableCell>Expected</TableCell><TableCell>Pallets</TableCell><TableCell>Work</TableCell><TableCell>Workers</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {shift.loads.length === 0 && <TableRow><TableCell colSpan={8}>No loads in this shift.</TableCell></TableRow>}
                {shift.loads.map((load) => (
                  <TableRow key={load.loadId}>
                    <TableCell>{String(load.loadId).padStart(6, '0')} {load.referenceNumber ? `(${load.referenceNumber})` : ''}</TableCell>
                    <TableCell>{load.loadType === 'SHIPPING' ? 'Shipping' : 'Receiving'}</TableCell>
                    <TableCell><StatusChip status={load.status} /></TableCell>
                    <TableCell>{load.dockName ?? '–'}</TableCell>
                    <TableCell>{formatShortTime(load.expectedDelivery)}</TableCell>
                    <TableCell>{load.numberOfPallets}</TableCell>
                    <TableCell>{load.startTime ? `${formatShortTime(load.startTime)}–${formatShortTime(load.endTime as Date)}` : 'Not scheduled'}</TableCell>
                    <TableCell>
                      <Stack direction="row" spacing={0.5} sx={{ flexWrap: 'wrap' }}>
                        {load.workers.map((w) => (
                          <Chip key={w.workerId} size="small" label={`${w.name} · ${w.units}`}
                            title={`${formatShortTime(w.startTime)}–${formatShortTime(w.endTime)}`} />
                        ))}
                      </Stack>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Box>
        ))}
      </Paper>
    </Page>
  );
}
