import React, { useEffect } from 'react';
import { AuthUser } from './schema';
import { useNavigate } from "react-router-dom";

export default function LandingPage({user} : {user: AuthUser|null}) {
  const nav = useNavigate();
  useEffect(() => {
    if (user == null) {
      nav("/login");
    }
  
  }, [user]);

  return (
    <div style={{ display: 'flex', flexDirection: 'row' }}>
    </div>
  );
}
