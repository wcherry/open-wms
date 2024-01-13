import React, { useEffect, useState, useRef } from 'react';
import { BaseProps } from './schema';
import { useNavigate } from "react-router-dom";
import { fetchOne } from './service';
import qrcode from 'qrcode-generator';

export default function SettingsPage(props : BaseProps) {
  const [settings, setSettings] = useState<any[]>([]);
  const nav = useNavigate();
  const typeNumber = 4;
  const errorCorrectionLevel = 'L';
  const qr = qrcode(typeNumber, errorCorrectionLevel);
  qr.addData('209-769-1410');
  qr.make();
  
  const handleHelp = () => {
    console.log("Help clicked")
  }

  const ref = React.useRef<HTMLDivElement>(null);

  const getSettings = async () => {
    const settings = await fetchOne('/api/settings');
    setSettings(settings);
  };

  const generateCode = async () => {
    // const typeNumber = 4;
    // const errorCorrectionLevel = 'L';
    // const qr = qrcode(typeNumber, errorCorrectionLevel);
    // qr.addData('209-769-1410');
    
//document?.getElementById('placeHolder')?.innerHTML = qr.createImgTag();
  }

  useEffect(()=>{
    getSettings()
    if (ref.current) {
      ref.current.innerHTML = qr.createImgTag(4);
    }
  }, [])


  return (
    <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px", width: "640px"}}>
      {settings.map((it) => (<div key={it.name}><span style={{display: "inline-block", minWidth: "220px"}}>{it.name}</span><span>{it.value}</span></div>))}
      <div id="placeHolder" ref={ref}></div>
    </div>
  );
}
