/**
 * Reads a load from a CSV file or an ASN (advance ship notice) export.
 *
 * The first line is a header; columns are matched by name, ignoring case, spaces and
 * underscores, so most exports work as they are:
 * - receiving: pallet (pallet, palletScanCode, sscc, lpn), sku (sku, item, itemNumber),
 *   qty (qty, quantity, units), and optionally best-by (bestBy, bestByDate, expiry,
 *   expirationDate) and lot scan code (lot, lotScanCode, batch);
 * - shipping: sku and qty. Repeated SKUs in the same unit are added together.
 * Either may have a unit column (unit, uom, unitOfMeasure), e.g. CS; empty means the base unit.
 * The SKU column may hold a GTIN instead (design.md §16.2).
 */

export type ReceiveRow = { palletScanCode: string, sku: string, qty: number, uom?: string, bestByDate?: string, lotScanCode?: string };
export type ShipRow = { sku: string, qty: number, uom?: string };
export type ParsedLoad = { type: 'RECEIVING', rows: ReceiveRow[] } | { type: 'SHIPPING', rows: ShipRow[] };

const COLUMNS: Record<string, string[]> = {
  pallet: ['pallet', 'palletscancode', 'palletcode', 'palletid', 'sscc', 'lpn'],
  sku: ['sku', 'item', 'itemnumber', 'itemcode', 'productcode'],
  qty: ['qty', 'quantity', 'units', 'itemqty', 'cases'],
  bestBy: ['bestby', 'bestbydate', 'expiry', 'expirydate', 'expirationdate', 'expires'],
  lot: ['lot', 'lotscancode', 'lotcode', 'lotnumber', 'batch'],
  uom: ['unit', 'uom', 'unitofmeasure', 'uomcode'],
};

/** Splits one CSV line, honouring double-quoted fields with "" escapes. */
export function splitCsvLine(line: string): string[] {
  const fields: string[] = [];
  let field = '';
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quoted) {
      if (c === '"' && line[i + 1] === '"') {
        field += '"';
        i++;
      } else if (c === '"') {
        quoted = false;
      } else {
        field += c;
      }
    } else if (c === '"') {
      quoted = true;
    } else if (c === ',') {
      fields.push(field.trim());
      field = '';
    } else {
      field += c;
    }
  }
  fields.push(field.trim());
  return fields;
}

const normalise = (header: string) => header.toLowerCase().replace(/[\s_\-#.]/g, '');

/** A date as YYYY-MM-DD, accepting YYYY-MM-DD and MM/DD/YYYY. */
function toIsoDate(value: string, line: number): string | undefined {
  if (!value) return undefined;
  const iso = /^(\d{4})-(\d{2})-(\d{2})/.exec(value);
  if (iso) return `${iso[1]}-${iso[2]}-${iso[3]}`;
  const us = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(value);
  if (us) return `${us[3]}-${us[1].padStart(2, '0')}-${us[2].padStart(2, '0')}`;
  throw new Error(`Line ${line}: can't read the date "${value}" (use YYYY-MM-DD)`);
}

export function parseLoadCsv(text: string, type: 'RECEIVING' | 'SHIPPING'): ParsedLoad {
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter((l) => l.length > 0);
  if (lines.length < 2) {
    throw new Error('The file needs a header line and at least one row');
  }
  const headers = splitCsvLine(lines[0]).map(normalise);
  const column = (name: string) => headers.findIndex((h) => COLUMNS[name].includes(h));
  const at = { pallet: column('pallet'), sku: column('sku'), qty: column('qty'), bestBy: column('bestBy'), lot: column('lot'), uom: column('uom') };
  const required = type === 'RECEIVING' ? ['pallet', 'sku', 'qty'] : ['sku', 'qty'];
  const missing = required.filter((name) => at[name as keyof typeof at] < 0);
  if (missing.length > 0) {
    throw new Error(`The header needs ${missing.join(', ')} columns (found: ${splitCsvLine(lines[0]).join(', ')})`);
  }

  const rows = lines.slice(1).map((line, i) => {
    const fields = splitCsvLine(line);
    const lineNumber = i + 2;
    const qty = Number(fields[at.qty]);
    if (!Number.isFinite(qty) || qty <= 0 || !Number.isInteger(qty)) {
      throw new Error(`Line ${lineNumber}: quantity must be a whole number above 0, not "${fields[at.qty] ?? ''}"`);
    }
    const sku = fields[at.sku] ?? '';
    if (!sku) throw new Error(`Line ${lineNumber}: the SKU is empty`);
    const uom = at.uom >= 0 ? (fields[at.uom] ?? '').trim().toUpperCase() || undefined : undefined;
    return { fields, lineNumber, sku, qty, uom };
  });

  if (type === 'SHIPPING') {
    const totals = new Map<string, ShipRow>();
    rows.forEach((r) => {
      const key = `${r.sku}\u0000${r.uom ?? ''}`;
      const row = totals.get(key) ?? { sku: r.sku, qty: 0, ...(r.uom ? { uom: r.uom } : {}) };
      row.qty += r.qty;
      totals.set(key, row);
    });
    return { type, rows: Array.from(totals.values()) };
  }
  return {
    type,
    rows: rows.map(({ fields, lineNumber, sku, qty, uom }) => {
      const pallet = fields[at.pallet] ?? '';
      if (!pallet) throw new Error(`Line ${lineNumber}: the pallet code is empty`);
      return {
        palletScanCode: pallet,
        sku,
        qty,
        ...(uom ? { uom } : {}),
        bestByDate: at.bestBy >= 0 ? toIsoDate(fields[at.bestBy] ?? '', lineNumber) : undefined,
        lotScanCode: at.lot >= 0 ? fields[at.lot] || undefined : undefined,
      };
    }),
  };
}
