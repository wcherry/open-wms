import React, { useEffect, useState } from 'react';
import { BaseProps } from './schema';
import { useNavigate } from "react-router-dom";
import { fetchOne } from './service';

export default function SettingsPage(props : BaseProps) {
  const [settings, setSettings] = useState<any[]>([]);
  const nav = useNavigate();
  
  const handleHelp = () => {
    console.log("Help clicked")
  }

  const getSettings = async () => {
    const settings = await fetchOne('/api/settings');
    setSettings(settings);
  };

  useEffect(()=>{getSettings()}, [])


  return (
    <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px", width: "640px"}}>
      {settings.map((it) => (<div key={it.name}><span style={{display: "inline-block", minWidth: "220px"}}>{it.name}</span><span>{it.value}</span></div>))}
    </div>
  );
}
