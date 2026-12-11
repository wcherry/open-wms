
import React, { useEffect, useState } from 'react';
import { TextField, Button, Card, CardContent, Grid, CardHeader, CardActionArea, Divider } from '@mui/material';
import { AuthUser, BaseProps } from './schema';
import { useNavigate } from 'react-router';
import { create } from './service';

interface LoginPageProps extends BaseProps {
    setUser: (authUser: AuthUser|null) => void;
    logout?: Boolean
}

export default function LoginPage(props : LoginPageProps) {
    const nav = useNavigate();
    const passwordRef = React.createRef<HTMLInputElement>();

    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');

    const handleUsernameChange = (event: React.ChangeEvent<HTMLInputElement>) => {
        setUsername(event.target.value);
    };

    const handlePasswordChange = (event: React.ChangeEvent<HTMLInputElement>) => {
        setPassword(event.target.value);
    };

    const handleLogin = async () => {
        // The server sets the login token as an HttpOnly cookie, which the browser sends with
        // every request. Keep only the user's profile; never store the token.
        const response = await create('/api/login', { username, password });
        if (!response?.user) {
            props.setNotification('Invalid username or password');
            return;
        }
        const authUser: AuthUser = response.user;
        props.setUser(authUser);
        localStorage.setItem('user', JSON.stringify(authUser));
        nav("/exceptions")
    };

    const handleLogout = async () => {
        try {
            props.setUser(null);
            localStorage.removeItem('user');
            try{
                let response = await fetch('/api/logout');
                console.log(response);
            } catch(error) {
                console.error("This error is ok:", error);
            }
            window.location.href = '/'; // Fix: Redirect to root URL
        } catch(error) {
            // Handle logout error
            console.error(error);
            props.setNotification(`An error occurred during logout. Please try again.`);
        }
    }

    useEffect(() => {
        if(props.logout){
            handleLogout();
        }
    }, [props.logout]);

    return (
        <Grid container sx={{ width: "100%", justifyContent: "center", alignItems: "center" }} style={{ 
            minHeight: '100vh', 
            backgroundImage: 'url("images/landing_background.png")',
            backgroundSize: 'cover',
            backgroundRepeat: 'no-repeat'}}>
            <Card style={{ backgroundColor: 'lightyellow' }}>
                <CardHeader title={"Login to OpenWMS"}>
                    
                </CardHeader>
                <CardContent>
                    <TextField
                        label="Username"
                        value={username}
                        onChange={handleUsernameChange}
                        onKeyDown={e => {if(e.key === 'Enter') passwordRef.current?.focus();}}
                        fullWidth
                        margin="normal"
                        slotProps={{ htmlInput: { 'data-testid': 'username' } }}
                    />
                    <TextField
                        inputRef={passwordRef}
                        label="Password"
                        type="password"
                        value={password}
                        onChange={handlePasswordChange}
                        onKeyDown={(e) => {if(e.key === 'Enter') handleLogin()}}
                        fullWidth
                        margin="normal"
                        slotProps={{ htmlInput: { 'data-testid': 'password' } }}
                    />
                    <div style={{height: '20px'}} />
                    <Button variant="contained" color="primary" onClick={handleLogin} data-test-id="submit">
                        Submit
                    </Button>
                </CardContent>
            </Card>
        </Grid>
    );
};