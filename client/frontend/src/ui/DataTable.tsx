import React from 'react';
import {
  Box, Button, Checkbox, Paper, Skeleton, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TablePagination, TableRow,
  TableSortLabel, Typography,
} from '@mui/material';
import DownloadIcon from '@mui/icons-material/Download';
import { EmptyState } from './EmptyState';
import { ErrorAlert } from './ErrorAlert';

export type RowKey = string | number;

export interface Column<T> {
  id: string;
  /** Sentence case: "Ship by". */
  header: string;
  /** The unit, shown once in the header: "Qty" + "ea" → "Qty (ea)". */
  unit?: string;
  /** Numbers are right-aligned with tabular figures. */
  numeric?: boolean;
  align?: 'left' | 'right' | 'center';
  /** What the cell shows; by default the row's value at `id`. */
  cell?: (row: T) => React.ReactNode;
  /** The value to sort by; by default the row's value at `id`. */
  sortValue?: (row: T) => string | number | null | undefined;
  sortable?: boolean;
  width?: number | string;
  hide?: boolean;
}

export interface DataTableProps<T> {
  /** What the table lists, for screen readers: "Waves". */
  label: string;
  columns: Column<T>[];
  /** The rows; undefined while the first load runs. */
  rows: T[] | undefined;
  rowKey: (row: T) => RowKey;
  /** A first load: placeholder rows. A refetch keeps the rows and shows nothing extra. */
  loading?: boolean;
  /** A failed load, shown above the table with Retry. */
  error?: unknown;
  onRetry?: () => void;
  /** What to say with no rows: what's missing, why, what to do. */
  empty: string | { title: string; children?: React.ReactNode; action?: React.ReactNode };
  /** Opens a row: on click, and on Enter when the row has focus. */
  onRowClick?: (row: T) => void;
  /** The row's name, for its checkbox and actions: "wave W-12". */
  rowLabel?: (row: T) => string;
  /** Trailing actions: icon buttons with tooltips and labels, or a menu. */
  actions?: (row: T) => React.ReactNode;
  /** Rows the user can pick, with what to do with the picked ones. */
  selection?: {
    selected: ReadonlySet<RowKey>;
    onChange: (selected: Set<RowKey>) => void;
    isSelectable?: (row: T) => boolean;
    /** The bulk actions shown while rows are picked: "Release 3 waves". */
    bulkActions?: React.ReactNode;
  };
  defaultSort?: { id: string; direction: 'asc' | 'desc' };
  /** Page the rows here, this many to a page (for a list the server sends whole). */
  pageSize?: number;
  /** A list the server pages: a "Load more" button while there's more. */
  loadMore?: { hasMore: boolean; onLoadMore: () => void; loading?: boolean };
  /** A route that answers CSV (`format=csv`), with the same filters as on screen. */
  csvHref?: string;
  /** The tallest the table grows before it scrolls, with its header kept in view. */
  maxHeight?: number | string;
  /** Highlight rows: "danger" for a late load, "warning" for a short one. */
  rowTone?: (row: T) => 'warning' | 'danger' | undefined;
  /** The row the rest of the screen is showing (the open carton): marked as selected and `aria-current`. */
  isCurrent?: (row: T) => boolean;
}

function valueAt(row: unknown, id: string): unknown {
  return (row as Record<string, unknown>)[id];
}

function compare(a: unknown, b: unknown): number {
  // Unknown values go last whichever way the column sorts.
  if (a === null || a === undefined || a === '') return b === null || b === undefined || b === '' ? 0 : 1;
  if (b === null || b === undefined || b === '') return -1;
  if (typeof a === 'number' && typeof b === 'number') return a - b;
  return String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: 'base' });
}

/**
 * The table for every list (ui-ux-standards.md §6): numbers right-aligned with their unit in the
 * header, placeholder rows on the first load, an EmptyState with no rows, an ErrorAlert with Retry
 * on failure, rows that open on click and on Enter, sorting, selection with bulk actions, paging,
 * and Download CSV. Keep very special grids (the dock schedule, a floor map's legend) as they are.
 */
