/**
 * The roles the suite signs in as (src/auth/rbac.rs). `admin` and `user` are demo users; the others
 * are created by global setup through the Users API, each with the run's password.
 */
import * as path from 'node:path';
import { runDir } from './env';

export const ROLES = ['admin', 'supervisor', 'receiver', 'picker', 'maintenance', 'hr', 'user'] as const;
export type Role = (typeof ROLES)[number];

/** The user each role signs in as. */
export function username(role: Role): string {
  if (role === 'admin') return 'admin';
  if (role === 'user') return 'jblack';
  return `e2e-${role}`;
}

/** The browser state (login cookie and saved session) global setup wrote for the role. */
export function storageStatePath(role: Role, tenant = 'default'): string {
  return path.join(runDir(), 'auth', `${tenant}-${role}.json`);
}

/** The role's login token and session, for the API fixture. */
export function tokenPath(role: Role, tenant = 'default'): string {
  return path.join(runDir(), 'auth', `${tenant}-${role}.token.json`);
}
