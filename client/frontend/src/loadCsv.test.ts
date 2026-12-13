import { describe, expect, it } from 'vitest';
import { parseLoadCsv, splitCsvLine } from './loadCsv';

describe('splitCsvLine', () => {
  it('honours quoted fields', () => {
    expect(splitCsvLine('a, "b, c", "say ""hi"""')).toEqual(['a', 'b, c', 'say "hi"']);
  });
});

describe('parseLoadCsv', () => {
  it('reads a receiving ASN with flexible headers and dates', () => {
    const csv = 'SSCC,Item Number,Quantity,Expiration Date,Batch\nP-1,1000-1000-01,40,12/31/2031,B7\nP-1,1000-1002-01,30,2031-11-02,\n';
    expect(parseLoadCsv(csv, 'RECEIVING')).toEqual({
      type: 'RECEIVING',
      rows: [
        { palletScanCode: 'P-1', sku: '1000-1000-01', qty: 40, bestByDate: '2031-12-31', lotScanCode: 'B7' },
        { palletScanCode: 'P-1', sku: '1000-1002-01', qty: 30, bestByDate: '2031-11-02', lotScanCode: undefined },
      ],
    });
  });

  it('adds up repeated SKUs for a shipping load', () => {
    expect(parseLoadCsv('sku,qty\nA,5\nB,2\nA,3', 'SHIPPING')).toEqual({ type: 'SHIPPING', rows: [{ sku: 'A', qty: 8 }, { sku: 'B', qty: 2 }] });
  });

  it('reads a unit column, keeping different units apart', () => {
    expect(parseLoadCsv('sku,qty,unit\nA,5,cs\nA,2,\nA,1,CS', 'SHIPPING')).toEqual({
      type: 'SHIPPING', rows: [{ sku: 'A', qty: 6, uom: 'CS' }, { sku: 'A', qty: 2 }],
    });
    const received = parseLoadCsv('pallet,sku,qty,uom\nP1,10036000291459,2,PL', 'RECEIVING');
    expect(received.rows[0]).toMatchObject({ palletScanCode: 'P1', sku: '10036000291459', qty: 2, uom: 'PL' });
  });

  it('explains what is wrong', () => {
    expect(() => parseLoadCsv('sku,qty\nA,5', 'RECEIVING')).toThrow('pallet');
    expect(() => parseLoadCsv('sku,qty\nA,-1', 'SHIPPING')).toThrow('Line 2: quantity');
    expect(() => parseLoadCsv('pallet,sku,qty,bestBy\nP,A,1,soon', 'RECEIVING')).toThrow("can't read the date");
    expect(() => parseLoadCsv('sku,qty', 'SHIPPING')).toThrow('at least one row');
  });
});
