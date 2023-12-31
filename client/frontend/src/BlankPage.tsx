import React, { useCallback, useEffect, useState } from 'react';
import { FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import axios, { AxiosError } from 'axios';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse } from './schema';
import NavBar from './NavBar';
import Fab from '@material-ui/core/Fab';
import { formatShortDate } from './helper';
import { useNavigate } from "react-router-dom";

export default function InventoryPage(props : BaseProps) {
  const nav = useNavigate();
  
  const handleHelp = () => {
    console.log("Help clicked")
  }

  return (
      <div style={{position: "fixed", right: "24px", top: "24px"}}>
        <Fab color="primary" aria-label="help" onClick={handleHelp}>
          <h1>?</h1>
        </Fab>
      </div>
  );
}
