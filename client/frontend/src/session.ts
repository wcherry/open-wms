/**
 * Keeps the web session alive (design.md §24.1). The access token cookie lasts a few minutes;
 * when a call comes back 401, the app trades its refresh cookie for a new pair at
 * `/api/auth/refresh` and sends the call again, once. If the refresh fails the 401 stands, and
 * the usual handler (service.ts) ends the session and shows the login page.
 */

/** Calls that must never trigger a refresh: signing in and out, and the refresh itself. */
const NO_REFRESH = ['/api/login', '/api/pin/login', '/api/auth/refresh', '/api/logout', '/api/sso/', '/api/invitations/', '/api/platform/'];

function pathOf(input: RequestInfo | URL): string {
  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
  try {
    return new URL(url, window.location.origin).pathname;
  } catch {
    return url;
  }
}

let refreshing: Promise<boolean> | null = null;

/** One refresh at a time: calls that fail together wait for the same one. */
export function refreshSession(fetchFn: typeof fetch): Promise<boolean> {
  if (!refreshing) {
    refreshing = fetchFn('/api/auth/refresh', { method: 'POST', credentials: 'same-origin' })
      .then((response) => response.ok)
      .catch(() => false)
      .finally(() => {
        refreshing = null;
      });
  }
  return refreshing;
}

/** Wraps `fetch` so an expired access token is refreshed and the call retried once. */
export function withTokenRefresh(original: typeof fetch): typeof fetch {
  return async (input: RequestInfo | URL, init?: RequestInit) => {
    // A Request's body can be read once: keep a copy for the retry.
    const retryInput = input instanceof Request ? input.clone() : input;
    const response = await original(input, init);
    if (response.status !== 401) return response;
    const path = pathOf(input);
    if (!path.startsWith('/api/') || NO_REFRESH.some((p) => path.startsWith(p))) return response;
    // Even when this refresh lost a race with another tab, that tab's new cookie may now be set.
    await refreshSession(original);
    return original(retryInput, init);
  };
}

/** Installs the wrapper on `window.fetch` (once, at startup). */
export function installTokenRefresh() {
  window.fetch = withTokenRefresh(window.fetch.bind(window));
}
