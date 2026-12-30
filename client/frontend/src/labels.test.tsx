import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import { renderWithQuery } from './testing';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import { LabelDialog, PalletLabelView, PrintLabelsDialog, toJsBarcode } from './LabelParts';
import type { PalletLabel } from './api-types';

vi.mock('@createnextapp/react-barcode', () => ({ useBarcode: () => ({ inputRef: { current: null } }) }));

type Call = { url: string; method: string; body?: any };

const lpn = '106141410000000427';
const label = (over: Partial<PalletLabel> = {}): PalletLabel => ({
  palletId: 42, loadId: 7, warehouseId: 1, containerType: 'PALLET', lpn, sscc: lpn, format: 'GS1_128',
  barcodes: [
    { data: '021061414100001915270309374\u001d10LOT-1', text: '(02) 10614141000019 (15) 270309 (37) 4 (10) LOT-1', gs1: true },
    { data: `00${lpn}`, text: `(00) ${lpn}`, gs1: true },
  ],
  sku: '1000-1000-01', itemName: 'Strawberries 10lb', gtin: '10614141000019', gtinAi: '02', count: 4, countUom: 'LY', qty: 48, qtyDisplay: '4 LY',
  lotCode: 'LOT-1', bestBy: '2027-03-09T00:00:00Z', lines: [], warehouseName: 'Fresno', loadReference: 'PO-7', vendorName: 'Valley Berry Farms',
  replacedCode: null, message: `Pallet labelled ${lpn}`, ...over,
});

function mockApi(answer: (c: Call) => unknown) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: typeof init?.body === 'string' ? JSON.parse(init.body) : undefined };
    calls.push(call);
    return Promise.resolve(new Response(JSON.stringify(answer(call)), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

afterEach(() => vi.restoreAllMocks());

test('GS1 separators become JsBarcode FNC1 characters; plain codes are left alone', () => {
  expect(toJsBarcode({ data: '0210614141000019374\u001d10A', gs1: true })).toBe(`0210614141000019374${String.fromCharCode(207)}10A`);
  expect(toJsBarcode({ data: 'VEND\u001d7', gs1: false })).toBe('VEND\u001d7');
});

test('the label shows from and to, the item, quantity, lot, best-by and each bar code line', () => {
  render(<PalletLabelView label={label()} />);
  expect(screen.getByText('FROM Valley Berry Farms')).toBeInTheDocument();
  expect(screen.getByText('TO Fresno')).toBeInTheDocument();
  expect(screen.getByText('1000-1000-01')).toBeInTheDocument();
  expect(screen.getByText('QTY 4 LY')).toBeInTheDocument();
  expect(screen.getByText('LOT LOT-1')).toBeInTheDocument();
  expect(screen.getByText('BEST BY 2027-03-09')).toBeInTheDocument();
  expect(screen.getByText(`(00) ${lpn}`)).toBeInTheDocument();
  expect(screen.getByText('(02) 10614141000019 (15) 270309 (37) 4 (10) LOT-1')).toBeInTheDocument();
});

test('a pallet without a code is labelled at once', async () => {
  const calls = mockApi(() => label());
  const labelled = vi.fn();
  render(<LabelDialog loadId={7} pallet={{ id: 42, scanCode: '' }} onClose={() => {}} onLabelled={labelled} />);
  expect(screen.getByText(/has no bar code/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Make label' }));
  expect(await screen.findByText(`Pallet labelled ${lpn}`)).toBeInTheDocument();
  expect(calls[0]).toEqual({ url: '/api/loads/7/pallets/42/label', method: 'POST', body: { replace: false } });
  expect(labelled).toHaveBeenCalled();
  expect(screen.getByRole('button', { name: 'Print' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'ZPL' })).toBeInTheDocument();
});

test('a code that will not scan is replaced, and the old one is kept', async () => {
  const calls = mockApi(() => label({ replacedCode: 'VEND-77', message: `Pallet VEND-77 relabelled ${lpn}` }));
  render(<LabelDialog loadId={7} pallet={{ id: 42, scanCode: 'VEND-77' }} onClose={() => {}} onLabelled={() => {}} />);
  expect(screen.getByRole('button', { name: 'Print its label' })).toBeInTheDocument();
  await userEvent.click(screen.getByLabelText("VEND-77 won't scan: give the pallet a new LPN"));
  await userEvent.click(screen.getByRole('button', { name: 'Make label' }));
  expect(await screen.findByText(/relabelled/)).toHaveTextContent("kept in the pallet's history");
  expect(calls[0].body).toEqual({ replace: true });
});

test('new containers print their LPN labels together', async () => {
  const calls = mockApi((c) => {
    const id = Number(c.url.split('/')[3]);
    return label({ palletId: id, lpn: `L${id}`, sku: null, qty: 0, lines: [], lotCode: null, bestBy: null, barcodes: [{ data: `00L${id}`, text: `(00) L${id}`, gs1: true }] });
  });
  renderWithQuery(<PrintLabelsDialog ids={[5, 6]} onClose={() => {}} />);
  await waitFor(() => expect(screen.getAllByTestId('pallet-label')).toHaveLength(2));
  expect(calls.map((c) => c.url)).toEqual(['/api/pallets/5/label', '/api/pallets/6/label']);
  expect(screen.getByText('(00) L6')).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'ZPL' })).not.toBeInTheDocument();
});
