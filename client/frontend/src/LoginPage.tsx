import React, { useEffect, useState } from 'react';
import { TextField, Button, Card, CardContent, Grid, CardHeader, Divider, Alert, Link, Stack } from '@mui/material';
import { useNavigate, useSearchParams } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { User as AuthUser } from './api-types';
import { api } from './service';
import { useAuth } from './auth';
import type { LoginResponseDto, MeDto, SsoConfig } from './api-types';
import { useNotify } from './ui';

interface LoginPageProps {
    setUser: (authUser: AuthUser|null) => void;
    logout?: Boolean
}

const TENANT_KEY = 'tenant';

/** Only paths inside this app: never send the browser to another site after login. */
function safeNext(next: string | null): string {
    return next && next.startsWith('/') && !next.startsWith('//') ? next : '/';
}

export default function LoginPage(props : LoginPageProps) {
    const notify = useNotify();
    const nav = useNavigate();
    const [params] = useSearchParams();
    const { setSession } = useAuth();
    const queryClient = useQueryClient();
    const passwordRef = React.createRef<HTMLInputElement>();

    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    const [tenant, setTenant] = useState(() => localStorage.getItem(TENANT_KEY) ?? '');
    const [showTenant, setShowTenant] = useState(() => !!localStorage.getItem(TENANT_KEY));
    const [error, setError] = useState<string | null>(params.get('sso_error'));
    const next = safeNext(params.get('next'));

    const sso = useQuery({ queryKey: ['sso-config'], queryFn: () => api<SsoConfig>('GET', '/api/sso/config'), staleTime: Infinity });

    const finish = (session: { user: LoginResponseDto['user']; permissions: LoginResponseDto['permissions']; tenant: string }) => {
        setSession(session);
        queryClient.invalidateQueries();
        nav(next);
    };

    const handleLogin = async () => {
        setError(null);
        // The server sets the login token as an HttpOnly cookie, which the browser sends with
        // every request. Keep only the user's profile; never store the token.
        const headers: Record<string, string> = { 'Content-Type': 'application/json' };
        const code = tenant.trim().toLowerCase();
        if (code) headers['X-Tenant'] = code;
        const response = await fetch('/api/login', { method: 'POST', headers, body: JSON.stringify({ username, password }) });
        const body = await response.json().catch(() => null);
        if (!response.ok || !body?.user) {
            setError(body?.message ?? 'Invalid username or password');
            notify.error(body?.message ?? 'Invalid username or password');
            return;
        }
        if (code) localStorage.setItem(TENANT_KEY, code); else localStorage.removeItem(TENANT_KEY);
        const login = body as LoginResponseDto;
        finish({ user: login.user, permissions: login.permissions, tenant: login.tenant });
    };

    const handleSso = () => {
        const code = tenant.trim().toLowerCase();
        window.location.href = `/api/sso/login${code ? `?tenant=${encodeURIComponent(code)}` : ''}`;
    };

    const handleLogout = async () => {
        try {
            props.setUser(null);
            setSession(null);
            queryClient.clear();
            try {
                await fetch('/api/logout');
            } catch(error) {
                console.error("This error is ok:", error);
            }
            window.location.href = '/';
        } catch(error) {
            console.error(error);
            notify(`An error occurred during logout. Please try again.`);
        }
    }

    useEffect(() => {
        if(props.logout){
            handleLogout();
        }
    }, [props.logout]);

    // Back from single sign-on: the cookie is set, so read who we are.
    useEffect(() => {
        if (params.get('sso') !== '1') return;
        api<MeDto>('GET', '/api/me')
            .then((me) => finish({ user: me.user, permissions: me.permissions, tenant: me.tenant }))
            .catch(() => setError('Single sign-on didn\'t complete; try again'));
    }, []);

    return (
        <Grid container sx={{ width: "100%", justifyContent: "center", alignItems: "center" }} style={{
            minHeight: '100vh',
            backgroundImage: 'url("images/landing_background.png")',
            backgroundSize: 'cover',
            backgroundRepeat: 'no-repeat'}}>
            <Card sx={{ width: 380, maxWidth: 'calc(100vw - 32px)' }}>
                <CardHeader title={"Login to OpenWMS"} />
                <CardContent>
                    {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
                    {showTenant ? (
                        <TextField
                            label="Organization"
                            helperText="Leave empty for the main organization"
                            value={tenant}
                            onChange={(e) => setTenant(e.target.value)}
                            fullWidth
                            margin="normal"
                            slotProps={{ htmlInput: { 'data-testid': 'tenant' } }}
                        />
                    ) : (
                        <Link component="button" variant="body2" onClick={() => setShowTenant(true)}>Sign in to another organization</Link>
                    )}
                    <TextField
                        label="Username"
                        value={username}
                        onChange={(e) => setUsername(e.target.value)}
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
                        onChange={(e) => setPassword(e.target.value)}
                        onKeyDown={(e) => {if(e.key === 'Enter') handleLogin()}}
                        fullWidth
                        margin="normal"
                        slotProps={{ htmlInput: { 'data-testid': 'password' } }}
                    />
                    <Stack spacing={1} sx={{ mt: 2 }}>
                        <Button variant="contained" color="primary" onClick={handleLogin} data-test-id="submit">
                            Submit
                        </Button>
                        {sso.data?.enabled && (
                            <>
                                <Divider>or</Divider>
                                <Button variant="outlined" onClick={handleSso}>{sso.data.label ?? 'Sign in with SSO'}</Button>
                            </>
                        )}
                    </Stack>
                </CardContent>
            </Card>
        </Grid>
    );
};
