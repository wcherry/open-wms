import React, { useCallback, useEffect, useState } from 'react';
import { FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse } from './schema';
import NavBar from './NavBar';
import Fab from '@material-ui/core/Fab';
import { formatShortDate } from './helper';
import { useNavigate } from "react-router-dom";
import Title from './components/Title';

export default function InventoryPage(props : BaseProps) {
  const nav = useNavigate();
  
  const handleHelp = () => {
    console.log("Help clicked")
  }

  return (
      <div style={{marginTop: "24px", padding: "8px", width: "800px", backgroundColor: 'white'}}>
        <Title>Name {window.location.pathname.slice(1)}</Title>
      </div>
  );
}
