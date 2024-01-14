import { Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow } from '@material-ui/core';
import React from 'react';

type BasicTableHeader = {
    id: string;
    label: string;
    minWidth?: number;
    align?: 'right';
    format?: (value: number) => string;
}

interface BasicTableAction {
  icon: any;
  hint?: string;
  onClick: (rowId: string) => void;
}
interface BasicTableProps {
    headers : BasicTableHeader[];
    rows : any[];
    rowId? : string;
    onRowClick?: (row: any) => void;
    loading?: boolean;
    refreshData?: () => void;
    style?: React.CSSProperties;
    actions?: BasicTableAction[];
}

const BasicTable: React.FC<BasicTableProps> = ({headers, rows, rowId, onRowClick, loading, refreshData, style, actions}) => {
  const aRowId = rowId || "id";
    return (
        <TableContainer component={Paper} style={{height: "75vh", ...style}}>
          <Table style={{ minWidth: "80%" }}>
            <TableHead>
              <TableRow>
                {headers.map((header) => 
                <TableCell key={header.id}>{header.label}</TableCell>
                )}
                {actions && actions.length > 0 && <TableCell>&nbsp;</TableCell>}
              </TableRow>
            </TableHead>
            <TableBody>
            {rows.length === 0 && loading === false ? 
              (<TableRow key={-1} onClick={refreshData} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row" colSpan={headers.length} style={{ textAlign: 'center' }}>No data found. Click to refresh.</TableCell>
                </TableRow>)
                :
              rows.map((it, rowNum) => (
                <TableRow role="checkbox" tabIndex={-1} key={it[aRowId]} style={{ cursor: 'pointer' }} onClick={() => onRowClick && onRowClick(it)}>
                    {headers.map((header) =>
                      <TableCell key={`${header.id}-${it[aRowId]}`} component={rowNum==1? "th": "td"} scope={rowNum==1 ? "row" : ""}>{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>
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
