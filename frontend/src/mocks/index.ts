import type {
  ActionResponse,
  Alert,
  AuditEvent,
  Backup,
  Compression,
  ConfigField,
  ConfigFile,
  ConfigValue,
  CreateServer,
  Dashboard,
  HealthCheck,
  LogLevel,
  LogLine,
  LogSource,
  Mod,
  Player,
  PlayerAction,
  RestoreJob,
  Server,
  ServerAction,
  Settings,
  SystemInfo,
  UpdateServer,
  User,
  WorkshopItem,
} from '@/types/api';
import {
  SERVER_FORT,
  SERVER_RIVERSIDE,
  buildConfig,
  daysAgo,
  hoursAgo,
  iso,
  logTemplates,
  makeHealth,
  makeHistory,
  makeStats,
  minsAgo,
  mulberry32,
  nowIso,
  refreshConfigRaw,
  seedAlerts,
  seedAudit,
  seedBackups,
  seedFortMods,
  seedFortPlayers,
  seedLogs,
  seedMods,
  seedPlayers,
  seedServers,
  seedSettings,
  workshopCatalog,
} from './fixtures';

type ConfigPair = { ini: ConfigFile; sandbox: ConfigFile };

interface MockState {
  servers: Server[];
  players: Record<string, Player[]>;
  mods: Record<string, Mod[]>;
  configs: Record<string, ConfigPair>;
  logs: Record<string, LogLine[]>;
  backups: Backup[];
  restoreJobs: Record<string, RestoreJob>;
  audit: AuditEvent[];
  settings: Settings;
  steamConfigured: boolean;
  restartRequired: Record<string, boolean>;
  setupComplete: boolean;
  nextLogId: number;
  nextAuditId: number;
  nextBackupId: number;
  startedAt: string;
  failedLogins: number;
}

const MOCK_TOKEN = 'mock.jwt.eyJzdWIiOiJhZG1pbiJ9';

const adminUser: User = {
  id: '0d1e2f3a-4b5c-4d6e-8f90-123456789abc',
  username: 'admin',
  role: 'admin',
  createdAt: daysAgo(21),
};

function newState(): MockState {
  let forceSetup = false;
  let noServers = false;
  try {
    forceSetup = localStorage.getItem('spiffo:mock:force-setup') === '1';
    noServers = localStorage.getItem('spiffo:mock:no-servers') === '1';
  } catch {
    forceSetup = false;
    noServers = false;
  }
  const servers = noServers ? [] : seedServers();
  const settings = seedSettings();
  return {
    servers,
    players: noServers
      ? {}
      : {
          [SERVER_RIVERSIDE]: seedPlayers(),
          [SERVER_FORT]: seedFortPlayers(),
        },
    mods: noServers
      ? {}
      : {
          [SERVER_RIVERSIDE]: seedMods(),
          [SERVER_FORT]: seedFortMods(),
        },
    configs: noServers
      ? {}
      : {
          [SERVER_RIVERSIDE]: buildConfig(servers[0]),
          [SERVER_FORT]: buildConfig(servers[1]),
        },
    logs: noServers
      ? {}
      : {
          [SERVER_RIVERSIDE]: seedLogs(servers[0]),
          [SERVER_FORT]: seedLogs(servers[1]),
        },
    backups: noServers ? [] : seedBackups(),
    restoreJobs: {},
    audit: seedAudit(),
    settings,
    steamConfigured: true,
    restartRequired: noServers
      ? {}
      : {
          [SERVER_RIVERSIDE]: false,
          [SERVER_FORT]: false,
        },
    setupComplete: !forceSetup,
    nextLogId: 10_000,
    nextAuditId: 1_000,
    nextBackupId: 1,
    startedAt: daysAgo(3),
    failedLogins: 0,
  };
}

const state = newState();
let mockAdminPassword = 'spiffo-admin';

/* ------------------------------------------------------------------ */
/* Helpers                                                            */
/* ------------------------------------------------------------------ */

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function json(body: unknown, status = 200, extraHeaders: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json', ...extraHeaders },
  });
}

function fail(status: number, code: string, message: string, extraHeaders: Record<string, string> = {}): Response {
  return json({ error: { code, message, details: null } }, status, extraHeaders);
}

