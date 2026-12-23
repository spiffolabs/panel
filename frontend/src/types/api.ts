/**
 * Typed mirror of docs/API.md (v1). This file is the frontend's contract.
 * Keep field names exactly as the API returns them.
 */

export type UUID = string;
export type IsoDate = string;

/* ------------------------------------------------------------------ */
/* Health & auth                                                       */
/* ------------------------------------------------------------------ */

export interface Health {
  status: 'ok';
  version: string;
  uptimeSec: number;
  runtime: string;
}

export interface SetupStatus {
  needsSetup: boolean;
}

export interface User {
  id: string;
  username: string;
  role: 'admin';
  createdAt: IsoDate;
}

export interface SetupPayload {
  username: string;
  password: string;
  panelName?: string;
}

export interface LoginPayload {
  username: string;
  password: string;
}

export interface AuthResponse {
  token: string;
  user: User;
}

/* ------------------------------------------------------------------ */
/* Servers                                                             */
/* ------------------------------------------------------------------ */

export type ServerStatus =
  | 'running'
  | 'stopped'
  | 'starting'
  | 'stopping'
  | 'restarting'
  | 'error';

export type ServerHealth = 'healthy' | 'degraded' | 'unhealthy' | 'unknown';
export type ServerAction = 'start' | 'stop' | 'restart' | 'save' | 'quit';
export type RuntimeKind = 'docker' | 'mock';
export type Compression = 'zstd' | 'gzip';

export interface ServerGame {
  serverName: string;
  publicName: string;
  port: number;
  udpPort: number;
  rconPort: number;
  maxPlayers: number;
  playersOnline: number;
  mapName: string;
  version: string;
  pvp: boolean;
  passwordProtected: boolean;
  modsCount: number;
}

export interface ServerResources {
  cpuCores: number;
  memoryMb: number;
  diskGb: number;
}

export interface AutoBackup {
  enabled: boolean;
  intervalHours: number;
  retentionDays: number;
  maxCount: number;
  compression: Compression;
}

export interface AutoRestart {
  enabled: boolean;
  dailyAt: string;
  saveFirst: boolean;
}

export interface Server {
  id: UUID;
  name: string;
  slug: string;
  description: string;
  runtime: RuntimeKind;
  containerName: string;
  image: string;
  status: ServerStatus;
  health: ServerHealth;
  game: ServerGame;
  resources: ServerResources;
  autoBackup: AutoBackup;
  autoRestart: AutoRestart;
  createdAt: IsoDate;
  updatedAt: IsoDate;
  lastStartedAt: IsoDate | null;
}

export interface CreateServer {
  name: string;
  description?: string;
  slug?: string;
  image?: string;
  serverName?: string;
  publicName?: string;
  ports?: { port?: number; udpPort?: number; rconPort?: number };
  resources?: Partial<ServerResources>;
  autoBackup?: Partial<AutoBackup>;
  autoRestart?: Partial<AutoRestart>;
}

export type UpdateServer = Partial<
  Pick<Server, 'name' | 'description' | 'resources' | 'autoBackup' | 'autoRestart'>
> & {
  image?: string;
  publicName?: string;
};

export interface Stats {
  cpuPercent: number;
  memoryUsedMb: number;
  memoryLimitMb: number;
  diskUsedGb: number;
  diskLimitGb: number;
  uptimeSec: number;
  networkRxMb: number;
  networkTxMb: number;
  playersOnline: number;
  sampledAt: IsoDate;
}

export interface MetricPoint {
  ts: IsoDate;
  cpuPercent: number;
  memoryUsedMb: number;
  playersOnline: number;
}

export interface Metrics extends Stats {
  history: MetricPoint[];
}

export interface HistoryPoint {
  ts: IsoDate;
  cpuPercent: number;
  memoryMb: number;
  playersOnline: number;
  diskGb: number;
}

export type HealthCheckStatus = 'pass' | 'warn' | 'fail' | 'unknown';

export interface HealthCheck {
  key: string;
  label: string;
  status: HealthCheckStatus;
  message: string;
  latencyMs?: number | null;
}

export interface ServerDetail {
  server: Server;
  stats: Stats;
  health: HealthCheck[];
}

export interface ActionResponse {
  ok: boolean;
  message: string;
  server: Server;
}

/* ------------------------------------------------------------------ */
/* Logs & console                                                      */
/* ------------------------------------------------------------------ */

