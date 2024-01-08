import { Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow } from '@material-ui/core';
import React from 'react';

type BasicTableHeader = {
    id: string;
    label: string;
    minWidth?: number;
    align?: 'right';
    format?: (value: number) => string;
}

interface BasicTableProps {
    headers : BasicTableHeader[];
    rows : any[];
    rowId? : string;
    onRowClick?: (row: any) => void;
}

const BasicTable: React.FC<BasicTableProps> = ({headers, rows, rowId, onRowClick}) => {
  const aRowId = rowId || "id";
    return (
        <TableContainer component={Paper} style={{height: "82%"}}>
          <Table style={{ minWidth: "80%" }}>
            <TableHead>
              <TableRow>
                {headers.map((header) => 
                <TableCell key={header.id}>{header.label}</TableCell>
                )}
              </TableRow>
            </TableHead>
            <TableBody>
              {rows.map((it, rowNum) => (
                <TableRow role="checkbox" tabIndex={-1} key={it[aRowId]} style={{ cursor: 'pointer' }} onClick={(e) => onRowClick && onRowClick(e)}>
                    {headers.map((header) =>
                        <TableCell key={`${header.id}-${it[aRowId]}`} component={rowNum==1? "th": "td"} scope={rowNum==1 ? "row" : ""}>{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>
                    )}
                </TableRow>
                ))}
            </TableBody>
          </Table>
        </TableContainer>
    );
};

export default BasicTable;

/*
                <TableRow>   role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEditException(it)} style={{ cursor: 'pointer' }}>
                  <TableCell component="th" scope="row">{it.id}</TableCell>
                  <TableCell>{it[]}</TableCell>
                  <TableCell>{it.message}</TableCell>
                  <TableCell>{it.timestamp?.toLocaleString()}</TableCell>
                </TableRow>





                                    {rowNum == 1 ? (<TableCell component="th" scope="row">{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>) : (<TableCell component="th" scope="row">{header.format ? header.format(it[header.id]) : it[header.id]}</TableCell>)}
                    )}

*/