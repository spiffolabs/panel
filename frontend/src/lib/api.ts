import type {
  ActionResponse,
  AuditResponse,
  AuthResponse,
  Backup,
  BackupSettingsPayload,
  BackupSettingsResponse,
  BackupsResponse,
  ConfigResponse,
  ConfigUpdatePayload,
  ConfigUpdateResponse,
  ConfigValidateResponse,
  ConsoleResponse,
  CreateBackupPayload,
  CreateServer,
  Dashboard,
  GlobalEventEnvelope,
  Health,
  HistoryPoint,
  LogLevel,
  LogSource,
  LogsResponse,
  Metrics,
  ModAddResponse,
  ModRefreshResponse,
  ModRemoveResponse,
  ModsResponse,
  Player,
  PlayerActionPayload,
  PlayerActionResponse,
  PlayersResponse,
  RawConfigResponse,
  RestoreStatusResponse,
  Server,
  ServerAction,
  ServerDetail,
  Settings,
  SetupPayload,
  SetupStatus,
  SystemInfo,
  UpdateServer,
  UpdateSettingsPayload,
  User,
  WorkshopItem,
  WorkshopSearchResponse,
} from '@/types/api';
import { getToken } from '@/lib/session';
import { i18n } from '@/i18n';

const t = i18n.global.t;

const API_BASE = (import.meta.env.VITE_API_BASE || '/api/v1').replace(/\/$/, '');

type QueryValue = string | number | boolean | null | undefined;

function queryString(params?: Record<string, QueryValue>): string {
  if (!params) return '';
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== '') search.set(key, String(value));
  }
  const result = search.toString();
  return result ? `?${result}` : '';
}

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: unknown;
  readonly retryAfter: number | null;

  constructor(
    message: string,
    options: { status?: number; code?: string; details?: unknown; retryAfter?: number | null } = {},
  ) {
    super(message);
    this.name = 'ApiError';
    this.status = options.status ?? 0;
    this.code = options.code ?? 'UNKNOWN_ERROR';
    this.details = options.details ?? null;
    this.retryAfter = options.retryAfter ?? null;
  }
}

const ERROR_CODES = new Set([
  'UNAUTHORIZED',
  'FORBIDDEN',
  'INVALID_CREDENTIALS',
  'RATE_LIMITED',
  'SETUP_COMPLETE',
  'SERVER_NOT_FOUND',
  'SERVER_RUNNING',
  'SERVER_NOT_RUNNING',
  'CONFIG_INVALID',
  'BACKUP_NOT_FOUND',
  'MOD_NOT_FOUND',
  'DOCKER_UNAVAILABLE',
  'STEAM_NOT_CONFIGURED',
  'VALIDATION_FAILED',
  'RCON_UNAVAILABLE',
  'PLAYER_NOT_FOUND',
  'ALREADY_SETUP',
  'INTERNAL_ERROR',
  'SERVER_STOPPED',
  'PORT_IN_USE',
  'NO_PORTS',
  'SLUG_TAKEN',
  'INVALID_ACTION',
  'INVALID_BACKUP',
  'BACKUP_NOT_READY',
  'BACKUP_FILE_MISSING',
  'RUNTIME_UNAVAILABLE',
  'RUNTIME_ERROR',
  'INVALID_WORKSHOP_ID',
  'SAVE_FAILED',
  'RESTORE_FAILED',
  'INVALID_NAME',
  'INVALID_PUBLIC_NAME',
  'INVALID_SLUG',
  'INVALID_CONFIG_FILE',
  'INVALID_SANDBOX',
]);

function errorCopy(code: string): string | undefined {
  if (!ERROR_CODES.has(code)) return undefined;
  return t(`errors.codes.${code}` as never);
}

function statusCopy(status: number): string {
  switch (status) {
    case 400:
      return t('errors.http.400');
    case 401:
      return t('errors.http.401');
    case 403:
      return t('errors.http.403');
    case 404:
      return t('errors.http.404');
    case 409:
      return t('errors.http.409');
    case 422:
      return t('errors.http.422');
    case 429:
      return t('errors.http.429');
    case 500:
      return t('errors.http.500');
    case 502:
      return t('errors.http.502');
    case 503:
      return t('errors.http.503');
    case 504:
      return t('errors.http.504');
    default:
      return t('errors.generic');
  }
}

