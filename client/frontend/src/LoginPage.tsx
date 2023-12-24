
import React, { useEffect, useState } from 'react';
import { TextField, Button, Card, CardContent, Grid, CardHeader, CardActionArea, Divider } from '@material-ui/core';
import axios from 'axios';
import { AuthUser, BaseProps } from './schema';
import { useNavigate } from 'react-router';

interface LoginPageProps extends BaseProps {
    setUser: (authUser: AuthUser|null) => void;
    logout?: Boolean
}

const LoginPage : React.FC<LoginPageProps> = (props) => {
    const nav = useNavigate();

    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    const [error, setError] = useState<string>('');

    const handleUsernameChange = (event: React.ChangeEvent<HTMLInputElement>) => {
        setUsername(event.target.value);
    };

    const handlePasswordChange = (event: React.ChangeEvent<HTMLInputElement>) => {
        setPassword(event.target.value);
    };

    const handleLogin = () => {
        axios.post('/api/login', { username, password })
            .then((response) => {
                // Handle successful login
                console.log(response.data);
                const authUser: AuthUser = response.data; // Fix: Assign response.data to authUser
                props.setUser(authUser); // Fix: Pass authUser to setUser
                localStorage.setItem('user', JSON.stringify(authUser));
                nav("/exceptions")
            })
            .catch((error) => {
                // Handle login error
                console.error(error);
                setError(`An error occurred during login. ${error}`);
            });
    };

    const handleLogout = () => {
        axios.get('/api/logout')
            .then((response) => {
                // Handle successful logout
                console.log(response.data);
                props.setUser(null);
                window.location.href = '/'; // Fix: Redirect to root URL
            })
            .catch((error) => {
                // Handle logout error
                console.error(error);
                setError(`An error occurred during logout. ${error}`);
            });
    };

    useEffect(() => {
        if(props.logout){
            handleLogout();
        }
    }, [props.logout]);

    return (
        <Grid container justifyContent="center" alignItems="center" style={{ 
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
                        fullWidth
                        margin="normal"
                        inputProps={{ 'data-testid': 'username' }}
                    />
                    <TextField
                        label="Password"
                        type="password"
                        value={password}
                        onChange={handlePasswordChange}
                        fullWidth
                        margin="normal"
                        inputProps={{ 'data-testid': 'password' }}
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

export default LoginPage;