export type LogLevel = 'debug' | 'info' | 'warn' | 'error' | 'chat' | 'admin' | 'system';
export type LogSource = 'server' | 'rcon' | 'panel';

export interface LogLine {
  id: number;
  ts: IsoDate;
  level: LogLevel;
  source: LogSource;
  message: string;
  serverId?: string;
}

export interface LogsResponse {
  items: LogLine[];
  nextCursor: string | null;
}

export interface ConsoleResponse {
  ok: boolean;
  output: string;
  lines: LogLine[];
}

/* ------------------------------------------------------------------ */
/* Players                                                             */
/* ------------------------------------------------------------------ */

export type PlayerAccessLevel = 'admin' | 'moderator' | 'user' | 'banned';
export type PlayerAction =
  | 'kick'
  | 'ban'
  | 'unban'
  | 'whitelist_add'
  | 'whitelist_remove'
  | 'make_admin'
  | 'remove_admin';

export interface PlayerPosition {
  x: number;
  y: number;
  z: number;
}

export interface Player {
  steamId: string;
  name: string;
  username: string | null;
  online: boolean;
  accessLevel: PlayerAccessLevel;
  banned: boolean;
  whitelisted: boolean;
  lastSeen: IsoDate | null;
  joinedAt: IsoDate | null;
  playtimeSec: number;
  steamAvatarUrl: string | null;
  ip: string | null;
  position: PlayerPosition | null;
  profession: string | null;
  traits: string[];
}

export interface PlayersResponse {
  items: Player[];
  total: number;
  page: number;
  perPage: number;
}

export interface PlayerActionPayload {
  action: PlayerAction;
  reason?: string;
  message?: string;
}

export interface PlayerActionResponse {
  ok: boolean;
  message: string;
  player: Player;
}

/* ------------------------------------------------------------------ */
/* Mods                                                                */
/* ------------------------------------------------------------------ */

export interface Mod {
  workshopId: string;
  modId: string;
  name: string;
  author: string;
  description: string;
  previewUrl: string | null;
  version: string;
  enabled: boolean;
  order: number;
  sizeBytes: number | null;
  updatedAt: IsoDate | null;
}

export interface ModsResponse {
  items: Mod[];
  restartRequired: boolean;
  steamConfigured: boolean;
}

export interface ModAddResponse {
  items: Mod[];
  added: number;
  restartRequired: boolean;
  /** Non-fatal metadata warnings (for example unresolved workshop IDs). */
  warnings?: string[];
}

export interface ModRemoveResponse {
  items: Mod[];
  restartRequired: boolean;
}

export interface ModRefreshResponse {
  items: Mod[];
  updated: number;
  /** Non-fatal metadata warnings (for example unresolved workshop IDs). */
  warnings?: string[];
}

export interface WorkshopItem {
  id: string;
  title: string;
  description: string;
  previewUrl: string | null;
  creator: string;
  subscriptions: number;
  fileSize: number;
  updatedAt: IsoDate;
  tags: string[];
}

export interface WorkshopSearchResponse {
  items: WorkshopItem[];
  total: number;
  steamConfigured: boolean;
}

/* ------------------------------------------------------------------ */
/* Configuration                                                       */
/* ------------------------------------------------------------------ */

export type ConfigValue = string | number | boolean;
export type ConfigFieldType = 'string' | 'number' | 'boolean' | 'enum' | 'list' | 'multiline';

export interface ConfigField {
  key: string;
  label: string;
  type: ConfigFieldType;
  value: ConfigValue;
  category: string;
  description: string;
  min?: number;
  max?: number;
  options?: string[];
  unit?: string;
  advanced: boolean;
  group?: string;
}

export interface ConfigFile {
  file: 'ini' | 'sandbox';
  path: string;
  raw: string;
  values: Record<string, ConfigValue>;
  fields: ConfigField[];
}

export interface ConfigResponse {
  ini: ConfigFile;
  sandbox: ConfigFile;
  restartRequired: boolean;
  preset: string | null;
}

export interface ConfigUpdatePayload {
  ini?: Record<string, ConfigValue>;
  sandbox?: Record<string, ConfigValue>;
  rawIni?: string;
  rawSandbox?: string;
  restart?: boolean;
}