function looksMachineReadable(message: string): boolean {
  return /^[A-Z0-9_]+$/.test(message.trim()) || message.trim().startsWith('{');
}

export function humanizeError(error: unknown, fallback = t('errors.generic')): string {
  if (error instanceof ApiError) {
    const copy = errorCopy(error.code);
    if (copy) {
      if (Array.isArray(error.details)) {
        const detail = error.details.find(
          (entry): entry is { message?: string } =>
            typeof entry === 'object' && entry !== null && typeof (entry as { message?: unknown }).message === 'string',
        );
        if (detail?.message) return `${copy}: ${detail.message}`;
      }
      return copy;
    }
    if (error.message && !looksMachineReadable(error.message)) return error.message;
    return fallback;
  }
  if (error instanceof Error && error.message && error.name !== 'AbortError') {
    if (error.message.includes('Failed to fetch') || error.message.includes('NetworkError')) {
      return t('errors.network');
    }
    return error.message;
  }
  return fallback;
}

export function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}

async function parseError(response: Response): Promise<ApiError> {
  let code = '';
  let message = '';
  let details: unknown = null;
  try {
    const body = (await response.json()) as { error?: { code?: string; message?: string; details?: unknown } };
    code = body.error?.code ?? '';
    message = body.error?.message ?? '';
    details = body.error?.details ?? null;
  } catch {
    /* non-JSON error body */
  }
  const retryAfterHeader = response.headers.get('Retry-After');
  const retryAfter = retryAfterHeader ? Number(retryAfterHeader) : null;
  return new ApiError(errorCopy(code) || message || statusCopy(response.status), {
    status: response.status,
    code: code || (response.status === 429 ? 'RATE_LIMITED' : 'HTTP_ERROR'),
    details,
    retryAfter: Number.isFinite(retryAfter) ? retryAfter : null,
  });
}

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';
  body?: unknown;
  query?: Record<string, QueryValue>;
  signal?: AbortSignal;
  skipAuth?: boolean;
}

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (options.body !== undefined) headers['Content-Type'] = 'application/json';
  if (!options.skipAuth && token) headers.Authorization = `Bearer ${token}`;

  let response: Response;
  try {
    response = await fetch(`${API_BASE}${path}${queryString(options.query)}`, {
      method: options.method ?? 'GET',
      headers,
      body: options.body === undefined ? undefined : JSON.stringify(options.body),
      signal: options.signal,
    });
  } catch (error) {
    if (isAbortError(error)) throw error;
    throw new ApiError(t('errors.network'), { code: 'NETWORK_ERROR' });
  }

  if (response.status === 401 && !options.skipAuth && token) {
    window.dispatchEvent(new CustomEvent('spiffo:unauthorized'));
  }

  if (!response.ok) throw await parseError(response);
  if (response.status === 204) return undefined as T;

  const contentType = response.headers.get('Content-Type') ?? '';
  if (contentType.includes('application/json')) return (await response.json()) as T;
  return (await response.text()) as unknown as T;
}

function serverPath(id: string, suffix = ''): string {
  return `/servers/${encodeURIComponent(id)}${suffix}`;
}