function randomId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
  return `mock-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

function findServer(id: string): Server | undefined {
  return state.servers.find((server) => server.id === id);
}

function playersFor(serverId: string): Player[] {
  return state.players[serverId] ?? [];
}

function modsFor(serverId: string): Mod[] {
  return state.mods[serverId] ?? [];
}

function deriveServer(server: Server): Server {
  server.game.playersOnline =
    server.status === 'running' ? playersFor(server.id).filter((player) => player.online).length : 0;
  server.game.modsCount = modsFor(server.id).filter((mod) => mod.enabled).length;
  return server;
}

function pushLog(serverId: string, level: LogLevel, source: LogSource, message: string): LogLine {
  const line: LogLine = {
    id: state.nextLogId++,
    ts: nowIso(),
    level,
    source,
    message,
    serverId,
  };
  const logs = state.logs[serverId] ?? (state.logs[serverId] = []);
  logs.push(line);
  if (logs.length > 2000) logs.splice(0, logs.length - 2000);
  return line;
}

function addAudit(
  action: string,
  target: string,
  details: string | null,
  status: 'success' | 'failure' = 'success',
  actor = 'admin',
): void {
  state.audit.unshift({
    id: `aud-${state.nextAuditId++}`,
    ts: nowIso(),
    actor,
    action,
    target,
    status,
    details,
    ip: actor === 'scheduler' ? null : '198.51.100.2',
  });
}

function setFieldValue(file: ConfigFile, key: string, value: ConfigValue): void {
  const field = file.fields.find((entry) => entry.key === key);
  if (field) field.value = value;
  file.values[key] = value;
}

function syncConfigMods(serverId: string): void {
  const config = state.configs[serverId];
  const server = findServer(serverId);
  if (!config || !server) return;
  const mods = modsFor(serverId).slice().sort((a, b) => a.order - b.order);
  setFieldValue(config.ini, 'WorkshopItems', mods.map((mod) => mod.workshopId).join(';'));
  setFieldValue(
    config.ini,
    'Mods',
    mods.filter((mod) => mod.enabled).map((mod) => mod.modId).join(';'),
  );
  refreshConfigRaw(server, config);
}

function applyModsFromConfig(serverId: string, values: Record<string, ConfigValue>): void {
  const activeRaw = values.Mods;
  if (activeRaw === undefined) return;
  const active = String(activeRaw)
    .split(/[;,]/)
    .map((entry) => entry.trim())
    .filter(Boolean);
  for (const mod of modsFor(serverId)) {
    mod.enabled = active.includes(mod.modId);
  }
  const server = findServer(serverId);
  if (server) deriveServer(server);
}

function maybeAutoRetention(serverId: string): void {
  const server = findServer(serverId);
  if (!server) return;
  const maxCount = server.autoBackup.maxCount;
  const items = state.backups
    .filter((backup) => backup.serverId === serverId)
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime());
  const removeIds = new Set(items.slice(maxCount).map((backup) => backup.id));
  if (removeIds.size) {
    state.backups = state.backups.filter((backup) => !removeIds.has(backup.id));
  }
}

function checksum(): string {
  const rand = mulberry32(Date.now() % 100_000);
  return Array.from({ length: 64 }, () => Math.floor(rand() * 16).toString(16)).join('');
}

function setServerState(server: Server, status: Server['status'], health: Server['health']): void {
  server.status = status;
  server.health = health;
  server.updatedAt = nowIso();
  if (status === 'running') server.lastStartedAt = nowIso();
  deriveServer(server);
  emitGlobal('server.updated', clone(server));
}

function backupTotalFor(serverId?: string): number {
  return state.backups
    .filter((backup) => !serverId || backup.serverId === serverId)
    .filter((backup) => backup.status === 'completed')
    .reduce((sum, backup) => sum + backup.sizeBytes, 0);
}

function systemInfo(): SystemInfo {
  return {
    version: '0.1.0',
    runtime: 'mock',
    uptimeSec: Math.floor((Date.now() - new Date(state.startedAt).getTime()) / 1000),
    docker: {
      available: true,
      host: 'unix:///var/run/docker.sock',
      serverVersion: '27.3.1',
      isDind: true,
      containers: state.servers.length + 1,
      limits: { cpuCores: 6, memoryMb: 12288 },
    },
    storage: {
      dataDir: '/data',
      freeGb: 74.2,
      totalGb: 100,
      backupsGb: Number((backupTotalFor() / 1024 ** 3).toFixed(1)),
    },
    steam: { configured: state.steamConfigured },
  };
}

function dashboard(): Dashboard {
  for (const server of state.servers) deriveServer(server);
  const running = state.servers.filter((server) => server.status === 'running');
  const totalCpu = running.reduce((sum, server) => sum + makeStats(server, 17).cpuPercent, 0);
  const totalMemory = running.reduce((sum, server) => sum + makeStats(server, 23).memoryUsedMb, 0);
  return {
    totals: {
      servers: state.servers.length,
      running: running.length,
      playersOnline: running.reduce((sum, server) => sum + server.game.playersOnline, 0),
      backupsSizeBytes: backupTotalFor(),
      cpuPercent: running.length ? Number((totalCpu / running.length).toFixed(1)) : 0,
      memoryUsedMb: totalMemory,
    },
    servers: state.servers.map((server) => ({
      ...clone(server),
      stats: makeStats(server, 41),
    })),
    alerts: clone(seedAlerts) as Alert[],
    recent: clone(state.audit.slice(0, 8)),
    system: {
      version: '0.1.0',
      runtime: 'mock',
      steamConfigured: state.steamConfigured,
      dockerAvailable: true,
      uptimeSec: systemInfo().uptimeSec,
    },
  };
}

function playerAction(serverId: string, steamId: string, action: PlayerAction, reason?: string, message?: string) {
  const player = playersFor(serverId).find((entry) => entry.steamId === steamId);
  if (!player) return { error: 'Player not found' as const };
  const server = findServer(serverId);
  if (!server) return { error: 'Server not found' as const };
  const label = player.name;
  let response = '';
  switch (action) {
    case 'kick':
      player.online = false;
      player.lastSeen = nowIso();
      response = `Kicked ${label}${reason ? `: ${reason}` : '.'}`;
      pushLog(serverId, 'admin', 'panel', `[admin] Kicked "${label}"${reason ? ` — ${reason}` : ''}`);
      if (message) pushLog(serverId, 'chat', 'rcon', `Message to ${label}: ${message}`);
      break;
    case 'ban':
      player.online = false;
      player.banned = true;
      player.accessLevel = 'banned';
      player.whitelisted = false;
      player.lastSeen = nowIso();
      response = `Banned ${label}${reason ? `: ${reason}` : '.'}`;
      pushLog(serverId, 'admin', 'panel', `[admin] Banned "${label}"${reason ? ` — ${reason}` : ''}`);
      break;
    case 'unban':
      player.banned = false;
      if (player.accessLevel === 'banned') player.accessLevel = 'user';
      response = `Unbanned ${label}.`;
      pushLog(serverId, 'admin', 'panel', `[admin] Unbanned "${label}"`);
      break;
    case 'whitelist_add':
      player.whitelisted = true;
      response = `Whitelisted ${label}.`;
      pushLog(serverId, 'admin', 'panel', `[admin] Whitelisted "${label}"`);
      break;
    case 'whitelist_remove':
      player.whitelisted = false;
      response = `Removed ${label} from the whitelist.`;
      pushLog(serverId, 'admin', 'panel', `[admin] Removed "${label}" from the whitelist`);
      break;
    case 'make_admin':
      player.accessLevel = 'admin';
      response = `${label} is now an admin.`;
      pushLog(serverId, 'admin', 'panel', `[admin] Granted admin to "${label}"`);
      break;
    case 'remove_admin':
      player.accessLevel = 'user';
      response = `Removed admin from ${label}.`;
      pushLog(serverId, 'admin', 'panel', `[admin] Removed admin from "${label}"`);
      break;
    default:
      return { error: 'Unknown action' as const };
  }
  deriveServer(server);
  addAudit(`player.${action}`, label, reason ?? null);
  emitGlobal('event', {
    message: response,
    actor: 'admin',
    target: label,
    serverId,
  });
  return { player, response };
}

function parseContentDisposition(fileName: string): string {
  return `attachment; filename="${fileName.replaceAll('"', '')}"`;
}

/* ------------------------------------------------------------------ */
/* Simulated SSE                                                      */
/* ------------------------------------------------------------------ */

type MockEventSourceKind = 'global' | 'logs' | 'unknown';

const globalSources = new Set<MockEventSource>();
type MockSseShape = 'named' | 'unnamed' | 'both';
let globalShapeCursor = 0;

function nextGlobalShape(): MockSseShape {
  const shapes: MockSseShape[] = ['unnamed', 'named', 'both'];
  return shapes[globalShapeCursor++ % shapes.length];
}

class MockEventSource {
  url: string;
  readyState = 0;
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  withCredentials = false;
  private listeners = new Map<string, Set<EventListener>>();
  private timers: number[] = [];
  private closed = false;
  private kind: MockEventSourceKind;
  private serverId: string | null = null;

  constructor(url: string | URL) {
    this.url = String(url);
    const parsed = new URL(this.url, window.location.origin);
    if (parsed.pathname.endsWith('/events')) this.kind = 'global';
    else if (parsed.pathname.includes('/logs/stream')) {
      this.kind = 'logs';
      const match = parsed.pathname.match(/\/servers\/([^/]+)\/logs\/stream/);
      this.serverId = match ? decodeURIComponent(match[1]) : null;
    } else {
      this.kind = 'unknown';
    }
    if (this.kind === 'global') globalSources.add(this);
    this.queue(() => {
      if (this.closed) return;
      this.readyState = 1;
      const event = new Event('open');
      this.onopen?.(event);
      this.start();
    }, 90);
  }

  private queue(fn: () => void, delay: number): void {
    const timer = window.setTimeout(fn, delay);
    this.timers.push(timer);
  }

