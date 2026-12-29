/**
 * Who is logged in and what they may do (design.md §15.2), and the route guards.
 *
 * The login token is an HttpOnly cookie; the browser keeps only the profile and permissions.
 * `/api/me` refreshes them when the app starts, so a role change shows at the next page load.
 */
import React from 'react';
import { Navigate, useLocation } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Typography, Box } from '@mui/material';
import { api, setUnauthorizedHandler } from './service';
import type { MeDto, Permission, User } from './api-types';

export type Session = { user: User; permissions: Permission[]; tenant: string };

const KEY = 'session';

export function loadSession(): Session | null {
  try {
    const saved = localStorage.getItem(KEY);
    if (saved) return JSON.parse(saved);
    // Older versions saved only the user, under `user`.
    const legacy = localStorage.getItem('user');
    if (legacy) {
      const parsed = JSON.parse(legacy);
      const user = parsed.user ?? parsed;
      return { user, permissions: user.role === 'admin' ? ALL_PERMISSIONS : [], tenant: 'default' };
    }
  } catch {
    /* a corrupt entry counts as logged out */
  }
  return null;
}

export function saveSession(session: Session | null) {
  if (session) {
    localStorage.setItem(KEY, JSON.stringify(session));
    localStorage.setItem('user', JSON.stringify(session.user));
  } else {
    localStorage.removeItem(KEY);
    localStorage.removeItem('user');
  }
}

/** The shortest password the server accepts (MIN_PASSWORD_LENGTH in src/auth/mod.rs). */
export const MIN_PASSWORD_LENGTH = 8;

export const ALL_PERMISSIONS: Permission[] = [
  'MANAGE_USERS', 'MANAGE_SETTINGS', 'MANAGE_INTEGRATIONS', 'MANAGE_OPERATIONS', 'RESOLVE_EXCEPTIONS',
  'MANAGE_COUNTS', 'MANAGE_MAINTENANCE', 'MANAGE_WORKFORCE', 'VIEW_FINANCIALS', 'FLOOR_WORK', 'APPROVE_ADJUSTMENTS', 'MANAGE_QUALITY',
  'BOOK_APPOINTMENTS',
];

type AuthContextValue = {
  session: Session | null;
  setSession: (s: Session | null) => void;
  can: (p: Permission) => boolean;
};

const AuthContext = React.createContext<AuthContextValue>({ session: null, setSession: () => {}, can: () => false });

export function AuthProvider({ children, initial }: { children: React.ReactNode; initial?: Session | null }) {
  const [session, setState] = React.useState<Session | null>(() => (initial !== undefined ? initial : loadSession()));
  const setSession = React.useCallback((s: Session | null) => {
    saveSession(s);
    setState(s);
  }, []);

  // A 401 from any call means the token expired or was refused (a disabled user): end the
  // session here, so the guards show the login page and nothing keeps polling with it.
  const queryClient = useQueryClient();
  React.useEffect(() => setUnauthorizedHandler(() => {
    setSession(null);
    queryClient.clear();
  }), [setSession, queryClient]);

  // Refresh the permissions from the server once per app load.
  const me = useQuery({
    queryKey: ['me'],
    queryFn: () => api<MeDto>('GET', '/api/me'),
    // Not on the login page: a saved session there may be the one that just expired.
    enabled: session !== null && initial === undefined && !isLoginPath(window.location.pathname),
    staleTime: Infinity,
    retry: false,
  });
  React.useEffect(() => {
    if (me.data) setSession({ user: me.data.user, permissions: me.data.permissions, tenant: me.data.tenant });
  }, [me.data, setSession]);

  const can = React.useCallback((p: Permission) => session?.permissions.includes(p) ?? false, [session]);
  const value = React.useMemo(() => ({ session, setSession, can }), [session, setSession, can]);
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

/** The login and logout pages, and the invitation page, which make no calls on behalf of a saved session. */
export function isLoginPath(pathname: string) {
  return pathname === '/login' || pathname === '/logout' || pathname.startsWith('/invite/') || pathname === '/platform' || pathname.startsWith('/platform/');
}

export function useAuth() {
  return React.useContext(AuthContext);
}

/** Shows the page only when logged in; otherwise goes to the login page and back afterwards. */
export function RequireAuth({ children }: { children: React.ReactNode }) {
  const { session } = useAuth();
  const location = useLocation();
  if (!session) {
    const next = encodeURIComponent(location.pathname + location.search);
    return <Navigate to={`/login?next=${next}`} replace />;
  }
  return <>{children}</>;
}

/** Shows the page only to users with one of the permissions. */
export function RequirePermission({ anyOf, children }: { anyOf: Permission[]; children: React.ReactNode }) {
  const { can } = useAuth();
  return (
    <RequireAuth>
      {anyOf.some(can) ? (
        children
      ) : (
        <Box sx={{ p: 4 }}>
          <Typography variant="h5">Not available</Typography>
          <Typography color="text.secondary">Your role doesn't include this page. Ask an admin if you need it.</Typography>
        </Box>
      )}
    </RequireAuth>
  );
}
