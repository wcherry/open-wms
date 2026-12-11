import React from 'react';
import { Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow } from '@material-ui/core';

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
            data.map((it, rowNum) => (
              <TableRow role="checkbox" tabIndex={-1} key={it[aRowId]} style={{ cursor: 'pointer' }} onClick={() => onRowClick && onRowClick(it)}>
                  {headers.map((header) =>
                    <TableCell key={`${header.key||header.id}-${it[aRowId]}`} component={rowNum==1? "th": "td"} scope={rowNum==1 ? "row" : ""}>{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>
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
