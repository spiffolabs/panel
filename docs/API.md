# Spiffo Panel — HTTP API contract (v1)

This file is the **single source of truth** for backend and frontend. Do not
invent endpoints or rename fields. JSON is camelCase. Times are ISO-8601 UTC.
IDs are UUID strings. Errors use one shape:

```json
{ "error": { "code": "SERVER_NOT_FOUND", "message": "Server not found", "details": null } }
```

Auth: `Authorization: Bearer <jwt>` on every protected route (all except health,
setup, login). EventSource cannot send headers, so SSE clients first call
`POST /auth/sse-ticket` and pass the returned single-use `?ticket=` (60s TTL) to
the stream endpoint. Long-lived JWTs are never accepted in query strings.
Every mutating action writes an audit event.

Public base path: `/api/v1`.

---

## Health & auth

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/health` | — | `{status:"ok", version, uptimeSec, runtime}` |
| GET | `/auth/setup-status` | — | `{needsSetup:boolean}` |
| POST | `/auth/setup` | `{username,password,panelName?}` | `{token,user}` |
| POST | `/auth/login` | `{username,password}` | `{token,user}` |
| GET | `/auth/me` | — | `{user}` |
| POST | `/auth/logout` | — | `{ok:true}` |
| POST | `/auth/sse-ticket` | — | `{ticket,expiresIn}` |

`user = {id, username, role:"admin", createdAt}`.
Setup only succeeds when no user exists, otherwise 409. Password min 8 chars.
Login failures are rate-limited (429 with `Retry-After`).

## Servers

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers` | — | `{items:[Server]}` |
| POST | `/servers` | `CreateServer` | `Server` (201) |
| GET | `/servers/:id` | — | `{server:Server, stats:Stats, health:[HealthCheck]}` |
| PATCH | `/servers/:id` | `UpdateServer` | `Server` |
| DELETE | `/servers/:id` | — | `{ok:true}` |
| POST | `/servers/:id/actions` | `{action}` | `{ok,message,server:Server}` |
| GET | `/servers/:id/metrics` | — | `Metrics` |
| GET | `/servers/:id/history?range=1h\|24h` | — | `{points:[{ts,cpuPercent,memoryMb,playersOnline,diskGb}]}` |

`action ∈ start|stop|restart|save|quit`. Stop/restart save the world first.
`DELETE` requires the server to be stopped (or `?force=true`).

If the configured Docker daemon is unreachable, server detail/actions return a
clean `503` error envelope (`DOCKER_UNAVAILABLE`); they never return fake stats.

```ts
Server = {
  id: string; name: string; slug: string; description: string;
  runtime: "docker" | "mock";
  containerName: string; image: string;
  status: "running"|"stopped"|"starting"|"stopping"|"restarting"|"error";
  health: "healthy"|"degraded"|"unhealthy"|"unknown";
  game: { serverName: string; publicName: string; port: number; udpPort: number;
          rconPort: number; maxPlayers: number; playersOnline: number;
          mapName: string; version: string; pvp: boolean; passwordProtected: boolean;
          modsCount: number };
  resources: { cpuCores: number; memoryMb: number; diskGb: number };
  autoBackup: { enabled: boolean; intervalHours: number; retentionDays: number;
                maxCount: number; compression: "zstd"|"gzip" };
  autoRestart: { enabled: boolean; dailyAt: string /* "04:30" UTC */; saveFirst: boolean };
  createdAt: string; updatedAt: string; lastStartedAt: string|null;
}

CreateServer = {
  name: string; description?: string; slug?: string;
  image?: string; serverName?: string; publicName?: string;
  ports?: { port?: number; udpPort?: number; rconPort?: number };
  resources?: { cpuCores?: number; memoryMb?: number; diskGb?: number };
  autoBackup?: Partial<Server["autoBackup"]>;
  autoRestart?: Partial<Server["autoRestart"]>;
}

UpdateServer = Partial<Pick<Server,"name"|"description"|"resources"|"autoBackup"|"autoRestart">> & {
  image?: string; publicName?: string;
}

Stats = { cpuPercent: number; memoryUsedMb: number; memoryLimitMb: number;
  diskUsedGb: number; diskLimitGb: number; uptimeSec: number;
  networkRxMb: number; networkTxMb: number; playersOnline: number; sampledAt: string }

Metrics = Stats & { history: [{ts,cpuPercent,memoryUsedMb,playersOnline}] }

HealthCheck = { key: string; label: string; status: "pass"|"warn"|"fail"|"unknown";
  message: string; latencyMs?: number|null }
```

