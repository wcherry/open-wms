import React,{useState, useEffect}  from 'react';
import { createBrowserRouter, RouterProvider} from 'react-router-dom';
import ExceptionsPage from './ExceptionsPage';
import InventoryPage from './InventoryPage';
import RolePage from './RolePage';
import { AuthUser } from './schema';
import ShipRecvPage from './ShipRecvPage';
import LoginPage from './LoginPage';
import Notification from './Notification';
import CompaniesPage from './CompaniesPage';
import LandingPage from './LandingPage';

function App() {
  const [user, setAuthUser] = useState<AuthUser|null>(null)
  const [notification, setNotification] = useState('');

  const applyNotification = (s : string) =>{
    setNotification(s);
  }

  useEffect(()=> {
    if(!user) {
      let token = localStorage.getItem('user');
      if(token){
        let authUser : AuthUser = JSON.parse(token);
        setAuthUser(authUser);
      }
    }
  },[user]);

  const router = createBrowserRouter([
    {
      path: '/',
      element: <LandingPage user={user}/>,
    },
    {
      path: '/exceptions',
      element: <ExceptionsPage setNotification={applyNotification}/>,
    },
    {
      path: '/inventory',
      element: <InventoryPage setNotification={applyNotification}/>,
    },
    {
      path: '/shipRecv',
      element: <ShipRecvPage setNotification={applyNotification}/>,
    },
    {
      path: '/role/:id',
      element: <RolePage />,
    },
    {
      path: '/logout',
      element: <LoginPage setUser={setAuthUser} logout={true} setNotification={applyNotification}/>,
    },
    {
      path: '/login',
      element: <LoginPage setUser={setAuthUser} setNotification={applyNotification}/>,
    },
    {
      path: '/companies',
      element: <CompaniesPage setNotification={applyNotification}/>,
    }
  ]);

  return (<div>
    <Notification message={notification} />
    <RouterProvider router={router} /> 
  </div>);
}

export default App;
