import React, { useEffect, useState } from 'react';
import axios from 'axios';
import NavBar from './NavBar';
import { BaseProps, AuthUser } from './schema';
import CreateCompanyModal from './CreateCompanyModal';
import { Button, TableContainer, TableHead, Table, TableCell, TableRow, TableBody, Paper } from '@material-ui/core';
import { useNavigate } from "react-router-dom";

export default function LandingPage({user} : {user: AuthUser|null}) {
  const location = useNavigate();
  useEffect(() => {
    if (user == null) {
      location("/login");
    }
  
  }, [user]);

  return (
    <div style={{ display: 'flex', flexDirection: 'row' }}>
    </div>
  );
}