Health checks: `container`, `rcon`, `save`, `disk`, `backups`, `steam`.
Mock runtime reports plausible values and supports every action.

## Logs & console

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers/:id/logs?limit=200&before=<cursor>&level=info,warn&sources=server,rcon,panel&search=` | — | `{items:[LogLine], nextCursor:string|null}` |
| GET | `/servers/:id/logs/stream?ticket=` | — | SSE stream |
| DELETE | `/servers/:id/logs` | — | `{ok:true}` (clears history, not Docker logs) |
| POST | `/servers/:id/console` | `{command}` | `{ok, output, lines:[LogLine]}` |

```ts
LogLine = { id: number; ts: string;
  level: "debug"|"info"|"warn"|"error"|"chat"|"admin"|"system";
  source: "server"|"rcon"|"panel";
  message: string; serverId?: string }
```

SSE events: `event: log` data `LogLine`; `event: ping` data `{ts}` every 15s.
Buffer keeps the last 2000 lines per server. `console` writes `source:"panel"`.

## Players

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers/:id/players?search=&online=true&page=1&perPage=50&sort=name\|lastSeen` | — | `{items:[Player],total,page,perPage}` |
| GET | `/servers/:id/players/:steamId` | — | `Player` |
| POST | `/servers/:id/players/:steamId/action` | `{action,reason?,message?}` | `{ok,message,player:Player}` |
| POST | `/servers/:id/broadcast` | `{message}` | `{ok,message}` |

`action ∈ kick|ban|unban|whitelist_add|whitelist_remove|make_admin|remove_admin`.
Kick/ban accept optional `reason` and `message` (shown to the player).

```ts
Player = { steamId: string; name: string; username: string|null; online: boolean;
  accessLevel: "admin"|"moderator"|"user"|"banned"; banned: boolean;
  whitelisted: boolean; lastSeen: string|null; joinedAt: string|null;
  playtimeSec: number; steamAvatarUrl: string|null; ip: string|null;
  position: {x:number,y:number,z:number}|null;
  profession: string|null; traits: string[] }
```

Online players come from RCON `players`. Known players, whitelist and bans are
persisted in the panel DB and imported from server data files when present (MVP:
RCON actions are authoritative; file import is best-effort). Mock mode serves
8–12 believable players.

## Mods (Steam Workshop)

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers/:id/mods` | — | `{items:[Mod],restartRequired:boolean,steamConfigured:boolean}` |
| POST | `/servers/:id/mods` | `{workshopIds:[string], modIds?:Record<string,string>}` | `{items:[Mod],added:number,restartRequired,warnings:[string]}` |
| PATCH | `/servers/:id/mods/:workshopId` | `{enabled:boolean}` | `{items:[Mod],restartRequired,warnings:[string]}` |
| DELETE | `/servers/:id/mods/:workshopId` | — | `{items:[Mod],restartRequired}` |
| PUT | `/servers/:id/mods` | `{workshopIds:[string]}` | `{items:[Mod],restartRequired}` (full order) |
| POST | `/servers/:id/mods/refresh` | — | `{items:[Mod],updated:number,warnings:[string]}` |
| GET | `/steam/workshop/search?q=&page=1` | — | `{items:[WorkshopItem],total,steamConfigured}` |
| GET | `/steam/workshop/:id` | — | `WorkshopItem` |

```ts
Mod = { workshopId: string; modId: string; name: string; author: string;
  description: string; previewUrl: string|null; version: string;
  enabled: boolean; order: number; sizeBytes: number|null;
  updatedAt: string|null }
