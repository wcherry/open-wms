/** Freight documents (design.md §17.7): the VICS-style bill of lading and per-order packing
 * lists, laid out for printing. */
import React, { useEffect, useState } from 'react';
import { Alert, Box, Stack, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { api, errorMessage } from './service';
import { formatShortDate, formatShortDateTime } from './helper';
import BarCode from './components/BarCode';
import type { BillOfLading, BolStop, ManifestAddress, PackingList } from './api-types';
import { formatNumber, PaperSheet } from './ui';

const lines = (a?: ManifestAddress | null) =>
  !a ? ['–'] : [a.name, a.street1, a.street2, [a.city, a.state, a.postalCode].filter(Boolean).join(', '), a.country, a.contactPhone && `Tel ${a.contactPhone}`]
    .filter((l): l is string => !!l);

function Party({ title, address }: { title: string; address?: ManifestAddress | null }) {
  return (
    <Box sx={{ flex: 1, border: '1px solid black', p: 1 }}>
      <Typography variant="caption" sx={{ fontWeight: 700 }}>{title}</Typography>
      {lines(address).map((l) => <Typography key={l} variant="body2">{l}</Typography>)}
    </Box>
  );
}

const weight = (w?: number | null) => (w == null ? '' : formatNumber(w));

function Signatures() {
  return (
    <Stack direction="row" spacing={4} sx={{ mt: 4 }}>
      {['Shipper signature / date', 'Carrier signature / pickup date', 'Consignee signature / date'].map((s) => (
        <Box key={s} sx={{ flex: 1, borderTop: '1px solid black', pt: 0.5 }}><Typography variant="caption">{s}</Typography></Box>
      ))}
    </Stack>
  );
}

/** One underlying bill of lading: a consignee's orders and carrier information. */
function StopBill({ bol, stop }: { bol: BillOfLading; stop: BolStop }) {
  return (
    <Box sx={{ pageBreakBefore: 'always', mt: 3 }} data-testid="bol-stop">
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Box>
          <Typography variant="h6" sx={{ fontWeight: 800 }}>Straight Bill of Lading · Stop {stop.stop}</Typography>
          <Typography variant="body2">BOL {stop.bolNumber} · master {bol.bolNumber}{stop.hazmat ? ' · HAZARDOUS MATERIALS' : ''}</Typography>
        </Box>
        <BarCode uuid={stop.bolNumber} />
      </Stack>
      <Stack direction="row" spacing={1} sx={{ my: 1 }}>
        <Party title="SHIP FROM" address={bol.shipper} />
        <Party title="SHIP TO" address={stop.consignee} />
      </Stack>
      {stop.instructions.length > 0 && (
        <Box sx={{ border: '1px solid black', p: 1, mb: 1 }}>
          <Typography variant="caption" sx={{ fontWeight: 700 }}>SPECIAL INSTRUCTIONS</Typography>
          {stop.instructions.map((i) => <Typography key={i} variant="body2">{i}</Typography>)}
        </Box>
      )}
      <Typography variant="subtitle2">Customer order information</Typography>
      <Table size="small">
        <TableHead><TableRow><TableCell>Order</TableCell><TableCell>Customer PO</TableCell><TableCell align="right">Cartons</TableCell><TableCell align="right">Pieces</TableCell><TableCell align="right">Weight</TableCell></TableRow></TableHead>
        <TableBody>
          {stop.orders.map((o) => (
            <TableRow key={o.orderId}>
              <TableCell>{o.orderNumber}</TableCell><TableCell>{o.customerPo ?? ''}</TableCell><TableCell align="right">{o.cartons}</TableCell>
              <TableCell align="right">{o.pieces}</TableCell><TableCell align="right">{weight(o.weight)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <Typography variant="subtitle2" sx={{ mt: 1 }}>Carrier information</Typography>
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>HM</TableCell><TableCell>Description</TableCell><TableCell align="right">Pieces</TableCell><TableCell align="right">Weight</TableCell><TableCell>NMFC</TableCell><TableCell>Class</TableCell></TableRow>
        </TableHead>
        <TableBody>
          {stop.commodities.map((c) => (
            <TableRow key={`${c.hazmat}-${c.freightClass}-${c.nmfcCode}-${c.description}`}>
              <TableCell>{c.hazmat ? 'X' : ''}</TableCell><TableCell>{c.description}</TableCell><TableCell align="right">{c.pieces}</TableCell>
              <TableCell align="right">{weight(c.weight)}</TableCell><TableCell>{c.nmfcCode ?? ''}</TableCell><TableCell>{c.freightClass ?? ''}</TableCell>
            </TableRow>
          ))}
          <TableRow>
            <TableCell colSpan={2}><b>{stop.handlingUnits} handling units ({stop.cartons} cartons, {stop.pallets} pallets)</b></TableCell>
            <TableCell align="right"><b>{stop.pieces}</b></TableCell><TableCell align="right"><b>{weight(stop.weight)}</b></TableCell><TableCell colSpan={2} />
          </TableRow>
        </TableBody>
      </Table>
      <Signatures />
    </Box>
  );
}

/** The master bill of lading and an underlying bill per stop. */
export function BolView({ bol }: { bol: BillOfLading }) {
  return (
    <PaperSheet className="print-area" sx={{ p: 2 }}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Box>
          <Typography variant="h5" sx={{ fontWeight: 800 }}>Master Bill of Lading</Typography>
          <Typography variant="body2">BOL {bol.bolNumber} · Load {bol.referenceNumber ?? bol.loadId} · {bol.status.toLowerCase()}</Typography>
          <Typography variant="body2">
            {bol.shipDate ? `Ship date ${formatShortDateTime(new Date(bol.shipDate))}` : ''}{bol.dockName ? ` · Dock ${bol.dockName}` : ''}
          </Typography>
        </Box>
        <BarCode uuid={bol.bolNumber} />
      </Stack>
      <Stack direction="row" spacing={1} sx={{ my: 1 }}>
        <Party title="SHIP FROM" address={bol.shipper} />
        <Box sx={{ flex: 1, border: '1px solid black', p: 1 }}>
          <Typography variant="caption" sx={{ fontWeight: 700 }}>CARRIER</Typography>
          <Typography variant="body2">{bol.carrierName ?? '–'}</Typography>
          <Typography variant="body2">Trailer {bol.trailerNumber ?? '–'} · Seal {bol.sealNumber ?? '–'}</Typography>
          <Typography variant="body2">Freight charges: prepaid unless marked otherwise</Typography>
        </Box>
      </Stack>
      <Table size="small">
        <TableHead><TableRow><TableCell>Stop</TableCell><TableCell>BOL</TableCell><TableCell>Ship to</TableCell><TableCell align="right">Handling units</TableCell><TableCell align="right">Pieces</TableCell><TableCell align="right">Weight</TableCell></TableRow></TableHead>
        <TableBody>
          {bol.stops.length === 0 && <TableRow><TableCell colSpan={6}>Nothing is picked onto this load yet.</TableCell></TableRow>}
          {bol.stops.map((s) => (
            <TableRow key={s.stop}>
              <TableCell>{s.stop}</TableCell><TableCell>{s.bolNumber}</TableCell><TableCell>{lines(s.consignee).slice(0, 2).join(', ')}</TableCell>
              <TableCell align="right">{s.handlingUnits}</TableCell><TableCell align="right">{s.pieces}</TableCell><TableCell align="right">{weight(s.weight)}</TableCell>
            </TableRow>
          ))}
          <TableRow>
            <TableCell colSpan={3}><b>Total{bol.hazmat ? ' · contains hazardous materials' : ''}</b></TableCell>
            <TableCell align="right"><b>{bol.handlingUnits}</b></TableCell><TableCell align="right"><b>{bol.pieces}</b></TableCell><TableCell align="right"><b>{weight(bol.weight)}</b></TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <Signatures />
      {bol.stops.map((s) => <StopBill key={s.stop} bol={bol} stop={s} />)}
    </PaperSheet>
  );
}

export function PackingListView({ list }: { list: PackingList }) {
  const item = (i: { sku: string; name?: string | null; lotScanCode?: string | null; bestBy?: string | null; qty: number }, key: string) => (
    <TableRow key={key}>
      <TableCell>{i.sku}</TableCell><TableCell>{i.name ?? ''}</TableCell><TableCell>{i.lotScanCode ?? ''}</TableCell>
      <TableCell>{i.bestBy ? formatShortDate(new Date(i.bestBy)) : ''}</TableCell><TableCell align="right">{i.qty}</TableCell>
    </TableRow>
  );
  return (
    <Box sx={{ backgroundColor: 'white', p: 2, pageBreakAfter: 'always' }} data-testid="packing-list">
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Box>
          <Typography variant="h5" sx={{ fontWeight: 800 }}>Packing List</Typography>
          <Typography variant="body2">Order {list.orderNumber}{list.customerPo ? ` · PO ${list.customerPo}` : ''}{list.loadReference ? ` · Load ${list.loadReference}` : ''}</Typography>
          <Typography variant="body2">{list.cartonCount} cartons · {list.totalUnits} units</Typography>
        </Box>
        <BarCode uuid={list.orderNumber} />
      </Stack>
      <Stack direction="row" spacing={1} sx={{ my: 1 }}>
        <Party title="SHIP FROM" address={list.shipFrom} />
        <Party title="SHIP TO" address={list.shipTo} />
      </Stack>
      {list.deliveryInstructions && <Typography variant="body2" sx={{ mb: 1 }}><b>Instructions:</b> {list.deliveryInstructions}</Typography>}
      <Table size="small">
        <TableHead><TableRow><TableCell>Line</TableCell><TableCell>SKU</TableCell><TableCell>Description</TableCell><TableCell align="right">Ordered</TableCell><TableCell align="right">Shipped</TableCell></TableRow></TableHead>
        <TableBody>
          {list.lines.map((l) => (
            <TableRow key={l.lineNumber}>
              <TableCell>{l.lineNumber}</TableCell><TableCell>{l.sku}</TableCell><TableCell>{l.name ?? ''}</TableCell>
              <TableCell align="right">{l.qtyOrdered}</TableCell><TableCell align="right">{l.qtyShipped}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {list.cartons.map((c) => (
        <Box key={c.number} sx={{ mt: 2 }}>
          <Typography variant="subtitle2">
            Carton {c.number} of {list.cartonCount}{c.sscc ? ` · SSCC ${c.sscc}` : ''}{c.weight != null ? ` · ${weight(c.weight)}` : ''}{c.trackingNumber ? ` · Tracking ${c.trackingNumber}` : ''}
          </Typography>
          <Table size="small">
            <TableHead><TableRow><TableCell>SKU</TableCell><TableCell>Description</TableCell><TableCell>Lot</TableCell><TableCell>Best by</TableCell><TableCell align="right">Qty</TableCell></TableRow></TableHead>
            <TableBody>{c.contents.map((i, n) => item(i, `${c.number}-${n}`))}</TableBody>
          </Table>
        </Box>
      ))}
      {list.loose.length > 0 && (
        <Box sx={{ mt: 2 }}>
          <Typography variant="subtitle2">On the pallet (not in a carton)</Typography>
          <Table size="small"><TableBody>{list.loose.map((i, n) => item(i, `loose-${n}`))}</TableBody></Table>
        </Box>
      )}
    </Box>
  );
}

/** Every packing list on a load: the orders come from its bill of lading. */
export function LoadPackingLists({ loadId }: { loadId: number }) {
  const [lists, setLists] = useState<PackingList[] | null>(null);
  const [error, setError] = useState('');
  useEffect(() => {
    setLists(null);
    setError('');
    if (!loadId) return;
    api<BillOfLading>('GET', `/api/loads/${loadId}/bol`)
      .then((bol) => Promise.all(bol.stops.flatMap((s) => s.orders).map((o) => api<PackingList>('GET', `/api/orders/${o.orderId}/packing-list?loadId=${loadId}`))))
      .then(setLists)
      .catch((e) => setError(errorMessage(e)));
  }, [loadId]);
  if (error) return <Alert severity="error">{error}</Alert>;
  if (!lists) return null;
  if (lists.length === 0) return <Alert severity="info">No orders are picked onto this load yet.</Alert>;
  return <Box className="print-area">{lists.map((l) => <PackingListView key={l.orderId} list={l} />)}</Box>;
}