export const api = {
  /* health & auth */
  health: (signal?: AbortSignal) =>
    request<Health>('/health', { skipAuth: true, signal }),
  setupStatus: (signal?: AbortSignal) =>
    request<SetupStatus>('/auth/setup-status', { skipAuth: true, signal }),
  setup: (payload: SetupPayload) =>
    request<AuthResponse>('/auth/setup', { method: 'POST', body: payload, skipAuth: true }),
  login: (username: string, password: string) =>
    request<AuthResponse>('/auth/login', {
      method: 'POST',
      body: { username, password },
      skipAuth: true,
    }),
  me: (signal?: AbortSignal) => request<{ user: User }>('/auth/me', { signal }),
  logout: () => request<{ ok: boolean }>('/auth/logout', { method: 'POST' }),

  /* servers */
  servers: (signal?: AbortSignal) => request<{ items: Server[] }>('/servers', { signal }),
  createServer: (payload: CreateServer) =>
    request<Server>('/servers', { method: 'POST', body: payload }),
  server: (id: string, signal?: AbortSignal) =>
    request<ServerDetail>(serverPath(id), { signal }),
  updateServer: (id: string, payload: UpdateServer) =>
    request<Server>(serverPath(id), { method: 'PATCH', body: payload }),
  deleteServer: (id: string, force = false) =>
    request<{ ok: boolean }>(serverPath(id), {
      method: 'DELETE',
      query: force ? { force: 'true' } : undefined,
    }),
  serverAction: (id: string, action: ServerAction) =>
    request<ActionResponse>(serverPath(id, '/actions'), { method: 'POST', body: { action } }),
  metrics: (id: string, signal?: AbortSignal) =>
    request<Metrics>(serverPath(id, '/metrics'), { signal }),
  history: (id: string, range: '1h' | '24h' = '24h', signal?: AbortSignal) =>
    request<{ points: HistoryPoint[] }>(serverPath(id, '/history'), {
      query: { range },
      signal,
    }),

  /* logs */
  logs: (
    id: string,
    params: {
      limit?: number;
      before?: string;
      levels?: LogLevel[];
      search?: string;
      sources?: LogSource[];
    } = {},
    signal?: AbortSignal,
  ) =>
    request<LogsResponse>(serverPath(id, '/logs'), {
      query: {
        limit: params.limit ?? 200,
        before: params.before,
        level: params.levels?.length ? params.levels.join(',') : undefined,
        sources: params.sources?.length ? params.sources.join(',') : undefined,
        search: params.search,
      },
      signal,
    }),
  clearLogs: (id: string) => request<{ ok: boolean }>(serverPath(id, '/logs'), { method: 'DELETE' }),
  console: (id: string, command: string) =>
    request<ConsoleResponse>(serverPath(id, '/console'), {
      method: 'POST',
      body: { command },
    }),

  /* players */
  players: (
    id: string,
    params: {
      search?: string;
      online?: boolean;
      page?: number;
      perPage?: number;
      sort?: 'name' | 'lastSeen';
    } = {},
    signal?: AbortSignal,
  ) =>
    request<PlayersResponse>(serverPath(id, '/players'), {
      query: {
        search: params.search,
        online: params.online ? 'true' : undefined,
        page: params.page,
        perPage: params.perPage,
        sort: params.sort,
      },
      signal,
    }),
  player: (id: string, steamId: string, signal?: AbortSignal) =>
    request<Player>(serverPath(id, `/players/${encodeURIComponent(steamId)}`), { signal }),
  playerAction: (id: string, steamId: string, payload: PlayerActionPayload) =>
    request<PlayerActionResponse>(
      serverPath(id, `/players/${encodeURIComponent(steamId)}/action`),
      { method: 'POST', body: payload },
    ),
  broadcast: (id: string, message: string) =>
    request<{ ok: boolean; message: string }>(serverPath(id, '/broadcast'), {
      method: 'POST',
      body: { message },
    }),

  /* mods */
  mods: (id: string, signal?: AbortSignal) =>
    request<ModsResponse>(serverPath(id, '/mods'), { signal }),
  addMods: (id: string, workshopIds: string[]) =>
    request<ModAddResponse>(serverPath(id, '/mods'), { method: 'POST', body: { workshopIds } }),
  setModEnabled: (id: string, workshopId: string, enabled: boolean) =>
    request<ModRemoveResponse>(serverPath(id, `/mods/${encodeURIComponent(workshopId)}`), {
      method: 'PATCH',
      body: { enabled },
    }),
  removeMod: (id: string, workshopId: string) =>
    request<ModRemoveResponse>(serverPath(id, `/mods/${encodeURIComponent(workshopId)}`), {
      method: 'DELETE',
    }),
  reorderMods: (id: string, workshopIds: string[]) =>
    request<ModRemoveResponse>(serverPath(id, '/mods'), { method: 'PUT', body: { workshopIds } }),
  refreshMods: (id: string) =>
    request<ModRefreshResponse>(serverPath(id, '/mods/refresh'), { method: 'POST' }),
  searchWorkshop: (q: string, page = 1, signal?: AbortSignal) =>
    request<WorkshopSearchResponse>('/steam/workshop/search', {
      query: { q, page },
      signal,
    }),
  workshopItem: (workshopId: string, signal?: AbortSignal) =>
    request<WorkshopItem>(`/steam/workshop/${encodeURIComponent(workshopId)}`, { signal }),

  /* configuration */
  config: (id: string, signal?: AbortSignal) =>
    request<ConfigResponse>(serverPath(id, '/config'), { signal }),
  saveConfig: (id: string, payload: ConfigUpdatePayload) =>
    request<ConfigUpdateResponse>(serverPath(id, '/config'), { method: 'PUT', body: payload }),
  validateConfig: (id: string, payload: { ini?: object; sandbox?: object }) =>
    request<ConfigValidateResponse>(serverPath(id, '/config/validate'), {
      method: 'POST',
      body: payload,
    }),
  rawConfig: (id: string, file: 'ini' | 'sandbox', signal?: AbortSignal) =>
    request<RawConfigResponse>(serverPath(id, '/config/raw'), { query: { file }, signal }),
  saveRawConfig: (id: string, file: 'ini' | 'sandbox', content: string) =>
    request<{ ok: boolean; restartRequired: boolean }>(serverPath(id, '/config/raw'), {
      method: 'PUT',
      body: { file, content },
    }),

  /* backups */
  backups: (id: string, signal?: AbortSignal) =>
    request<BackupsResponse>(serverPath(id, '/backups'), { signal }),
  createBackup: (id: string, payload: CreateBackupPayload) =>
    request<{ backup: Backup }>(serverPath(id, '/backups'), { method: 'POST', body: payload }),
  updateBackupSettings: (id: string, payload: BackupSettingsPayload) =>
    request<BackupSettingsResponse>(serverPath(id, '/backups/settings'), {
      method: 'PUT',
      body: payload,
    }),
  restoreBackup: (backupId: string, createSafetyBackup = true) =>
    request<{ ok: boolean; message: string }>(`/backups/${encodeURIComponent(backupId)}/restore`, {
      method: 'POST',
      body: { createSafetyBackup },
    }),
  restoreStatus: (id: string) =>
    request<RestoreStatusResponse>(serverPath(id, '/restore/status')),
  deleteBackup: (backupId: string) =>
    request<{ ok: boolean }>(`/backups/${encodeURIComponent(backupId)}`, { method: 'DELETE' }),

  /* dashboard / system / settings / audit */
  dashboard: (signal?: AbortSignal) => request<Dashboard>('/dashboard', { signal }),
  system: (signal?: AbortSignal) => request<SystemInfo>('/system', { signal }),
  settings: (signal?: AbortSignal) => request<Settings>('/settings', { signal }),
  updateSettings: (payload: UpdateSettingsPayload) =>
    request<Settings>('/settings', { method: 'PUT', body: payload }),
  audit: (page = 1, perPage = 25, signal?: AbortSignal) =>
    request<AuditResponse>('/audit', { query: { page, perPage }, signal }),
};

