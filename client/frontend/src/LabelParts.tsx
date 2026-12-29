/**
 * Receiving labels (design.md §19.4): a 4×6 inch GS1 logistics label for a pallet or container,
 * the dialog that labels a pallet at the dock, and printing several LPN labels at once.
 */
import React, { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert, Box, Button, Checkbox, FormControlLabel, Stack, Typography } from '@mui/material';
import PrintIcon from '@mui/icons-material/Print';
import DownloadIcon from '@mui/icons-material/Download';
import { useBarcode } from '@createnextapp/react-barcode';
import { api, errorMessage } from './service';
import { download } from './ReportsPage';
import type { LabelBarcode, PalletLabel } from './api-types';
import { DetailDialog, ErrorAlert, Loading } from './ui';

/** JsBarcode writes FNC1 as character 207; the server sends the GS1 group separator (0x1D). */
export const toJsBarcode = (b: Pick<LabelBarcode, 'data' | 'gs1'>) => (b.gs1 ? b.data.replace(/\u001d/g, String.fromCharCode(207)) : b.data);

function Bars({ barcode, height }: { barcode: LabelBarcode, height: number }) {
  const { inputRef } = useBarcode({
    value: toJsBarcode(barcode),
    options: { format: 'CODE128', ean128: barcode.gs1, height, width: 2, displayValue: false, margin: 0 } as any,
  });
  return <svg ref={inputRef} />;
}

const shortDate = (d?: string | null) => (d ? d.slice(0, 10) : '');

/** The printable label: from and to, the item, quantity, lot and best-by, then the bar codes. */
export function PalletLabelView({ label }: { label: PalletLabel }) {
  return (
    <Box className="label" data-testid="pallet-label"
      sx={{ width: '4in', minHeight: '6in', boxSizing: 'border-box', border: '2px solid black', p: 2, bgcolor: 'white', color: 'black', fontFamily: 'monospace' }}>
      <Typography variant="body2">FROM {label.vendorName ?? ''}</Typography>
      <Typography variant="body2">TO {label.warehouseName ?? ''}</Typography>
      {label.loadReference && <Typography variant="body2">LOAD {label.loadReference}</Typography>}
      <Box sx={{ borderTop: '2px solid black', my: 1 }} />
      {label.sku ? (
        <>
          <Typography variant="h4" sx={{ fontFamily: 'monospace' }}>{label.sku}</Typography>
          {label.itemName && <Typography>{label.itemName}</Typography>}
          <Typography variant="h6">QTY {label.qtyDisplay ?? label.qty}</Typography>
        </>
      ) : label.lines.length > 0 ? (
        <Typography variant="h6">MIXED: {label.lines.length} items, {label.qty} units</Typography>
      ) : (
        <Typography variant="h6">{label.containerType}</Typography>
      )}
      {label.lotCode && <Typography>LOT {label.lotCode}</Typography>}
      {label.bestBy && <Typography>BEST BY {shortDate(label.bestBy)}</Typography>}
      <Box sx={{ borderTop: '2px solid black', my: 1 }} />
      {label.barcodes.map((b, i) => (
        <Box key={b.text} sx={{ mb: 1.5 }}>
          <Bars barcode={b} height={i === label.barcodes.length - 1 ? 110 : 70} />
          <Typography variant="body2" sx={{ fontFamily: 'monospace' }}>{b.text}</Typography>
        </Box>
      ))}
    </Box>
  );
}

/** Print and ZPL buttons for labels on screen. */
function PrintButtons({ palletId, onError }: { palletId?: number, onError: (m: string) => void }) {
  return (
    <>
      <Button startIcon={<PrintIcon />} onClick={() => window.print()}>Print</Button>
      {palletId != null && (
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/pallets/${palletId}/label?format=zpl`, `label-${palletId}.zpl`).catch((e) => onError(errorMessage(e)))}>ZPL</Button>
      )}
    </>
  );
}

/**
 * Labels a pallet of a load at the dock. A pallet without a code gets an LPN at once; one with a
 * code can be reprinted or, when its code won't scan, given a new LPN.
 */
export function LabelDialog({ loadId, pallet, onClose, onLabelled }: {
  loadId: number,
  pallet: { id: number, scanCode?: string | null },
  onClose: () => void,
  onLabelled: (label: PalletLabel) => void,
}) {
  const hasCode = !!pallet.scanCode?.trim();
  const [replace, setReplace] = useState(false);
  const [label, setLabel] = useState<PalletLabel | null>(null);
  const [error, setError] = useState('');
  const make = async () => {
    setError('');
    try {
      const l = await api<PalletLabel>('POST', `/api/loads/${loadId}/pallets/${pallet.id}/label`, { replace });
      setLabel(l);
      onLabelled(l);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <DetailDialog open onClose={onClose} maxWidth="sm" title={`Label pallet ${pallet.scanCode || `#${pallet.id}`}`}
      actions={label ? <PrintButtons palletId={label.palletId} onError={setError} /> : <Button variant="outlined" onClick={make}>{hasCode && !replace ? 'Print its label' : 'Make label'}</Button>}>
        <Stack spacing={2}>
          {!label && (
            hasCode ? (
              <FormControlLabel control={<Checkbox checked={replace} onChange={(e) => setReplace(e.target.checked)} />}
                label={`${pallet.scanCode} won't scan: give the pallet a new LPN`} />
            ) : (
              <Typography>This pallet has no bar code. It gets a new LPN that scans at once.</Typography>
            )
          )}
          <ErrorAlert error={error || null} onClose={() => setError('')} />
          {label && <Alert severity="success">{label.message}{label.replacedCode ? ` (the old code is kept in the pallet's history)` : ''}</Alert>}
          {label && <Box className="print-area"><PalletLabelView label={label} /></Box>}
        </Stack>
    </DetailDialog>
  );
}

/** The LPN labels of containers, for printing together (Inventory → Containers). */
export function PrintLabelsDialog({ ids, onClose }: { ids: number[], onClose: () => void }) {
  const [actionError, setError] = useState('');
  const query = useQuery({
    queryKey: ['pallet-labels', ids],
    queryFn: () => Promise.all(ids.map((id) => api<PalletLabel>('GET', `/api/pallets/${id}/label`))),
  });
  const labels = query.data ?? [];
  const error = actionError || (query.error ? errorMessage(query.error) : '');
  return (
    <DetailDialog open onClose={onClose} maxWidth="md" title={`LPN labels (${ids.length})`}
      actions={<PrintButtons palletId={labels.length === 1 ? labels[0].palletId : undefined} onError={setError} />}>
      <ErrorAlert error={error || null} onClose={() => setError('')} sx={{ mb: 1 }} />
      {labels.length === 0 && !error && <Loading label="Loading the labels" />}
      <Stack className="print-area label-sheet" direction="row" spacing={2} sx={{ flexWrap: 'wrap', rowGap: 2 }}>
        {labels.map((l) => <PalletLabelView key={l.palletId} label={l} />)}
      </Stack>
    </DetailDialog>
  );
}
