export async function fetchAll(url: string, queryParams?: any, defaultResponse: any = []){
    return fetchOne(url, queryParams, defaultResponse);
}

export async function fetchOne(url: string, queryParams?: any, defaultResponse: any = {}){
  try{
    if(queryParams){
      const query = Object.keys(queryParams).map(key => key + '=' + queryParams[key]).join('&');
      url = `${url}?${query}`;
    }
    const response = await window.fetch(url)
    if(handleErrors(response)){
      return await response.json()
    }
  } catch (error) {
    console.log("REPSONSE ERROR: ", error);
  }
  return defaultResponse;
}

export async function create(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  });
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function update(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'PUT',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function patch(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'PATCH',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function remove(url: string) {
  const response = await window.fetch(url, {
    method: 'DELETE',
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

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

function handleErrors(response: any) : boolean{
    if(response.status === 401) {
        console.log("Not Logged in error: ", response.statusText);
        notLoggedIn();
    } else if (response.status === 403) {
      console.log("Not allowed: ", response.statusText);
    } else if (response.status === 429) {
      console.log("Too many attempts: ", response.statusText);
    } else if (response.status === 500 || response.status === 404) {
      console.log("Server Error ", response.statusText);
    } else if (response.status === 400) {
      console.log("Bad Request ", response.statusText);
    } else {
        return true
    }
    return false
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
export async function api<T = any>(method: string, url: string, body?: unknown): Promise<T> {
  const init: RequestInit = { method, headers: {} };
  if (body instanceof Blob) {
    init.body = body;
    (init.headers as Record<string, string>)['Content-Type'] = body.type || 'application/octet-stream';
  } else if (body !== undefined) {
    init.body = JSON.stringify(body);
    (init.headers as Record<string, string>)['Content-Type'] = 'application/json';
  }
  const response = await window.fetch(url, init);
  if (response.status === 401) notLoggedIn();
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