WorkshopItem = { id: string; title: string; description: string;
  previewUrl: string|null; creator: string; subscriptions: number;
  fileSize: number; updatedAt: string; tags: string[] }
```

Adding mods, enabling/disabling a mod, or changing the order updates
`WorkshopItems=` and `Mods=` in the INI, keeps the mod's enabled state in the
panel DB, and flags `restartRequired` when the server is running. Steam metadata fetch failure is non-fatal: fall back to the
ID as name and keep the entry. The internal `Mods=` ID is resolved from
`mod.info` on the server volume or an optional `modIds` hint; if it cannot be
resolved, the workshop ID is used and a human-readable `warnings` entry is
returned. Search without a Steam key returns `steamConfigured:false` and an
empty list (frontend explains how to add a key).

## Configuration

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers/:id/config` | — | `{ini:ConfigFile, sandbox:ConfigFile, restartRequired:boolean, preset:string|null}` |
| PUT | `/servers/:id/config` | `{ini?:object, sandbox?:object, rawIni?:string, rawSandbox?:string, restart?:boolean}` | `{ok,restartRequired,warnings:[string],ini:ConfigFile,sandbox:ConfigFile}` |
| POST | `/servers/:id/config/validate` | `{ini?:object,sandbox?:object}` | `{valid,errors:[{field,message}]}` |
| GET | `/servers/:id/config/raw?file=ini\|sandbox` | — | `{file,content}` |
| PUT | `/servers/:id/config/raw` | `{file,content}` | `{ok,restartRequired}` |

```ts
ConfigFile = { file: "ini"|"sandbox"; path: string; raw: string;
  values: Record<string, string|number|boolean>;
  fields: [ConfigField] }
ConfigField = { key: string; label: string;
  type: "string"|"number"|"boolean"|"enum"|"list"|"multiline";
  value: string|number|boolean; category: string; description: string;
  min?: number; max?: number; options?: string[]; unit?: string;
  advanced: boolean; group?: string }
```

INI keys are written as `Key=value`; surrounding whitespace is trimmed while
comments and ordering are preserved (a verbatim mode is not part of the MVP).
Sandbox values live in
`<serverName>_SandboxVars.lua`; numbers/booleans/strings are supported, comments
preserved. Curated metadata for common PZ fields (Network, RCON, Players, PvP,
Chat, Safety, Vehicles, Zombies, Loot, Time, Weather, Farming, Combat); every
other key is exposed as `advanced` under "Other" so nothing is hidden.

## Backups

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/servers/:id/backups` | — | `{items:[Backup],retention:{days,maxCount},totalSizeBytes}` |
| POST | `/servers/:id/backups` | `{label?,saveFirst?:boolean /* default true */,compression?:"zstd"\|"gzip"}` | `{backup:Backup}` (202) |
| PUT | `/servers/:id/backups/settings` | `{retentionDays,maxCount,autoEnabled?,intervalHours?,compression?}` | `{ok,autoBackup}` |
| POST | `/backups/:id/restore` | `{createSafetyBackup?:true}` | `{ok,message}` (202) |
| GET | `/servers/:id/restore/status` | — | `{job: RestoreJob|null}` |
| DELETE | `/backups/:id` | — | `{ok:true}` |
| GET | `/backups/:id/download` | — | `application/octet-stream` |

```ts
Backup = { id: string; serverId: string; label: string; fileName: string;
  sizeBytes: number; compression: "zstd"|"gzip"; status: "running"|"completed"|"failed";
  includesWorld: boolean; checksum: string|null; error: string|null;
  createdAt: string; completedAt: string|null }
```

Restore jobs expose their real terminal state through `/servers/:id/restore/status`
(`status: running|completed|failed`) and `restore.updated` SSE events.
Backups are async: return 202 with `status:"running"`, then SSE global event
`backup.updated` with the final `Backup`. Download sets
`Content-Disposition: attachment`. Restore stops the server, creates a safety
backup, replaces world data, restarts if it was running. Auto-retention applies
after each successful backup. Safety backups are pinned outside the ordinary
retention quota (bounded by a separate cap); running backups cannot be deleted.

## Dashboard, events, system, audit

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/dashboard` | — | `Dashboard` |
| GET | `/events?ticket=` | — | SSE global events |
| GET | `/system` | — | `SystemInfo` |
| GET | `/settings` | — | `Settings` |
| PUT | `/settings` | `{panelName?, steamApiKey?, timezone?, backupDefaults?}` | `Settings` |
| GET | `/audit?page=1&perPage=50` | — | `{items:[AuditEvent],total,page,perPage}` |