export interface ConfigUpdateResponse {
  ok: boolean;
  restartRequired: boolean;
  warnings: string[];
  ini: ConfigFile;
  sandbox: ConfigFile;
}

export interface ConfigValidationError {
  field: string;
  message: string;
}

export interface ConfigValidateResponse {
  valid: boolean;
  errors: ConfigValidationError[];
}

export interface RawConfigResponse {
  file: 'ini' | 'sandbox';
  content: string;
}

/* ------------------------------------------------------------------ */
/* Backups                                                             */
/* ------------------------------------------------------------------ */

export type BackupStatus = 'running' | 'completed' | 'failed';

export interface Backup {
  id: UUID;
  serverId: UUID;
  label: string;
  fileName: string;
  sizeBytes: number;
  compression: Compression;
  status: BackupStatus;
  includesWorld: boolean;
  checksum: string | null;
  error: string | null;
  createdAt: IsoDate;
  completedAt: IsoDate | null;
}

export interface BackupsResponse {
  items: Backup[];
  retention: { days: number; maxCount: number };
  totalSizeBytes: number;
}

export interface CreateBackupPayload {
  label?: string;
  saveFirst?: boolean;
  compression?: Compression;
}

export interface BackupSettingsPayload {
  retentionDays: number;
  maxCount: number;
  autoEnabled?: boolean;
  intervalHours?: number;
  compression?: Compression;
}

export interface BackupSettingsResponse {
  ok: boolean;
  autoBackup: AutoBackup;
}

export interface RestoreJob {
  backupId: UUID;
  serverId: UUID;
  label: string;
  fileName: string;
  status: 'running' | 'completed' | 'failed';
  message: string | null;
  startedAt: IsoDate;
  finishedAt: IsoDate | null;
}

export interface RestoreStatusResponse {
  job: RestoreJob | null;
}

/* ------------------------------------------------------------------ */
/* Dashboard, events, system, audit                                    */
/* ------------------------------------------------------------------ */

export interface Alert {
  id: string;
  severity: 'info' | 'warning' | 'critical';
  title: string;
  message: string;
  ts: IsoDate;
  serverId?: string;
}

export interface AuditEvent {
  id: string;
  ts: IsoDate;
  actor: string;
  action: string;
  target: string;
  status: 'success' | 'failure';
  details: string | null;
  ip: string | null;
}

export interface DashboardServer extends Server {
  stats: Stats;
}

export interface Dashboard {
  totals: {
    servers: number;
    running: number;
    playersOnline: number;
    backupsSizeBytes: number;
    cpuPercent: number;
    memoryUsedMb: number;
  };
  servers: DashboardServer[];
  alerts: Alert[];
  recent: AuditEvent[];
  system: {
    version: string;
    runtime: string;
    steamConfigured: boolean;
    dockerAvailable: boolean;
    uptimeSec: number;
  };
}

export interface SystemInfo {
  version: string;
  runtime: string;
  uptimeSec: number;
  docker: {
    available: boolean;
    host: string;
    serverVersion: string | null;
    isDind: boolean;
    containers: number;
    limits: { cpuCores: number | null; memoryMb: number | null };
  };
  storage: {
    dataDir: string;
    freeGb: number;
    totalGb: number;
    backupsGb: number;
  };
  steam: { configured: boolean };
}

export interface Settings {
  panelName: string;
  timezone: string;
  steamApiKeySet: boolean;
  backupDefaults: {
    retentionDays: number;
    maxCount: number;
    compression: Compression;
    intervalHours: number;
  };
  updatedAt: IsoDate;
}

export interface UpdateSettingsPayload {
  panelName?: string;
  steamApiKey?: string;
  timezone?: string;
  backupDefaults?: Partial<Settings['backupDefaults']>;
}

export interface AuditResponse {
  items: AuditEvent[];
  total: number;
  page: number;
  perPage: number;
}

export type GlobalEventType = 'server.updated' | 'backup.updated' | 'alert' | 'event';

export interface GlobalEvent {
  type: GlobalEventType;
  payload: unknown;
  ts: IsoDate;
}

export interface GlobalEventEnvelope {
  type: GlobalEventType;
  payload: unknown;
  ts: IsoDate;
}

/* ------------------------------------------------------------------ */
/* Errors                                                              */
/* ------------------------------------------------------------------ */

export interface ApiErrorBody {
  error: {
    code: string;
    message: string;
    details?: unknown;
  };
}