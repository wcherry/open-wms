import React from 'react';
import { Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow } from '@mui/material';

type BasicTableHeader = {
    id: string;
    key?: string;
    label: string;
    minWidth?: number|string;
    align?: 'right';
    format?: (value: any) => any;
}

interface BasicTableAction {
  icon: any;
  hint?: string;
  onClick: (rowId: string) => void;
}
interface BasicTableProps {
    headers : BasicTableHeader[];
    data : any[];
    rowId? : string;
    onRowClick?: (row: any) => void;
    loading?: boolean;
    refreshData?: () => void;
    fetchMore?: () => void;
    style?: React.CSSProperties;
    actions?: BasicTableAction[];
}

const BasicTable: React.FC<BasicTableProps> = ({headers, data, rowId, onRowClick, loading, refreshData, fetchMore, style, actions}) => {
  const aRowId = rowId || "id";

  const handleLoadMore = (event: React.UIEvent<HTMLDivElement>) => {
    if(fetchMore) {
      const div = event.target as HTMLDivElement;
      if (Math.abs(div.scrollHeight - div.clientHeight - div.scrollTop) < 1) {
         fetchMore();
      }
    }
  }

  return (
      <TableContainer component={Paper} style={{height: "70vh", ...style}} onScroll={handleLoadMore}>
        <Table style={{ minWidth: "80%"}}>
          <TableHead>
            <TableRow key="header-1">
              {headers.map((header) => 
              <TableCell key={header.key||header.id}>{header.label}</TableCell>
              )}
              {actions && actions.length > 0 && <TableCell>&nbsp;</TableCell>}
            </TableRow>
          </TableHead>
          <TableBody>
          {data.length === 0 && loading === false ? 
            (<TableRow key={-1} onClick={()=> refreshData&&refreshData()} style={{ cursor: 'pointer' }}>
              <TableCell component="th" scope="row" colSpan={headers.length} style={{ textAlign: 'center' }}>No data found. Click to refresh.</TableCell>
              </TableRow>)
              :
            data.map((it) => (
              // A clickable row opens with a click or, from the keyboard, Enter.
              <TableRow hover key={it[aRowId]} tabIndex={onRowClick ? 0 : undefined} style={onRowClick ? { cursor: 'pointer' } : undefined}
                onClick={() => onRowClick && onRowClick(it)} onKeyDown={(e) => { if (onRowClick && e.key === 'Enter') onRowClick(it); }}>
                  {headers.map((header, col) =>
                    <TableCell key={`${header.key||header.id}-${it[aRowId]}`} component={col === 0 ? "th" : "td"} scope={col === 0 ? "row" : undefined}>{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>
                  )}
                  {actions && actions?.map((action) => action.icon)}
              </TableRow>
              ))
          }
          </TableBody>
        </Table>
      </TableContainer>
  );
};

export default BasicTable;
