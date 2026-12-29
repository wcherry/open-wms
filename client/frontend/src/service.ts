let unauthorizedHandler: (() => void) | null = null;

/**
 * What to do when the server says the caller isn't logged in (an expired or refused token).
 * AuthProvider sets this to end the session, so the route guards send the user to the login
 * page. Returns a function that removes the handler.
 */
export function setUnauthorizedHandler(handler: () => void): () => void {
  unauthorizedHandler = handler;
  return () => {
    if (unauthorizedHandler === handler) unauthorizedHandler = null;
  };
}

/** The session is over: forget it, so nothing keeps calling the API with a dead token. */
function notLoggedIn() {
  if (unauthorizedHandler) {
    unauthorizedHandler();
    return;
  }
  localStorage.removeItem('session');
  localStorage.removeItem('user');
  if (!window.location.pathname.startsWith('/login')) window.location.href = '/login';
}

/** A failed API call, with the server's `{status, message, code}` details. */
export class ApiError extends Error {
  status: number;
  code?: string;
  constructor(message: string, status: number, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

/**
 * Calls the API and returns the parsed JSON body. A JSON body is sent as JSON; a Blob (a photo)
 * is sent as is, with its own content type. Throws an ApiError carrying the server's message
 * when the call fails, so callers can show it.
 */
export async function api<T = any>(method: string, url: string, body?: unknown, headers: Record<string, string> = {}): Promise<T> {
  const init: RequestInit = { method, headers: { ...headers } };
  if (body instanceof Blob) {
    init.body = body;
    (init.headers as Record<string, string>)['Content-Type'] = body.type || 'application/octet-stream';
  } else if (body !== undefined) {
    init.body = JSON.stringify(body);
    (init.headers as Record<string, string>)['Content-Type'] = 'application/json';
  }
  const response = await window.fetch(url, init);
  // The platform console (design.md §24.6) has its own sign-in: a 401 there isn't the end of a tenant session.
  if (response.status === 401 && !url.startsWith('/api/platform/')) notLoggedIn();
  const text = await response.text();
  let data: any = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (!response.ok) {
    throw new ApiError(data?.message ?? response.statusText ?? `Request failed (${response.status})`, response.status, data?.code);
  }
  return data as T;
}

/** The message to show for an error from `api`. */
export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}