/* ------------------------------------------------------------------ */
/* SSE + downloads                                                     */
/* ------------------------------------------------------------------ */

export async function streamUrl(path: string): Promise<string> {
  const { ticket } = await request<{ ticket: string; expiresIn: number }>('/auth/sse-ticket', {
    method: 'POST',
  });
  const separator = path.includes('?') ? '&' : '?';
  return ticket ? `${API_BASE}${path}${separator}ticket=${encodeURIComponent(ticket)}` : `${API_BASE}${path}`;
}

export function logsStreamUrl(serverId: string): Promise<string> {
  return streamUrl(serverPath(serverId, '/logs/stream'));
}

export function eventsStreamUrl(): Promise<string> {
  return streamUrl('/events');
}

export async function downloadBackup(backup: Pick<Backup, 'id' | 'fileName'>): Promise<void> {
  const token = getToken();
  const headers: Record<string, string> = {};
  if (token) headers.Authorization = `Bearer ${token}`;

  let response: Response;
  try {
    response = await fetch(`${API_BASE}/backups/${encodeURIComponent(backup.id)}/download`, {
      headers,
    });
  } catch {
    throw new ApiError(t('errors.downloadNetwork'), { code: 'NETWORK_ERROR' });
  }
  if (response.status === 401 && token) {
    window.dispatchEvent(new CustomEvent('spiffo:unauthorized'));
  }
  if (!response.ok) throw await parseError(response);
  const blob = await response.blob();
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = backup.fileName || 'spiffo-backup.tar.zst';
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 2000);
}

export { API_BASE };