  private start(): void {
    if (this.kind === 'logs' && this.serverId) {
      const serverId = this.serverId;
      const scheduleLog = (delay: number) => {
        this.queue(() => {
          if (this.closed) return;
          const server = findServer(serverId);
          if (server) {
            const template = logTemplates[Math.floor(Math.random() * logTemplates.length)];
            const line = pushLog(serverId, template.level, template.source, template.message);
            this.dispatch('log', line);
          }
          scheduleLog(2600 + Math.random() * 4200);
        }, delay);
      };
      scheduleLog(700);
      this.queue(() => this.dispatch('ping', { ts: nowIso() }), 15_000);
      const ping = window.setInterval(() => this.dispatch('ping', { ts: nowIso() }), 15_000);
      this.timers.push(ping);
      return;
    }

    if (this.kind === 'global') {
      const activity: Array<{ message: string; actor: string; target: string; serverId: string }> = [
        {
          message: 'Nora Quinn joined Riverside Requiem',
          actor: 'Riverside Requiem',
          target: 'Nora Quinn',
          serverId: SERVER_RIVERSIDE,
        },
        {
          message: 'Nightly backup queued',
          actor: 'scheduler',
          target: 'Riverside Requiem',
          serverId: SERVER_RIVERSIDE,
        },
        {
          message: 'RCON latency back to normal (21 ms)',
          actor: 'Riverside Requiem',
          target: 'health probe',
          serverId: SERVER_RIVERSIDE,
        },
        {
          message: 'Workshop metadata refreshed for 3 mods',
          actor: 'scheduler',
          target: 'Riverside Requiem',
          serverId: SERVER_RIVERSIDE,
        },
        {
          message: 'Dr. Wren safely disconnected',
          actor: 'Riverside Requiem',
          target: 'Dr. Wren',
          serverId: SERVER_RIVERSIDE,
        },
        {
          message: 'Safety checkpoint written',
          actor: 'Riverside Requiem',
          target: 'world state',
          serverId: SERVER_RIVERSIDE,
        },
      ];
      let index = 0;
      const scheduleEvent = (delay: number) => {
        this.queue(() => {
          if (this.closed) return;
          const item = activity[index % activity.length];
          index += 1;
          this.emitEvent('event', item, nextGlobalShape());
          scheduleEvent(9000 + Math.random() * 7000);
        }, delay);
      };
      scheduleEvent(6200);
      const ping = window.setInterval(() => this.dispatch('ping', { ts: nowIso() }), 15_000);
      this.timers.push(ping);
    }
  }

  addEventListener(type: string, listener: EventListener | null): void {
    if (!listener) return;
    const set = this.listeners.get(type) ?? new Set<EventListener>();
    set.add(listener);
    this.listeners.set(type, set);
  }

  removeEventListener(type: string, listener: EventListener | null): void {
    if (!listener) return;
    this.listeners.get(type)?.delete(listener);
  }

  private dispatch(type: string, payload: unknown): void {
    const event = new MessageEvent(type, { data: JSON.stringify(payload) });
    this.listeners.get(type)?.forEach((listener) => listener(event));
    if (type === 'message') this.onmessage?.(event);
  }

  /**
   * Used by the mock action handlers to fan out global events. The dev mock
   * deliberately exercises all three transports: unnamed `data:` envelope,
   * named event, and both shapes for the same envelope (dedupe test).
   */
  emitEvent(type: string, payload: unknown, shape: MockSseShape = 'both'): void {
    const envelope = { type, payload, ts: nowIso() };
    if (shape === 'unnamed' || shape === 'both') this.dispatch('message', envelope);
    if (shape === 'named' || shape === 'both') this.dispatch(type, envelope);
  }

  close(): void {
    this.closed = true;
    this.readyState = 2;
    for (const timer of this.timers) {
      window.clearTimeout(timer);
      window.clearInterval(timer);
    }
    this.timers = [];
    this.listeners.clear();
    globalSources.delete(this);
  }
}

function emitGlobal(type: string, payload: unknown): void {
  const shape = nextGlobalShape();
  for (const source of globalSources) {
    if (source.readyState === 1) source.emitEvent(type, payload, shape);
  }
}

/* ------------------------------------------------------------------ */
/* Request handler                                                    */
/* ------------------------------------------------------------------ */

