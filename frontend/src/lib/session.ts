const TOKEN_KEY = 'spiffo.token';
const SERVER_KEY = 'spiffo.server';

export function getToken(): string | null {
  try {
    return localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

export function setToken(token: string | null): void {
  try {
    if (token) localStorage.setItem(TOKEN_KEY, token);
    else localStorage.removeItem(TOKEN_KEY);
  } catch {
    /* storage may be unavailable in private modes */
  }
}

export function getStoredServerId(): string | null {
  try {
    return localStorage.getItem(SERVER_KEY);
  } catch {
    return null;
  }
}

export function setStoredServerId(id: string | null): void {
  try {
    if (id) localStorage.setItem(SERVER_KEY, id);
    else localStorage.removeItem(SERVER_KEY);
  } catch {
    /* ignore */
  }
}

export function isMockMode(): boolean {
  return import.meta.env.DEV && import.meta.env.VITE_MOCK === '1';
}