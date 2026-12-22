# Spiffo Panel — Architecture (MVP)

Spiffo Panel is a self-hosted control plane for Project Zomboid dedicated servers.
It is a monorepo with a Rust/Tokio backend, a Vue 3 SPA and a Docker-based runtime.

```
┌─────────────────────────────────────────────────────────────┐
│ Browser (Vue 3 + TS + Tailwind, served by nginx)            │
│  REST /api/v1  +  SSE live streams                          │
└──────────────────────────────┬──────────────────────────────┘
                               │
┌──────────────────────────────▼──────────────────────────────┐
│ spiffo-api (Rust, Axum on Tokio)                            │
│  auth · servers · console/logs · players · mods · config    │
│  backups · dashboard · system · audit · scheduler           │
│  SQLite (panel state)                                       │
│  Runtime trait ──► DockerRuntime (bollard) | MockRuntime     │
│  RCON client (Source RCON over TCP)                         │
└───────────────┬─────────────────────────────┬───────────────┘
                │ Docker API                  │ Steam Web API
┌───────────────▼──────────────┐   ┌──────────▼──────────────┐
│ DinD (docker:29-dind)        │   │ api.steampowered.com    │
│  └─ spiffo-pz-<slug>         │   │ workshop metadata,      │
│     Project Zomboid server   │   │ avatars                 │
│     volumes: world, mods     │   └─────────────────────────┘
└──────────────────────────────┘
```

## Key decisions

1. **Tokio + Axum.** Single async binary. SQLx/SQLite for panel state (users,
   servers, backups, audit, settings). No external DB required for MVP.
2. **Runtime abstraction.** `Runtime` trait with two implementations:
   - `DockerRuntime` — real containers via Bollard (Docker Engine API).
   - `MockRuntime` — deterministic demo/heartbeat simulator used when Docker is
     unavailable and for local development/tests. The whole panel is usable in
     mock mode, including real backup archives of a seeded world folder.
   Selected with `SPIFFO_RUNTIME=mock|docker`. The binary defaults to `mock` for
   local development; the production Compose stack explicitly sets `docker`.
3. **Docker-in-Docker (default)** or host socket (advanced). Installer supports
   both. DinD gets hard CPU/RAM/PID limits and a named storage volume; PZ servers
   get per-container limits on top. The DinD daemon listens only on a unix socket
   shared with a socat proxy on an internal-only Compose network; the API reaches
   it there. PZ containers run inside DinD and cannot reach the Docker API. Only
   UDP game ports are published to the host; RCON stays on an internal network.
4. **RCON is the source of truth for actions.** Save, quit, players, kick, ban,
   whitelist and broadcasts go through Source RCON. Save-before-stop/restart is
   mandatory. Stop sequence: `save` → wait → `quit` → graceful container stop →
   force kill fallback with timeout.
5. **Backups are real archives.** `tar` + `zstd` (default) or `gzip`, checksummed,
   with retention policy. Server is saved over RCON before backup. Restore always
   stops the server and creates a safety backup first.
6. **Logs.** Per-server in-memory ring buffer + broadcast channel + SSE. Docker
   container stdout and RCON responses are normalized into `LogLine`s with a
   level. Mock mode generates believable activity. Recent history is served over
   REST; live tail over SSE.
7. **Config.** Full read/write of `servertest.ini` and `SandboxVars.lua`:
   generic parser preserves every key, plus curated metadata (labels, categories,
   types, bounds) for common fields. Raw editor included. Unknown keys remain
   editable under "Advanced".
8. **Steam.** `ISteamRemoteStorage/GetPublishedFileDetails` (no key) for workshop
   IDs; `IPublishedFileService/QueryFiles` and `ISteamUser/GetPlayerSummaries`
   when an API key is configured. Degrades gracefully without a key.
9. **Auth.** Single-admin bootstrap via setup wizard, Argon2id password hash,
   HS256 JWT. SSE uses a one-time 60s `?ticket=` obtained from an authenticated
   `/auth/sse-ticket` call because EventSource cannot send headers; long-lived
   JWTs are rejected in query strings. Login rate-limited. All mutating actions
   audited.
10. **Scheduler.** One Tokio interval task checks due auto-backups and scheduled
    restarts (server-local cron subset: daily `HH:MM`), always saves first.

## Repository layout

```
backend/            Rust crate (axum, sqlx, bollard, ...)
frontend/           Vue 3 + Vite + TS + Tailwind SPA
deploy/             nginx, PZ image, dind bootstrap
docs/               architecture, API contract, design system
docker-compose.yml  production compose (api, web, dind profile)
install.sh          one-command, colored, transparent installer
```

## Runtime modes

| Mode | When | Behaviour |
|---|---|---|
| `mock` | dev, CI, demo, no Docker | Simulated PZ server, real backups/config/log pipeline |
| `docker` | production | Bollard-managed PZ containers inside DinD or host socket |

`SPIFFO_RUNTIME=docker` with an unreachable Docker socket must return clean 503s,
not crash. `/api/v1/system` exposes Docker/Steam/disk diagnostics.

## Data & volumes

- `spiffo-data` → `/data` (SQLite, JWT secret, panel files)
- `spiffo-backups` → `/data/backups` (compressed archives)
- `dind-storage` → `/var/lib/docker` inside DinD (PZ images, world volumes)
- PZ world data lives in Docker named volumes `spiffo-pz-<slug>-data` and
  `spiffo-pz-<slug>-mods`; backups read through a temporary bind/mount or via
  `docker cp`-equivalent archive API.

For the MVP, backups copy from the mounted world path when available. In DinD,
the backend asks the Docker API for the volume mountpoint through a short-lived
helper container (`alpine tar`) piped back over the API — never assumes host
paths. Documented fallback: archive via container exec stream.

## Ports

- Panel: `8080` (configurable) → nginx → API `:8080` internal.
- PZ game: UDP `16261–16300` published by DinD.
- PZ RCON: TCP `27015–27040` internal to DinD (`dind-rcon` network in DinD mode);
  not published to the host. Socket mode requires firewall rules for the host
  RCON range (see `docs/DEVOPS.md`).
- Configurable in `.env`; installer validates collisions.

## Non-goals (MVP)

- Multi-user RBAC (single admin; data model ready for more).
- Steam login / ownership verification.
- Cluster/multi-host orchestration.
- Automatic PZ game-version upgrades (manual image update documented).