async function handleRequest(path: string, query: URLSearchParams, method: string, body: unknown, headers: Headers): Promise<Response> {
  /* Health & auth */
  if (path === '/health' && method === 'GET') {
    return json({
      status: 'ok',
      version: '0.1.0',
      uptimeSec: Math.floor((Date.now() - new Date(state.startedAt).getTime()) / 1000),
      runtime: 'mock',
    });
  }

  if (path === '/auth/setup-status' && method === 'GET') {
    return json({ needsSetup: !state.setupComplete });
  }

  if (path === '/auth/setup' && method === 'POST') {
    if (state.setupComplete) {
      return fail(409, 'SETUP_COMPLETE', 'This panel is already configured. Sign in instead.');
    }
    const payload = body as { username?: string; password?: string; panelName?: string };
    if (!payload.username || payload.username.trim().length < 3) {
      return fail(400, 'VALIDATION_FAILED', 'Choose a username with at least 3 characters.');
    }
    if (!payload.password || payload.password.length < 8) {
      return fail(400, 'VALIDATION_FAILED', 'Use a password with at least 8 characters.');
    }
    state.setupComplete = true;
    adminUser.username = payload.username.trim();
    mockAdminPassword = payload.password;
    if (payload.panelName) state.settings.panelName = payload.panelName.trim();
    try {
      localStorage.removeItem('spiffo:mock:force-setup');
    } catch {
      /* ignore */
    }
    addAudit('auth.setup', 'spiffo-panel', `Panel "${state.settings.panelName}" created`);
    return json({ token: MOCK_TOKEN, user: clone(adminUser) });
  }

  if (path === '/auth/login' && method === 'POST') {
    const payload = body as { username?: string; password?: string };
    if (state.failedLogins >= 5) {
      return json(
        { error: { code: 'RATE_LIMITED', message: 'Too many attempts. Wait a moment and try again.', details: null } },
        429,
        { 'Retry-After': '30' },
      );
    }
    if (payload.username?.trim() !== adminUser.username || payload.password !== mockAdminPassword) {
      state.failedLogins += 1;
      return fail(401, 'INVALID_CREDENTIALS', 'That username and password do not match.');
    }
    state.failedLogins = 0;
    addAudit('auth.login', adminUser.username, 'Signed in from 198.51.100.2');
    return json({ token: MOCK_TOKEN, user: clone(adminUser) });
  }

  /* Protected routes need a valid bearer token (or ?token= for SSE/download). */
  const authHeader = headers.get('Authorization') ?? '';
  const bearerToken = authHeader.replace(/^Bearer\s+/i, '');
  if (bearerToken !== MOCK_TOKEN && query.get('token') !== MOCK_TOKEN) {
    return fail(401, 'UNAUTHORIZED', 'Your session has expired. Sign in to continue.');
  }

  if (path === '/auth/me' && method === 'GET') {
    return json({ user: clone(adminUser) });
  }
  if (path === '/auth/logout' && method === 'POST') {
    addAudit('auth.logout', adminUser.username, 'Signed out');
    return json({ ok: true });
  }
  if (path === '/auth/sse-ticket' && method === 'POST') {
    return json({ ticket: MOCK_TOKEN, expiresIn: 60 });
  }

  /* Servers */
  if (path === '/servers' && method === 'GET') {
    state.servers.forEach(deriveServer);
    return json({ items: clone(state.servers) });
  }

  if (path === '/servers' && method === 'POST') {
    const payload = body as CreateServer;
    if (!payload.name || payload.name.trim().length < 3) {
      return fail(400, 'VALIDATION_FAILED', 'Give the server a name with at least 3 characters.');
    }
    const base = seedServers()[0];
    const slug =
      payload.slug?.trim() ||
      payload.name
        .trim()
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');
    const id = randomId();
    const ports = payload.ports ?? {};
    const server: Server = {
      ...base,
      id,
      name: payload.name.trim(),
      slug,
      description: payload.description?.trim() || 'A new Project Zomboid server.',
      image: payload.image || 'spiffo/pz-server:41.78.16',
      containerName: `spiffo-pz-${slug}`,
      status: 'stopped',
      health: 'unknown',
      game: {
        ...base.game,
        serverName: payload.serverName || slug.replaceAll('-', ''),
        publicName: payload.publicName || payload.name.trim(),
        port: ports.port ?? 16281,
        udpPort: ports.udpPort ?? 16282,
        rconPort: ports.rconPort ?? 27035,
        playersOnline: 0,
        modsCount: 0,
        pvp: false,
        passwordProtected: true,
      },
      resources: {
        cpuCores: payload.resources?.cpuCores ?? 2,
        memoryMb: payload.resources?.memoryMb ?? 4096,
        diskGb: payload.resources?.diskGb ?? 50,
      },
      autoBackup: { ...base.autoBackup, ...payload.autoBackup },
      autoRestart: { ...base.autoRestart, enabled: false, ...payload.autoRestart },
      createdAt: nowIso(),
      updatedAt: nowIso(),
      lastStartedAt: null,
    };
    state.servers.push(server);
    state.players[id] = [];
    state.mods[id] = [];
    state.configs[id] = buildConfig(server);
    state.logs[id] = [];
    state.restartRequired[id] = false;
    addAudit('server.create', server.name, 'Created from the panel');
    pushLog(id, 'system', 'panel', 'Server record created. Start it when you are ready.');
    emitGlobal('server.updated', clone(server));
    return json(clone(server), 201);
  }

  const serverMatch = path.match(/^\/servers\/([^/]+)(\/.*)?$/);
  if (serverMatch) {
    const serverId = decodeURIComponent(serverMatch[1]);
    const sub = serverMatch[2] ?? '';
    const server = findServer(serverId);
    if (!server) return fail(404, 'SERVER_NOT_FOUND', 'Server not found');

    if (sub === '' && method === 'GET') {
      deriveServer(server);
      return json({
        server: clone(server),
        stats: makeStats(server, 31),
        health: makeHealth(server, state.steamConfigured),
      });
    }

    if (sub === '' && method === 'PATCH') {
      const payload = body as UpdateServer;
      if (payload.name !== undefined) {
        if (payload.name.trim().length < 3) {
          return fail(400, 'VALIDATION_FAILED', 'Server name must be at least 3 characters.');
        }
        server.name = payload.name.trim();
      }
      if (payload.description !== undefined) server.description = payload.description;
      if (payload.image !== undefined) server.image = payload.image;
      if (payload.publicName !== undefined) server.game.publicName = payload.publicName;
      if (payload.resources) server.resources = { ...server.resources, ...payload.resources };
      if (payload.autoBackup) server.autoBackup = { ...server.autoBackup, ...payload.autoBackup };
      if (payload.autoRestart) server.autoRestart = { ...server.autoRestart, ...payload.autoRestart };
      server.updatedAt = nowIso();
      deriveServer(server);
      addAudit('server.update', server.name, 'Server settings updated');
      emitGlobal('server.updated', clone(server));
      return json(clone(server));
    }

    if (sub === '' && method === 'DELETE') {
      const force = query.get('force') === 'true';
      if (server.status !== 'stopped' && !force) {
        return fail(409, 'SERVER_RUNNING', 'Stop the server before deleting it.');
      }
      state.servers = state.servers.filter((entry) => entry.id !== serverId);
      delete state.players[serverId];
      delete state.mods[serverId];
      delete state.configs[serverId];
      delete state.logs[serverId];
      state.backups = state.backups.filter((backup) => backup.serverId !== serverId);
      addAudit('server.delete', server.name, force ? 'Force delete' : 'Server removed');
      emitGlobal('server.updated', { id: serverId, deleted: true });
      return json({ ok: true });
    }

    if (sub === '/actions' && method === 'POST') {
      const payload = body as { action?: ServerAction };
      const action = payload.action;
      if (!action) return fail(400, 'VALIDATION_FAILED', 'Missing server action.');
      const running = server.status === 'running';
      if (action === 'save' && !running) {
        return fail(409, 'SERVER_NOT_RUNNING', 'The server needs to be running to save.');
      }
      if ((action === 'stop' || action === 'restart' || action === 'quit') && !running) {
        return fail(409, 'SERVER_NOT_RUNNING', 'The server is already stopped.');
      }
      if (action === 'start' && running) {
        deriveServer(server);
        return json({ ok: true, message: 'Server is already running.', server: clone(server) });
      }

      let message = 'Action queued.';
      if (action === 'start') {
        server.status = 'starting';
        server.health = 'degraded';
        server.lastStartedAt = nowIso();
        server.updatedAt = nowIso();
        message = 'Server is starting.';
        pushLog(serverId, 'system', 'panel', 'Start requested by admin.');
        window.setTimeout(() => {
          const current = findServer(serverId);
          if (!current) return;
          pushLog(serverId, 'info', 'server', 'Project Zomboid dedicated server ready. RCON connected.');
          setServerState(current, 'running', 'healthy');
        }, 2800);
      } else if (action === 'stop' || action === 'quit') {
        server.status = 'stopping';
        server.health = 'degraded';
        server.updatedAt = nowIso();
        message = action === 'quit' ? 'Quit sent after saving the world.' : 'Server is stopping after a final save.';
        pushLog(serverId, 'info', 'rcon', 'SAVE: saving world before shutdown…');
        pushLog(serverId, 'system', 'panel', action === 'quit' ? 'QUIT command sent by admin.' : 'Stop requested by admin.');
        window.setTimeout(() => {
          const current = findServer(serverId);
          if (!current) return;
          pushLog(serverId, 'info', 'server', 'World save complete. Server shut down cleanly.');
          setServerState(current, 'stopped', 'unknown');
        }, 2600);
      } else if (action === 'restart') {
        server.status = 'restarting';
        server.health = 'degraded';
        server.updatedAt = nowIso();
        message = 'Restarting with a save-first shutdown.';
        pushLog(serverId, 'info', 'rcon', 'SAVE: saving world before restart…');
        pushLog(serverId, 'system', 'panel', 'Restart requested by admin. Save-first is enforced.');
        window.setTimeout(() => {
          const current = findServer(serverId);
          if (!current) return;
          pushLog(serverId, 'info', 'server', 'Server is back online after restart. RCON reconnected.');
          setServerState(current, 'running', 'healthy');
          state.restartRequired[serverId] = false;
        }, 4200);
      } else if (action === 'save') {
        pushLog(serverId, 'info', 'rcon', 'SAVE: World saved in 212 ms.');
        message = 'World saved.';
        emitGlobal('event', {
          message: 'World saved manually',
          actor: 'admin',
          target: server.name,
          serverId,
        });
      }
      server.updatedAt = nowIso();
      deriveServer(server);
      addAudit(`server.${action}`, server.name, 'Issued from the panel');
      emitGlobal('server.updated', clone(server));
      return json({ ok: true, message, server: clone(server) });
    }

    if (sub === '/metrics' && method === 'GET') {
      deriveServer(server);
      return json({ ...makeStats(server, 57), history: makeHistory(server, '1h') });
    }

    if (sub === '/history' && method === 'GET') {
      const range = query.get('range') === '1h' ? '1h' : '24h';
      return json({ points: makeHistory(server, range) });
    }

    if (sub === '/logs' && method === 'GET') {
      const limit = Math.min(Math.max(Number(query.get('limit') ?? 200), 1), 2000);
      const before = Number(query.get('before') ?? 0);
      const levels = (query.get('level') ?? '').split(',').filter(Boolean);
      const sourceFilter = (query.get('sources') ?? query.get('source') ?? '').split(',').filter(Boolean);
      const search = (query.get('search') ?? '').toLowerCase();
      let items = state.logs[serverId] ?? [];
      if (before) items = items.filter((line) => line.id < before);
      if (levels.length) items = items.filter((line) => levels.includes(line.level));
      if (sourceFilter.length) items = items.filter((line) => sourceFilter.includes(line.source));
      if (search) items = items.filter((line) => line.message.toLowerCase().includes(search));
      const tail = items.slice(-limit);
      const nextCursor = items.length > tail.length ? String(tail[0]?.id ?? '') : null;
      return json({ items: clone(tail), nextCursor });
    }

    if (sub === '/logs' && method === 'DELETE') {
      state.logs[serverId] = [];
      addAudit('console.clear', server.name, 'Cleared console history buffer');
      return json({ ok: true });
    }

    if (sub === '/console' && method === 'POST') {
      const payload = body as { command?: string };
      const command = (payload.command ?? '').trim();
      if (!command) return fail(400, 'VALIDATION_FAILED', 'Enter a command first.');
      const [name, ...rest] = command.split(/\s+/);
      const args = rest.join(' ');
      const echo = pushLog(serverId, 'system', 'panel', `> ${command}`);
      const lines: LogLine[] = [echo];
      const outputLine = (level: LogLevel, message: string) => {
        const line = pushLog(serverId, level, 'panel', message);
        lines.push(line);
        return line;
      };
      let output = '';
      let ok = true;
      const serverOnline = server.status === 'running';
      if (!serverOnline) {
        ok = false;
        output = 'RCON is offline. Start the server first.';
        outputLine('error', output);
      } else {
        switch (name) {
          case 'players': {
            const online = playersFor(serverId).filter((player) => player.online);
            output = online.length
              ? online.map((player) => `${player.name} (${player.username ?? 'no username'}) — ${player.profession ?? 'Survivor'}`).join('\n')
              : 'No players online.';
            for (const line of output.split('\n')) outputLine('info', line);
            break;
          }
          case 'save':
            output = 'World saved in 198 ms.';
            outputLine('info', output);
            break;
          case 'servermsg': {
            if (!args) {
              ok = false;
              output = 'Usage: servermsg <message>';
              outputLine('error', output);
            } else {
              output = `Broadcast sent: ${args}`;
              outputLine('admin', `[broadcast] ${args}`);
            }
            break;
          }
          case 'kickuser':
          case 'banuser':
          case 'unbanuser': {
            const needle = args.toLowerCase();
            const player = playersFor(serverId).find(
              (entry) =>
                entry.name.toLowerCase() === needle ||
                (entry.username ?? '').toLowerCase() === needle,
            );
            if (!player) {
              ok = false;
              output = `Player not found: ${args || '(no name given)'}`;
              outputLine('error', output);
            } else if (name === 'kickuser') {
              player.online = false;
              player.lastSeen = nowIso();
              output = `Kicked ${player.name}.`;
              outputLine('admin', output);
              deriveServer(server);
            } else if (name === 'banuser') {
              player.online = false;
              player.banned = true;
              player.accessLevel = 'banned';
              player.whitelisted = false;
              output = `Banned ${player.name}.`;
              outputLine('admin', output);
              deriveServer(server);
            } else {
              player.banned = false;
              if (player.accessLevel === 'banned') player.accessLevel = 'user';
              output = `Unbanned ${player.name}.`;
              outputLine('admin', output);
            }
            break;
          }
          case 'help': {
            output =
              'Available: players, save, servermsg <message>, kickuser <name>, banuser <name>, unbanuser <name>, quit, help';
            outputLine('info', output);
            break;
          }
          case 'quit':
            output = 'Quit scheduled. Saving the world first.';
            outputLine('admin', output);
            server.status = 'stopping';
            server.health = 'degraded';
            server.updatedAt = nowIso();
            window.setTimeout(() => {
              const current = findServer(serverId);
              if (current) setServerState(current, 'stopped', 'unknown');
            }, 2600);
            emitGlobal('server.updated', clone(server));
            break;
          default:
            ok = false;
            output = `Unknown command: ${name}. Type help for a list.`;
            outputLine('error', output);
        }
      }
      addAudit('console.command', server.name, command);
      return json({ ok, output, lines: clone(lines) });
    }

    if (sub === '/players' && method === 'GET') {
      const search = (query.get('search') ?? '').toLowerCase().trim();
      const onlineOnly = query.get('online') === 'true';
      const sort = query.get('sort') === 'lastSeen' ? 'lastSeen' : 'name';
      const page = Math.max(1, Number(query.get('page') ?? 1));
      const perPage = Math.min(100, Math.max(1, Number(query.get('perPage') ?? 50)));
      let items = playersFor(serverId).slice();
      if (onlineOnly) items = items.filter((player) => player.online);
      if (search) {
        items = items.filter(
          (player) =>
            player.name.toLowerCase().includes(search) ||
            (player.username ?? '').toLowerCase().includes(search) ||
            player.steamId.includes(search),
        );
      }
      items.sort((a, b) => {
        if (sort === 'lastSeen') {
          return new Date(b.lastSeen ?? 0).getTime() - new Date(a.lastSeen ?? 0).getTime();
        }
        return a.name.localeCompare(b.name);
      });
      const total = items.length;
      const start = (page - 1) * perPage;
      return json({ items: clone(items.slice(start, start + perPage)), total, page, perPage });
    }

    const playerActionMatch = sub.match(/^\/players\/([^/]+)\/action$/);
    if (playerActionMatch && method === 'POST') {
      const steamId = decodeURIComponent(playerActionMatch[1]);
      const payload = body as { action?: PlayerAction; reason?: string; message?: string };
      if (!payload.action) return fail(400, 'VALIDATION_FAILED', 'Missing player action.');
      const result = playerAction(serverId, steamId, payload.action, payload.reason, payload.message);
      if ('error' in result) {
        const message = result.error ?? 'Player action failed';
        return fail(
          404,
          message === 'Player not found' ? 'PLAYER_NOT_FOUND' : 'SERVER_NOT_FOUND',
          message,
        );
      }
      return json({ ok: true, message: result.response, player: clone(result.player) });
    }

    const playerMatch = sub.match(/^\/players\/([^/]+)$/);
    if (playerMatch && method === 'GET') {
      const steamId = decodeURIComponent(playerMatch[1]);
      const player = playersFor(serverId).find((entry) => entry.steamId === steamId);
      if (!player) return fail(404, 'PLAYER_NOT_FOUND', 'That player is no longer tracked by the server.');
      return json(clone(player));
    }

    if (sub === '/broadcast' && method === 'POST') {
      const payload = body as { message?: string };
      const message = (payload.message ?? '').trim();
      if (!message) return fail(400, 'VALIDATION_FAILED', 'Write a message to broadcast.');
      if (server.status !== 'running') {
        return fail(409, 'SERVER_NOT_RUNNING', 'The server needs to be running to broadcast.');
      }
      const line = pushLog(serverId, 'admin', 'panel', `[broadcast] ${message}`);
      addAudit('broadcast.send', server.name, message);
      emitGlobal('event', { message: 'Broadcast sent', actor: 'admin', target: server.name, serverId });
      return json({ ok: true, message: 'Broadcast sent.', lines: [clone(line)] });
    }

    if (sub === '/mods' && method === 'GET') {
      const mods = modsFor(serverId).slice().sort((a, b) => a.order - b.order);
      return json({
        items: clone(mods),
        restartRequired: Boolean(state.restartRequired[serverId]),
        steamConfigured: state.steamConfigured,
      });
    }

    if (sub === '/mods' && method === 'POST') {
      const payload = body as { workshopIds?: string[] };
      const ids = Array.from(new Set((payload.workshopIds ?? []).map((id) => String(id).trim()).filter(Boolean)));
      if (!ids.length) return fail(400, 'VALIDATION_FAILED', 'Add at least one workshop ID.');
      const existing = modsFor(serverId);
      let added = 0;
      const warnings: string[] = [];
      for (const id of ids) {
        if (existing.some((mod) => mod.workshopId === id)) continue;
        const item = workshopCatalog.find((entry) => entry.id === id);
        if (!item) {
          warnings.push(`Could not resolve metadata for workshop ID ${id}; the ID is used as a fallback name.`);
        }
        existing.push({
          workshopId: id,
          modId: item ? item.title.replace(/[^a-zA-Z0-9]/g, '') : `Workshop_${id}`,
          name: item?.title ?? id,
          author: item?.creator ?? 'Unknown creator',
          description: item?.description ?? `Workshop item ${id}. Metadata is unavailable until Steam responds.`,
          previewUrl: item?.previewUrl ?? null,
          version: '1.0.0',
          enabled: true,
          order: existing.length,
          sizeBytes: item?.fileSize ?? null,
          updatedAt: item?.updatedAt ?? null,
        });
        added += 1;
      }
      if (added) {
        state.restartRequired[serverId] = true;
        syncConfigMods(serverId);
        deriveServer(server);
        addAudit('mods.add', server.name, `Added ${ids.join(', ')}`);
        pushLog(serverId, 'system', 'panel', `Added ${added} workshop mod${added === 1 ? '' : 's'}. Restart required.`);
      }
      return json({
        items: clone(existing.slice().sort((a, b) => a.order - b.order)),
        added,
        restartRequired: Boolean(state.restartRequired[serverId]),
        warnings,
      });
    }

    if (sub === '/mods' && method === 'PUT') {
      const payload = body as { workshopIds?: string[] };
      const orderIds = (payload.workshopIds ?? []).map((id) => String(id).trim()).filter(Boolean);
      const mods = modsFor(serverId);
      const ordered: Mod[] = [];
      for (const id of orderIds) {
        const mod = mods.find((entry) => entry.workshopId === id);
        if (mod && !ordered.includes(mod)) ordered.push(mod);
      }
      for (const mod of mods) {
        if (!ordered.includes(mod)) ordered.push(mod);
      }
      ordered.forEach((mod, index) => {
        mod.order = index;
      });
      state.mods[serverId] = ordered;
      syncConfigMods(serverId);
      state.restartRequired[serverId] = true;
      addAudit('mods.reorder', server.name, `Load order: ${ordered.map((mod) => mod.name).join(' → ')}`);
      return json({
        items: clone(ordered),
        restartRequired: true,
      });
    }

    if (sub === '/mods/refresh' && method === 'POST') {
      const mods = modsFor(serverId);
      const warnings: string[] = [];
      let updated = 0;
      for (const mod of mods) {
        const item = workshopCatalog.find((entry) => entry.id === mod.workshopId);
        if (item) {
          mod.name = item.title;
          mod.author = item.creator;
          mod.description = item.description;
          mod.previewUrl = item.previewUrl;
          mod.sizeBytes = item.fileSize;
          mod.updatedAt = item.updatedAt;
          updated += 1;
        } else {
          warnings.push(`Could not resolve metadata for workshop ID ${mod.workshopId}; keeping the current fallback entry.`);
        }
      }
      addAudit('mods.refresh', server.name, `Refreshed metadata for ${updated} mods`);
      return json({
        items: clone(mods.slice().sort((a, b) => a.order - b.order)),
        updated,
        warnings,
      });
    }

    const modMatch = sub.match(/^\/mods\/([^/]+)$/);
    if (modMatch && method === 'PATCH') {
      const workshopId = decodeURIComponent(modMatch[1]);
      const mods = modsFor(serverId);
      const mod = mods.find((entry) => entry.workshopId === workshopId);
      if (!mod) return fail(404, 'MOD_NOT_FOUND', 'That mod is no longer in the load order.');
      const payload = body as { enabled?: boolean };
      mod.enabled = Boolean(payload.enabled);
      syncConfigMods(serverId);
      state.restartRequired[serverId] = server.status === 'running';
      deriveServer(server);
      addAudit(mod.enabled ? 'mods.enable' : 'mods.disable', server.name, mod.name);
      pushLog(
        serverId,
        'system',
        'panel',
        `${mod.enabled ? 'Enabled' : 'Disabled'} mod ${mod.name}. Restart required.`,
      );
      return json({
        items: clone(mods.slice().sort((a, b) => a.order - b.order)),
        restartRequired: Boolean(state.restartRequired[serverId]),
      });
    }
    if (modMatch && method === 'DELETE') {
      const workshopId = decodeURIComponent(modMatch[1]);
      const mods = modsFor(serverId);
      const removed = mods.find((mod) => mod.workshopId === workshopId);
      if (!removed) return fail(404, 'MOD_NOT_FOUND', 'That mod is no longer in the load order.');
      state.mods[serverId] = mods
        .filter((mod) => mod.workshopId !== workshopId)
        .map((mod, index) => ({ ...mod, order: index }));
      state.restartRequired[serverId] = true;
      syncConfigMods(serverId);
      deriveServer(server);
      addAudit('mods.remove', server.name, `Removed ${removed.name}`);
      return json({ items: clone(state.mods[serverId]), restartRequired: true });
    }

    if (sub === '/config' && method === 'GET') {
      return json({
        ini: clone(state.configs[serverId].ini),
        sandbox: clone(state.configs[serverId].sandbox),
        restartRequired: Boolean(state.restartRequired[serverId]),
        preset: server.id === SERVER_RIVERSIDE ? 'Apocalypse' : 'Survivor',
      });
    }

    if (sub === '/config' && method === 'PUT') {
      const payload = body as {
        ini?: Record<string, ConfigValue>;
        sandbox?: Record<string, ConfigValue>;
        rawIni?: string;
        rawSandbox?: string;
        restart?: boolean;
      };
      const config = state.configs[serverId];
      const warnings: string[] = [];
      const applyValues = (file: ConfigFile, values?: Record<string, ConfigValue>) => {
        if (!values) return;
        for (const [key, value] of Object.entries(values)) {
          const field = file.fields.find((entry) => entry.key === key);
          if (field) {
            field.value = value;
            file.values[key] = value;
          } else {
            const inferred: ConfigField['type'] =
              typeof value === 'boolean'
                ? 'boolean'
                : typeof value === 'number'
                  ? 'number'
                  : String(value).includes('\n')
                    ? 'multiline'
                    : 'string';
            file.fields.push({
              key,
              label: key,
              type: inferred,
              value,
              category: 'Other',
              description: 'Discovered in the configuration file. No curated metadata available.',
              advanced: true,
            });
            file.values[key] = value;
          }
        }
        file.values = Object.fromEntries(file.fields.map((entry) => [entry.key, entry.value]));
      };
      applyValues(config.ini, payload.ini);
      applyValues(config.sandbox, payload.sandbox);
      if (payload.rawIni !== undefined) config.ini.raw = payload.rawIni;
      if (payload.rawSandbox !== undefined) config.sandbox.raw = payload.rawSandbox;
      refreshConfigRaw(server, config);
      if (payload.rawIni !== undefined) config.ini.raw = payload.rawIni;
      if (payload.rawSandbox !== undefined) config.sandbox.raw = payload.rawSandbox;
      if (payload.ini?.Mods !== undefined) {
        applyModsFromConfig(serverId, config.ini.values);
        warnings.push('Active mod list changed. Restart required to load the new set.');
      }
      if (payload.ini?.PVP !== undefined) warnings.push('PvP changes apply after a restart.');
      state.restartRequired[serverId] = true;
      addAudit('config.update', server.name, 'Configuration saved from the panel');
      pushLog(serverId, 'system', 'panel', 'Configuration saved. Restart required to apply changes.');
      if (payload.restart) {
        server.status = 'restarting';
        server.health = 'degraded';
        server.updatedAt = nowIso();
        emitGlobal('server.updated', clone(server));
        window.setTimeout(() => {
          const current = findServer(serverId);
          if (!current) return;
          setServerState(current, 'running', 'healthy');
          state.restartRequired[serverId] = false;
        }, 4200);
      }
      return json({
        ok: true,
        restartRequired: true,
        warnings,
        ini: clone(config.ini),
        sandbox: clone(config.sandbox),
      });
    }

    if (sub === '/config/validate' && method === 'POST') {
      const payload = body as { ini?: Record<string, ConfigValue>; sandbox?: Record<string, ConfigValue> };
      const config = state.configs[serverId];
      const errors: Array<{ field: string; message: string }> = [];
      const validate = (file: ConfigFile, values?: Record<string, ConfigValue>) => {
        if (!values) return;
        for (const [key, raw] of Object.entries(values)) {
          const field = file.fields.find((entry) => entry.key === key);
          if (!field) continue;
          if (field.type === 'number') {
            const numeric = Number(raw);
            if (!Number.isFinite(numeric)) {
              errors.push({ field: key, message: 'Enter a number.' });
            } else if (
              (field.min !== undefined && numeric < field.min) ||
              (field.max !== undefined && numeric > field.max)
            ) {
              errors.push({
                field: key,
                message: `Must be between ${field.min ?? '—'} and ${field.max ?? '—'}.`,
              });
            }
          }
          if (field.type === 'enum' && field.options && !field.options.includes(String(raw))) {
            errors.push({ field: key, message: `Choose one of: ${field.options.join(', ')}.` });
          }
        }
      };
      validate(config.ini, payload.ini);
      validate(config.sandbox, payload.sandbox);
      return json({ valid: errors.length === 0, errors });
    }

    if (sub === '/config/raw' && method === 'GET') {
      const file = query.get('file') === 'sandbox' ? 'sandbox' : 'ini';
      const config = state.configs[serverId];
      return json({ file, content: config[file].raw });
    }

    if (sub === '/config/raw' && method === 'PUT') {
      const payload = body as { file?: 'ini' | 'sandbox'; content?: string };
      if (!payload.file || payload.content === undefined) {
        return fail(400, 'VALIDATION_FAILED', 'Specify a file and content.');
      }
      if (payload.file !== 'ini' && payload.file !== 'sandbox') {
        return fail(400, 'VALIDATION_FAILED', 'Unknown configuration file.');
      }
      const config = state.configs[serverId];
      const target = config[payload.file];
      target.raw = payload.content ?? '';
      const applyParsed = (file: ConfigFile) => {
        for (const line of file.raw.split('\n')) {
          const iniMatch = line.match(/^\s*([A-Za-z0-9_]+)\s*=\s*(.*)$/);
          if (!iniMatch) continue;
          const [, key, rawValue] = iniMatch;
          const field = file.fields.find((entry) => entry.key === key);
          if (!field) continue;
          let parsed: ConfigValue = rawValue;
          if (field.type === 'number') parsed = Number(rawValue);
          else if (field.type === 'boolean') parsed = rawValue.toLowerCase() === 'true';
          else if (field.type === 'enum' || field.type === 'string' || field.type === 'multiline') {
            parsed = rawValue.replace(/^"(.*)"$/, '$1');
          }
          field.value = parsed;
          file.values[key] = parsed;
        }
      };
      applyParsed(target);
      state.restartRequired[serverId] = true;
      addAudit('config.update', server.name, `Raw ${payload.file} file saved`);
      return json({ ok: true, restartRequired: true });
    }

    if (sub === '/restore/status' && method === 'GET') {
      return json({ job: clone(state.restoreJobs[serverId] ?? null) });
    }

    if (sub === '/backups' && method === 'GET') {
      const items = state.backups
        .filter((backup) => backup.serverId === serverId)
        .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime());
      return json({
        items: clone(items),
        retention: {
          days: server.autoBackup.retentionDays,
          maxCount: server.autoBackup.maxCount,
        },
        totalSizeBytes: backupTotalFor(serverId),
      });
    }

    if (sub === '/backups' && method === 'POST') {
      const payload = body as { label?: string; saveFirst?: boolean; compression?: 'zstd' | 'gzip' };
      const compression = payload.compression === 'gzip' ? 'gzip' : 'zstd';
      const stamp = new Date();
      const dateStamp = stamp.toISOString().slice(0, 10);
      const timeStamp = stamp.toISOString().slice(11, 16).replace(':', '');
      const backup: Backup = {
        id: randomId(),
        serverId,
        label: payload.label?.trim() || 'Manual backup',
        fileName: `${server.slug}-${dateStamp}-${timeStamp}.tar.${compression}`,
        sizeBytes: 0,
        compression,
        status: 'running',
        includesWorld: true,
        checksum: null,
        error: null,
        createdAt: nowIso(),
        completedAt: null,
      };
      state.backups.unshift(backup);
      if (payload.saveFirst) {
        pushLog(serverId, 'info', 'rcon', 'SAVE: World saved before backup.');
      }
      pushLog(serverId, 'system', 'panel', `Backup started: ${backup.label} (${compression}).`);
      addAudit('backup.create', server.name, `${backup.label} · ${compression}`);
      emitGlobal('backup.updated', clone(backup));
      window.setTimeout(() => {
        const current = state.backups.find((entry) => entry.id === backup.id);
        if (!current) return;
        current.status = 'completed';
        current.sizeBytes = Math.round((1.9 + Math.random() * 0.7) * 1024 ** 3);
        current.checksum = checksum();
        current.completedAt = nowIso();
        maybeAutoRetention(serverId);
        pushLog(serverId, 'system', 'panel', `Backup completed: ${current.fileName} · checksum verified.`);
        emitGlobal('backup.updated', clone(current));
      }, 4200);
      return json({ backup: clone(backup) }, 202);
    }

    if (sub === '/backups/settings' && method === 'PUT') {
      const payload = body as {
        retentionDays?: number;
        maxCount?: number;
        autoEnabled?: boolean;
        intervalHours?: number;
        compression?: Compression;
      };
      const autoBackup = { ...server.autoBackup };
      if (payload.retentionDays !== undefined) autoBackup.retentionDays = payload.retentionDays;
      if (payload.maxCount !== undefined) autoBackup.maxCount = payload.maxCount;
      if (payload.autoEnabled !== undefined) autoBackup.enabled = payload.autoEnabled;
      if (payload.intervalHours !== undefined) autoBackup.intervalHours = payload.intervalHours;
      if (payload.compression) autoBackup.compression = payload.compression;
      server.autoBackup = autoBackup;
      server.updatedAt = nowIso();
      addAudit('backup.settings', server.name, 'Updated retention and auto-backup policy');
      return json({ ok: true, autoBackup: clone(autoBackup) });
    }
  }

  /* Backups by ID */
  const restoreMatch = path.match(/^\/backups\/([^/]+)\/restore$/);
  if (restoreMatch && method === 'POST') {
    const backup = state.backups.find((entry) => entry.id === decodeURIComponent(restoreMatch[1]));
    if (!backup) return fail(404, 'BACKUP_NOT_FOUND', 'That backup is no longer available.');
    const server = findServer(backup.serverId);
    if (!server) return fail(404, 'SERVER_NOT_FOUND', 'Server not found');
    if (backup.status !== 'completed') {
      return fail(409, 'VALIDATION_FAILED', 'Only completed backups can be restored.');
    }
    const payload = body as { createSafetyBackup?: boolean };
    addAudit('backup.restore', server.name, `${backup.label}${payload.createSafetyBackup ? ' · safety backup first' : ''}`);
    pushLog(server.id, 'system', 'panel', `Restore started from ${backup.fileName}.`);
    const wasRunning = server.status === 'running';
    const startedAt = nowIso();
    state.restoreJobs[server.id] = {
      backupId: backup.id,
      serverId: server.id,
      label: backup.label,
      fileName: backup.fileName,
      status: 'running',
      message: null,
      startedAt,
      finishedAt: null,
    };
    emitGlobal('restore.updated', clone(state.restoreJobs[server.id]));
    if (wasRunning) {
      server.status = 'restarting';
      server.health = 'degraded';
      server.updatedAt = nowIso();
      emitGlobal('server.updated', clone(server));
      window.setTimeout(() => {
        const current = findServer(server.id);
        if (current) setServerState(current, 'running', 'healthy');
        const job = state.restoreJobs[server.id];
        if (job) {
          job.status = 'completed';
          job.message = 'Restore completed';
          job.finishedAt = nowIso();
          emitGlobal('restore.updated', clone(job));
        }
      }, 6200);
    } else {
      window.setTimeout(() => {
        const job = state.restoreJobs[server.id];
        if (job) {
          job.status = 'completed';
          job.message = 'Restore completed';
          job.finishedAt = nowIso();
          emitGlobal('restore.updated', clone(job));
        }
      }, 1800);
    }
    return json({
      ok: true,
      message: `Restore started.${payload.createSafetyBackup ? ' A safety backup was created first.' : ''}`,
    }, 202);
  }

  const downloadMatch = path.match(/^\/backups\/([^/]+)\/download$/);
  if (downloadMatch && method === 'GET') {
    const backup = state.backups.find((entry) => entry.id === decodeURIComponent(downloadMatch[1]));
    if (!backup) return fail(404, 'BACKUP_NOT_FOUND', 'That backup is no longer available.');
    const payload = `SPIFFO MOCK ARCHIVE\nfile=${backup.fileName}\nlabel=${backup.label}\nchecksum=${backup.checksum}\ncreated=${backup.createdAt}\n`;
    return new Response(new Blob([payload], { type: 'application/octet-stream' }), {
      status: 200,
      headers: {
        'Content-Type': 'application/octet-stream',
        'Content-Disposition': parseContentDisposition(backup.fileName),
      },
    });
  }

  const backupMatch = path.match(/^\/backups\/([^/]+)$/);
  if (backupMatch && method === 'DELETE') {
    const id = decodeURIComponent(backupMatch[1]);
    const backup = state.backups.find((entry) => entry.id === id);
    if (!backup) return fail(404, 'BACKUP_NOT_FOUND', 'That backup is no longer available.');
    state.backups = state.backups.filter((entry) => entry.id !== id);
    const server = findServer(backup.serverId);
    addAudit('backup.delete', server?.name ?? backup.serverId, backup.label);
    return json({ ok: true });
  }

  /* Steam */
  if (path === '/steam/workshop/search' && method === 'GET') {
    if (!state.steamConfigured) {
      return json({ items: [], total: 0, steamConfigured: false });
    }
    const q = (query.get('q') ?? '').toLowerCase();
    const page = Math.max(1, Number(query.get('page') ?? 1));
    const perPage = 8;
    const filtered = workshopCatalog.filter(
      (item) =>
        !q ||
        item.title.toLowerCase().includes(q) ||
        item.description.toLowerCase().includes(q) ||
        item.tags.some((tag) => tag.toLowerCase().includes(q)),
    );
    return json({
      items: clone(filtered.slice((page - 1) * perPage, page * perPage)),
      total: filtered.length,
      steamConfigured: true,
    });
  }

  const workshopMatch = path.match(/^\/steam\/workshop\/([^/]+)$/);
  if (workshopMatch && method === 'GET') {
    const id = decodeURIComponent(workshopMatch[1]);
    const item = workshopCatalog.find((entry) => entry.id === id);
    if (!item) {
      if (!state.steamConfigured) return fail(503, 'STEAM_NOT_CONFIGURED', 'Steam is not configured.');
      return fail(404, 'NOT_FOUND', 'That workshop item could not be found.');
    }
    return json(clone(item));
  }

  /* Dashboard, system, settings, audit */
  if (path === '/dashboard' && method === 'GET') return json(dashboard());
  if (path === '/system' && method === 'GET') return json(systemInfo());

  if (path === '/settings' && method === 'GET') return json(clone(state.settings));

  if (path === '/settings' && method === 'PUT') {
    const payload = body as {
      panelName?: string;
      steamApiKey?: string;
      timezone?: string;
      backupDefaults?: Partial<Settings['backupDefaults']>;
    };
    if (payload.panelName !== undefined) state.settings.panelName = payload.panelName.trim() || 'Spiffo Control';
    if (payload.timezone) state.settings.timezone = payload.timezone;
    if (payload.backupDefaults) {
      state.settings.backupDefaults = { ...state.settings.backupDefaults, ...payload.backupDefaults };
    }
    if (payload.steamApiKey) {
      state.steamConfigured = true;
      state.settings.steamApiKeySet = true;
    }
    state.settings.updatedAt = nowIso();
    addAudit('settings.update', 'spiffo-panel', 'Panel settings updated');
    return json(clone(state.settings));
  }

  if (path === '/audit' && method === 'GET') {
    const page = Math.max(1, Number(query.get('page') ?? 1));
    const perPage = Math.min(100, Math.max(1, Number(query.get('perPage') ?? 50)));
    const start = (page - 1) * perPage;
    return json({
      items: clone(state.audit.slice(start, start + perPage)),
      total: state.audit.length,
      page,
      perPage,
    });
  }

  return fail(404, 'NOT_FOUND', 'That endpoint does not exist.');
}