export function DataTable<T>({
  label, columns, rows, rowKey, loading, error, onRetry, empty, onRowClick, rowLabel, actions, selection, defaultSort,
  pageSize, loadMore, csvHref, maxHeight, rowTone, isCurrent,
}: DataTableProps<T>) {
  const [sort, setSort] = React.useState(defaultSort);
  const [page, setPage] = React.useState(0);
  const shown = columns.filter((c) => !c.hide);

  const sorted = React.useMemo(() => {
    if (!rows || !sort) return rows;
    const col = columns.find((c) => c.id === sort.id);
    if (!col) return rows;
    const get = col.sortValue ?? ((r: T) => valueAt(r, col.id) as string | number | null | undefined);
    const out = [...rows].sort((a, b) => {
      const va = get(a), vb = get(b);
      const missing = (v: unknown) => v === null || v === undefined || v === '';
      if (missing(va) || missing(vb)) return compare(va, vb);
      return sort.direction === 'asc' ? compare(va, vb) : compare(vb, va);
    });
    return out;
  }, [rows, sort, columns]);

  React.useEffect(() => { setPage(0); }, [rows?.length, sort]);
  const visible = sorted && pageSize ? sorted.slice(page * pageSize, (page + 1) * pageSize) : sorted;

  const selectable = selection ? (sorted ?? []).filter((r) => selection.isSelectable?.(r) ?? true) : [];
  const allPicked = selectable.length > 0 && selectable.every((r) => selection!.selected.has(rowKey(r)));
  const somePicked = selectable.some((r) => selection!.selected.has(rowKey(r)));
  const toggle = (r: T) => {
    const next = new Set(selection!.selected);
    const k = rowKey(r);
    if (next.has(k)) next.delete(k); else next.add(k);
    selection!.onChange(next);
  };

  const colSpan = shown.length + (selection ? 1 : 0) + (actions ? 1 : 0);
  const firstLoad = loading && !rows;
  const emptyProps = typeof empty === 'string' ? { title: empty } : empty;
  const headerFor = (c: Column<T>) => (c.unit ? `${c.header} (${c.unit})` : c.header);
  const alignOf = (c: Column<T>) => c.align ?? (c.numeric ? 'right' : 'left');

  return (
    <Stack spacing={1}>
      <ErrorAlert error={error} onRetry={onRetry} />
      {(csvHref || (selection && selection.selected.size > 0 && selection.bulkActions)) && (
        <Stack direction="row" spacing={1} sx={{ alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
          {selection && selection.selected.size > 0 && (
            <>
              <Typography variant="body2" sx={{ fontWeight: 600 }}>{selection.selected.size} selected</Typography>
              {selection.bulkActions}
            </>
          )}
          <Box sx={{ flex: 1 }} />
          {csvHref && <Button size="small" startIcon={<DownloadIcon />} href={csvHref} download>Download CSV</Button>}
        </Stack>
      )}
      <TableContainer component={Paper} variant="outlined" sx={{ maxHeight }}>
        <Table stickyHeader aria-label={label} aria-busy={firstLoad || undefined}>
          <TableHead>
            <TableRow>
              {selection && (
                <TableCell padding="checkbox">
                  <Checkbox
                    checked={allPicked}
                    indeterminate={somePicked && !allPicked}
                    disabled={selectable.length === 0}
                    onChange={(e) => selection.onChange(new Set(e.target.checked ? selectable.map(rowKey) : []))}
                    slotProps={{ input: { 'aria-label': `Select all ${label.toLowerCase()}` } }}
                  />
                </TableCell>
              )}
              {shown.map((c) => (
                <TableCell key={c.id} align={alignOf(c)} sx={{ width: c.width }} sortDirection={sort?.id === c.id ? sort.direction : false}>
                  {c.sortable ? (
                    <TableSortLabel
                      active={sort?.id === c.id}
                      direction={sort?.id === c.id ? sort.direction : 'asc'}
                      onClick={() => setSort(sort?.id === c.id ? { id: c.id, direction: sort.direction === 'asc' ? 'desc' : 'asc' } : { id: c.id, direction: 'asc' })}
                    >
                      {headerFor(c)}
                    </TableSortLabel>
                  ) : headerFor(c)}
                </TableCell>
              ))}
              {actions && <TableCell align="right"><Box component="span" sx={visuallyHidden}>Actions</Box></TableCell>}
            </TableRow>
          </TableHead>
          <TableBody>
            {firstLoad && Array.from({ length: 3 }, (_, i) => (
              <TableRow key={`loading-${i}`}>
                <TableCell colSpan={colSpan}><Skeleton variant="text" aria-hidden /></TableCell>
              </TableRow>
            ))}
            {!firstLoad && visible?.length === 0 && (
              <TableRow>
                <TableCell colSpan={colSpan} sx={{ borderBottom: 0 }}><EmptyState compact {...emptyProps} /></TableCell>
              </TableRow>
            )}
            {!firstLoad && visible?.map((row) => {
              const k = rowKey(row);
              const tone = rowTone?.(row);
              const picked = selection?.selected.has(k) ?? false;
              const current = isCurrent?.(row) ?? false;
              return (
                <TableRow
                  key={k}
                  hover
                  selected={picked || current}
                  aria-current={current || undefined}
                  tabIndex={onRowClick ? 0 : undefined}
                  onClick={onRowClick ? () => onRowClick(row) : undefined}
                  onKeyDown={onRowClick ? (e) => { if (e.key === 'Enter' && e.target === e.currentTarget) onRowClick(row); } : undefined}
                  sx={[
                    onRowClick ? { cursor: 'pointer' } : {},
                    tone ? { '& > td, & > th': { bgcolor: (t) => t.app?.tokens.status[tone].soft } } : {},
                  ]}
                >
                  {selection && (
                    <TableCell padding="checkbox" onClick={(e) => e.stopPropagation()}>
                      <Checkbox
                        checked={picked}
                        disabled={!(selection.isSelectable?.(row) ?? true)}
                        onChange={() => toggle(row)}
                        slotProps={{ input: { 'aria-label': `Select ${rowLabel?.(row) ?? String(k)}` } }}
                      />
                    </TableCell>
                  )}
                  {shown.map((c, i) => (
                    <TableCell
                      key={c.id}
                      align={alignOf(c)}
                      component={i === 0 ? 'th' : 'td'}
                      scope={i === 0 ? 'row' : undefined}
                      sx={c.numeric ? { fontVariantNumeric: 'tabular-nums' } : undefined}
                    >
                      {c.cell ? c.cell(row) : (valueAt(row, c.id) as React.ReactNode) ?? '—'}
                    </TableCell>
                  ))}
                  {actions && (
                    <TableCell align="right" onClick={(e) => e.stopPropagation()} sx={{ whiteSpace: 'nowrap' }}>{actions(row)}</TableCell>
                  )}
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      </TableContainer>
      {pageSize && sorted && sorted.length > pageSize && (
        <TablePagination
          component="div"
          count={sorted.length}
          page={page}
          rowsPerPage={pageSize}
          rowsPerPageOptions={[pageSize]}
          onPageChange={(_, p) => setPage(p)}
        />
      )}
      {loadMore?.hasMore && (
        <Box sx={{ textAlign: 'center' }}>
          <Button onClick={loadMore.onLoadMore} disabled={loadMore.loading}>{loadMore.loading ? 'Loading…' : 'Load more'}</Button>
        </Box>
      )}
    </Stack>
  );
}

/** Read by screen readers, not shown. */
const visuallyHidden = {
  border: 0, clip: 'rect(0 0 0 0)', height: 1, margin: -1, overflow: 'hidden', padding: 0, position: 'absolute', whiteSpace: 'nowrap', width: 1,
} as const;

export default DataTable;
