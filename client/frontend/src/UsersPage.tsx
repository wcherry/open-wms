import React, {useState} from 'react';
import { BaseProps } from './schema';
import { useNavigate } from "react-router-dom";
import { Button } from '@material-ui/core';
import UserRegisterModal from './UserDeviceRegisterModal';

export default function SettingsPage(props : BaseProps) {
  const [visible, setVisible] = useState(true);
  const nav = useNavigate();
  
  return (
    <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px", width: "640px"}}>
      {/* <UserRegisterModal scanCode={''} workerId={0} show={visible} onCancel={() => setVisible(false)} /> */}
      <Button variant="contained" color="primary" onClick={() => setVisible(true)}>Users</Button>
    </div>
  );
}