/* ------------------------------------------------------------------ */
/* Install                                                            */
/* ------------------------------------------------------------------ */

export function installMockApi(): void {
  const realFetch = window.fetch.bind(window);
  const mockFetch = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const rawUrl =
      typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
    const url = new URL(rawUrl, window.location.origin);
    if (!url.pathname.startsWith('/api/v1')) return realFetch(input, init);
    if (url.pathname.endsWith('/events')) {
      return fail(400, 'SSE_NOT_FETCHED', 'Use EventSource for event streams.');
    }

    const method = (init?.method ?? (input instanceof Request ? input.method : 'GET')).toUpperCase();
    const path = url.pathname.replace(/^\/api\/v1/, '') || '/';
    const headers = new Headers(init?.headers);
    if (input instanceof Request) {
      input.headers.forEach((value, key) => {
        if (!headers.has(key)) headers.set(key, value);
      });
    }

    let body: unknown = undefined;
    const rawBody = init?.body;
    if (typeof rawBody === 'string') {
      try {
        body = JSON.parse(rawBody);
      } catch {
        body = rawBody;
      }
    }

    const latency = 90 + Math.floor(Math.random() * 170);
    await new Promise((resolve) => window.setTimeout(resolve, latency));

    try {
      return await handleRequest(path, url.searchParams, method, body, headers);
    } catch (error) {
      console.error('[spiffo mock] request failed', error);
      return fail(500, 'INTERNAL_ERROR', 'The mock API could not complete that request.');
    }
  };

  window.fetch = mockFetch as typeof window.fetch;
  window.EventSource = MockEventSource as unknown as typeof EventSource;

  // Dev-only probe used by browser QA to exercise both SSE transport shapes.
  (window as unknown as { __SPIFFO_MOCK__?: unknown }).__SPIFFO_MOCK__ = {
    emitGlobal(type: string, payload: unknown, shape: MockSseShape = 'both') {
      for (const source of globalSources) {
        if (source.readyState === 1) source.emitEvent(type, payload, shape);
      }
    },
  };

  const style = 'background:#d4673b;color:#101515;padding:2px 6px;border-radius:2px;font-weight:700';
  console.info(
    `%c SPIFFO MOCK %c dev fixture API · sign in with admin / spiffo-admin`,
    style,
    'color:#93a398',
  );
}