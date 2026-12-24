/** Parcel shipping (design.md §17.9): rate and label a closed carton at the packing station,
 * void a label, and close out a carrier's parcels for the day. */
import React, { useEffect, useState } from 'react';
import { Alert, Box, Button, Chip, Paper, Radio, Stack, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import type { ParcelManifest, ParcelShipment, RateQuote } from './api-types';
import { DataTable, ErrorAlert, StatusChip, WarehouseSelect, formatDate, humanize } from './ui';

const money = (v: number | null | undefined, currency?: string | null) => (v == null ? '–' : `${v.toFixed(2)} ${currency ?? ''}`.trim());
const day = (d?: string | null) => formatDate(d);
const openLabel = (cartonId: number) => window.open(`/api/cartons/${cartonId}/shipping-label`, '_blank', 'noopener');

/** "Rate & label" for a closed carton, or its label once bought. */
export function ParcelLabel({ cartonId, onNotify }: { cartonId: number; onNotify: (message: string) => void }) {
  const queryClient = useQueryClient();
  const [quote, setQuote] = useState<RateQuote | null>(null);
  const [rateId, setRateId] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const shipments = useQuery({ queryKey: ['parcel', 'carton', cartonId], queryFn: () => api<ParcelShipment[]>('GET', `/api/parcel/shipments?cartonId=${cartonId}`) });
  const live = (shipments.data ?? []).find((s) => s.status !== 'VOIDED');
  useEffect(() => { setQuote(null); setRateId(''); setError(''); }, [cartonId]);

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError('');
    try { await work(); } catch (e) { setError(errorMessage(e)); } finally { setBusy(false); }
  };
  const refresh = () => {
    queryClient.invalidateQueries({ queryKey: ['parcel'] });
    queryClient.invalidateQueries({ queryKey: ['packing'] });
  };
  const rate = () => run(async () => {
    const q = await api<RateQuote>('POST', `/api/cartons/${cartonId}/rates`);
    setQuote(q);
    setRateId(q.recommendedRateId ?? '');
  });
  const buy = () => run(async () => {
    const s = await api<ParcelShipment>('POST', `/api/cartons/${cartonId}/shipping-label`, { rateId });
    setQuote(null);
    onNotify(`Label bought: ${s.carrier} ${s.trackingNumber}`);
    refresh();
    openLabel(cartonId);
  });
  const voidLabel = () => run(async () => {
    await api<ParcelShipment>('DELETE', `/api/cartons/${cartonId}/shipping-label`);
    onNotify('Label voided');
    refresh();
  });

  return (
    <Box sx={{ mt: 2 }}>
      <Typography variant="h6">Parcel</Typography>
      {error && <Alert severity="error" onClose={() => setError('')} sx={{ my: 1 }}>{error}</Alert>}
      {live ? (
        <Stack spacing={1}>
          <Typography>
            {live.carrier} {live.service} · {money(live.rate, live.currency)} · tracking <b>{live.trackingNumber}</b>{' '}
            <StatusChip status={live.status} />
          </Typography>
          <Stack direction="row" spacing={1}>
            <Button variant="contained" onClick={() => openLabel(cartonId)}>Print shipping label</Button>
            {live.status === 'LABELED' && <Button color="error" disabled={busy} onClick={voidLabel}>Void label</Button>}
          </Stack>
        </Stack>
      ) : (
        <>
          <Button variant="contained" disabled={busy} onClick={rate}>{quote ? 'Rate again' : 'Rate & label'}</Button>
          {quote && (
            <Box sx={{ mt: 1 }}>
              {!quote.address.verified && <Alert severity="warning" sx={{ mb: 1 }}>The carrier couldn't verify the address: {quote.address.messages.join('; ')}</Alert>}
              {quote.address.suggested && (
                <Alert severity="info" sx={{ mb: 1 }}>
                  Rated to the corrected address: {[quote.address.suggested.street1, quote.address.suggested.city, quote.address.suggested.state, quote.address.suggested.zip].filter(Boolean).join(', ')}
                </Alert>
              )}
              {quote.note && <Alert severity="warning" sx={{ mb: 1 }}>{quote.note}</Alert>}
              <Typography variant="body2" color="text.secondary">
                {quote.serviceLevel ? `Service level ${quote.serviceLevel}. ` : ''}{quote.requestedDeliveryDate ? `Deliver by ${day(quote.requestedDeliveryDate)}.` : ''}
              </Typography>
              <DataTable label="Rates" rowKey={(r) => r.id} rows={quote.rates} empty="No carrier offered a rate."
                onRowClick={(r) => setRateId(r.id)} isCurrent={(r) => r.id === rateId}
                columns={[
                  { id: 'pick', header: 'Choose', cell: (r) => <Radio size="small" checked={r.id === rateId} onChange={() => setRateId(r.id)} slotProps={{ input: { 'aria-label': `${r.carrier} ${r.service}` } }} /> },
                  { id: 'carrier', header: 'Carrier' },
                  { id: 'service', header: 'Service' },
                  { id: 'rate', header: 'Rate', numeric: true, cell: (r) => money(r.rate, r.currency) },
                  { id: 'deliveryDays', header: 'Days', numeric: true, cell: (r) => r.deliveryDays ?? '—' },
                  { id: 'notes', header: 'Notes', cell: (r) => (
                    <Stack direction="row" spacing={0.5}>
                      {r.id === quote.recommendedRateId && <Chip size="small" color="success" label="best" />}
                      {r.meetsDate === false && <Chip size="small" label="late" />}
                      {!r.matchesService && <Chip size="small" variant="outlined" label="other service" />}
                    </Stack>
                  ) },
                ]} />
              <Button variant="contained" sx={{ mt: 1 }} disabled={busy || !rateId} onClick={buy}>Buy label</Button>
            </Box>
          )}
        </>
      )}
    </Box>
  );
}

/** The day's parcels by carrier, closed out onto a manifest for the driver. */
export function ParcelCloseOut() {
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<ParcelManifest | null>(null);
  const shipments = useQuery({
    queryKey: ['parcel', 'warehouse', warehouseId],
    enabled: !!warehouseId,
    queryFn: () => api<ParcelShipment[]>('GET', `/api/parcel/shipments?warehouseId=${warehouseId}`),
  });
  const labeled = (shipments.data ?? []).filter((s) => s.status === 'LABELED');
  const carriers = [...new Set(labeled.map((s) => s.carrier ?? ''))].filter(Boolean);

  const close = async (carrier: string) => {
    setError(null);
    try {
      setDone(await api<ParcelManifest>('POST', '/api/parcel/manifest', { warehouseId, carrier }));
      queryClient.invalidateQueries({ queryKey: ['parcel'] });
    } catch (e) { setError(e); }
  };

  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 2, flexWrap: 'wrap', rowGap: 1 }}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
        {shipments.isSuccess && carriers.length === 0 && <Typography color="text.secondary">No labels waiting for a manifest.</Typography>}
        {carriers.map((c) => (
          <Button key={c} variant="contained" onClick={() => close(c)}>
            Close out {c} ({labeled.filter((s) => s.carrier === c).length})
          </Button>
        ))}
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      {done && (
        <Alert severity="success" onClose={() => setDone(null)} sx={{ mb: 1 }}>
          {done.count} {done.carrier} parcel(s) manifested.{' '}
          {done.manifestUrl && <a href={done.manifestUrl} target="_blank" rel="noopener noreferrer">Print the manifest</a>}
        </Alert>
      )}
      <DataTable label="Parcels" rowKey={(s) => s.id} rows={shipments.data} loading={!!warehouseId && shipments.isPending}
        error={shipments.error} onRetry={() => shipments.refetch()} empty="No parcels from this warehouse yet."
        columns={[
          { id: 'orderNumber', header: 'Order', sortable: true },
          { id: 'sscc', header: 'Carton' },
          { id: 'carrier', header: 'Carrier', sortable: true, cell: (s) => `${s.carrier ?? ''} ${s.service ?? ''}`.trim() },
          { id: 'trackingNumber', header: 'Tracking' },
          { id: 'rate', header: 'Rate', numeric: true, cell: (s) => money(s.rate, s.currency) },
          { id: 'status', header: 'Status', cell: (s) => (
            <Stack direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
              <StatusChip status={s.status} />
              {s.trackingStatus && <span>{humanize(s.trackingStatus)}</span>}
            </Stack>
          ) },
          { id: 'deliveredAt', header: 'Delivered', cell: (s) => day(s.deliveredAt) },
        ]} />
    </Paper>
  );
}