```ts
Dashboard = { totals: { servers:number; running:number; playersOnline:number;
    backupsSizeBytes:number; cpuPercent:number; memoryUsedMb:number };
  servers: [Server & { stats: Stats }];
  alerts: [Alert]; recent: [AuditEvent];
  system: { version:string; runtime:string; steamConfigured:boolean;
            dockerAvailable:boolean; uptimeSec:number } }
Alert = { id:string; severity:"info"|"warning"|"critical"; title:string;
  message:string; ts:string; serverId?:string }
SystemInfo = { version:string; runtime:string; uptimeSec:number;
  docker: { available:boolean; host:string; serverVersion:string|null;
            isDind:boolean; containers:number;
            limits:{cpuCores:number|null,memoryMb:number|null} };
  storage: { dataDir:string; freeGb:number; totalGb:number; backupsGb:number };
  steam: { configured:boolean } }
Settings = { panelName:string; timezone:string; steamApiKeySet:boolean;
  backupDefaults:{retentionDays:number, maxCount:number,
                  compression:"zstd"|"gzip", intervalHours:number};
  updatedAt:string }
AuditEvent = { id:string; ts:string; actor:string; action:string; target:string;
  status:"success"|"failure"; details:string|null; ip:string|null }
```

Global SSE events: `log` is not included; use per-server stream. Emit **named**
events `event: server.updated|backup.updated|alert|event` whose data is
`{type,payload,ts}`. Clients should also tolerate unnamed `data:` frames carrying
the same envelope (defensive parsing), and dedupe. Heartbeat `event: ping` every
15s.

## Mock mode requirements

With `SPIFFO_RUNTIME=mock` and a fresh DB:
- seed one server named **"Riverside Requiem"** (`slug: riverside-requiem`,
  `serverName: servertest`, status running, health healthy, ~5 players online);
- generate logs every 2–5s (join/leave, loot, zeds, weather, RCON lines, chat);
- produce metrics history and plausible health checks;
- seed 10 players, 3 workshop mods (real PZ workshop IDs: 2169435993
  "Craft Helper", 2616986064 "More Traits", 2897447222 "Filibuster Rhymes'
  Used Cars" — verify/fallback names);
- create a mock world folder inside the data dir so backups produce real
  archives that can be downloaded and restored;
- console commands return believable output (`players`, `save`, `servermsg`,
  `kickuser`, `banuser`, `unbanuser`, `help`, unknown → error text).

The mock must be deterministic enough for tests but feel alive in the UI.

## Environment variables (backend)

```
SPIFFO_BIND=0.0.0.0:8080
SPIFFO_DATA_DIR=/data
SPIFFO_DB_URL=sqlite:///data/spiffo.db?mode=rwc
SPIFFO_RUNTIME=mock|docker
SPIFFO_DOCKER_HOST=unix:///var/run/docker.sock | tcp://dockerproxy:2375
SPIFFO_PZ_IMAGE=spiffo/pz-server:latest
SPIFFO_RCON_HOST=127.0.0.1              # dind in compose-dind mode
SPIFFO_STEAM_API_KEY=                    # optional
SPIFFO_CORS_ORIGIN=http://localhost:5173
SPIFFO_ADMIN_PASSWORD=                   # optional bootstrap; else setup wizard
SPIFFO_JWT_TTL_HOURS=168                 # token lifetime
SPIFFO_TRUST_PROXY=false                 # true behind the shipped nginx
SPIFFO_DEMO_SEED=1                       # seed mock server when empty
SPIFFO_LOG=info
RUST_LOG=info,spiffo_api=debug
```