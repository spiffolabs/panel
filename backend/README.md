# Spiffo Panel — Backend

Rust/Tokio control plane for Project Zomboid dedicated servers. This crate
implements every endpoint in [`../docs/API.md`](../docs/API.md) and runs against
a real Docker Engine (`SPIFFO_RUNTIME=docker`) or a fully playable simulated
runtime (`SPIFFO_RUNTIME=mock`).

## Quick start (mock demo)

```bash
cd backend
SPIFFO_RUNTIME=mock SPIFFO_DATA_DIR=./data cargo run
```

The API listens on `http://0.0.0.0:8080` under `/api/v1`. On a fresh database in
mock mode it seeds **Riverside Requiem** (slug `riverside-requiem`,
`serverName=servertest`, 5 online players, 10 known players, 3 Workshop mods,
real world files, logs and 24h of metrics). No default admin password exists:
create one with the setup wizard endpoint or set `SPIFFO_ADMIN_PASSWORD`.

```bash
curl http://127.0.0.1:8080/api/v1/health
curl http://127.0.0.1:8080/api/v1/auth/setup-status
curl -X POST http://127.0.0.1:8080/api/v1/auth/setup \
  -H 'Content-Type: application/json' \
  -d '{"username":"admin","password":"change-me-now","panelName":"Spiffo Panel"}'
# use the returned token:
curl http://127.0.0.1:8080/api/v1/servers \
  -H "Authorization: Bearer $TOKEN"
```

Set `SPIFFO_DEMO_SEED=0` to start with an empty panel. Docker mode never seeds.

## Requirements

- Rust 1.85+ (developed and tested on 1.100)
- A writable data directory (default `./data`)
- Docker Engine API for `SPIFFO_RUNTIME=docker` (socket or TCP; DinD supported)
- Linux/macOS (file permissions and `statvfs` are Unix-specific)

## Environment

| Variable | Default | Purpose |
|---|---|---|
| `SPIFFO_BIND` | `0.0.0.0:8080` | HTTP listen address |
| `SPIFFO_DATA_DIR` | `./data` | SQLite, JWT secret, worlds, backups |
| `SPIFFO_DB_URL` | `sqlite://<data>/spiffo.db?mode=rwc` | SQLx SQLite URL |
| `SPIFFO_RUNTIME` | `mock` | `mock` or `docker` |
| `SPIFFO_DOCKER_HOST` | `unix:///var/run/docker.sock` | Docker endpoint (`unix://` or `tcp://`) |
| `SPIFFO_PZ_IMAGE` | `spiffo/pz-server:latest` | Default PZ image for new servers |
| `SPIFFO_PZ_UDP_RANGE` | `16261-16300` | Published game UDP port range; game/udp pairs are allocated inside it |
| `SPIFFO_PZ_TCP_RANGE` | `27015-27040` | Published RCON TCP port range |
| `SPIFFO_RCON_HOST` | unset | Reach RCON at this host instead of the container IP (DinD/compose) |
| `SPIFFO_TRUST_PROXY` | `false` | Trust `X-Real-IP`/`X-Forwarded-For` for login throttling and audit IPs. Set `true` only behind nginx/your reverse proxy. |
| `SPIFFO_RCON_IDLE_MS` | `750` | Source RCON multipart idle window in milliseconds (100–5000) |
| `SPIFFO_STEAM_API_KEY` | unset | Steam Web API key fallback; DB key takes precedence |
| `SPIFFO_CORS_ORIGIN` | `http://localhost:5173` | Allowed SPA origin(s), comma-separated, or `*` |
| `SPIFFO_ADMIN_PASSWORD` | unset | Bootstrap `admin` if no user exists (min 8 chars) |
| `SPIFFO_DEMO_SEED` | `1` | Seed the mock demo server on a fresh DB |
| `SPIFFO_LOG` / `RUST_LOG` | `info` | Tracing filter |
| `SPIFFO_JWT_SECRET` | generated file | Optional fixed HS256 secret (>=32 chars); overrides `<data>/jwt.secret` |
| `SPIFFO_JWT_TTL_HOURS` | `168` | JWT lifetime (extra) |

`.env` is loaded automatically from the working directory. The JWT secret is
generated once into `<data>/jwt.secret` (0600); the data directory is 0700 and
the SQLite file 0600.

## Docker runtime notes

New PZ servers get a container `spiffo-pz-<slug>` and named volumes
`spiffo-pz-<slug>-data` (`/home/steam/Zomboid`), `spiffo-pz-<slug>-mods`
(workshop cache) and `spiffo-pz-<slug>-install` (`/home/steam/pz`, preserving
the SteamCMD server install across container recreation). CPU (`nano_cpus`), memory, PID limits, restart policy and
published game/RCON ports are set per server. Images are **not pulled
automatically**; pull `SPIFFO_PZ_IMAGE` ahead of time. Resource/image changes
recreate the container on the next start while preserving volumes.

Backups and config I/O use the Docker archive API:
- running container: the world is saved over RCON, then `/home/steam/Zomboid`
  is streamed as a tar archive through the Engine API;
- restore: a short-lived helper container built from the server image clears
  the data volume, then the archive is uploaded to the stopped container.
Changing env-managed values (public identity, RCON password, resources, image)
recreates the container on the next start; the data, workshop and install
volumes preserve the world, mods and SteamCMD download. Container port mappings
are owned by the panel (internal 16261/16262/27015); INI port edits are ignored
in Docker mode and reported as a warning. If Docker is unreachable,
runtime-dependent endpoints return `503 RUNTIME_UNAVAILABLE` with the standard
error envelope; the panel and `/system`, `/health` keep working.

## API notes

- Base path `/api/v1`; JSON camelCase; errors
  `{"error":{"code","message","details"}}`.
- `Authorization: Bearer <jwt>` on all protected routes. SSE uses a short-lived
  single-use `?ticket=` issued by authenticated `POST /auth/sse-ticket`
  (EventSource cannot set headers); long-lived JWTs are rejected in query
  strings.
- Setup is allowed only while no user exists. Passwords are Argon2id, min 8
  chars. Login failures are rate-limited per source+username plus a small
  process-wide ceiling (`429` + `Retry-After`). Client IP headers are ignored
  unless `SPIFFO_TRUST_PROXY=true`; otherwise the peer address is used.
- `POST /auth/logout` increments a per-user token version, invalidating every
  existing token and outstanding SSE tickets tied to the old token version.
- Logs REST returns the newest `limit` lines in chronological order plus a
  `nextCursor`; send `?before=<cursor>` to page into older history. SSE events
  are `log` (payload `LogLine`) and `ping` (`{ts}` every 15s). `sources=` and
  `level=` filter the REST history. `?ticket=` is accepted only by the two SSE
  endpoints; all other routes require the Authorization header.
- Backups are asynchronous: `POST /servers/{id}/backups` returns `202` with
  `status:"running"`; progress arrives as global SSE `backup.updated`. Downloads
  stream with `Content-Disposition: attachment`. Backup/restore/start/stop/
  restart/delete operations take a per-server lock and return `409
  OPERATION_IN_PROGRESS` while another is in flight.
- Restore stages and validates the source archive before stopping the server,
  always creates a rollback safety backup, and rolls back to it if import fails.
  It never reports success for a partial restore.
- A running server is always saved over RCON before stop/restart/backup. A save
  failure aborts the backup with a clear error; stop/restart continue after
  logging an alert so a broken RCON cannot leave a server unstoppable.
- Config uses a lossless INI parser and a SandboxVars Lua parser/writer:
  comments, order, unknown keys, booleans, numbers and quoted strings are
  preserved. Curated fields cover Network/RCON/Players/PvP/Chat/Safety/
  Vehicles/Zombies/Loot/Time/Weather/Farming/Combat; every other key is exposed
  as an `advanced` field under "Other". Raw editors are available.
- Mods write `WorkshopItems=` and `Mods=` (semicolon separated) in the INI.
  Internal PZ mod IDs are read from `mod.info` files in the workshop volume;
  clients may also supply `modIds` (map) or `items` (`[{workshopId,modId}]`) on
  add to override detection. Unknown IDs fall back to the workshop ID and are
  surfaced in the additive `warnings` array. Refresh re-resolves IDs and
  rewrites `Mods=`. Steam metadata is cached in SQLite; search and avatars need
  a Steam API key and degrade to `steamConfigured:false` without one.
- Mock console commands: `players`, `save`, `quit`, `servermsg`, `kickuser`,
  `banuser`, `unbanuser`, `setaccesslevel`, `adduser`, `removeuser`,
  `reloadoptions`, `serverinfo`, `help`; unknown commands return PZ-style error
  text.

Global SSE event shapes: `{type,payload,ts}` with
`type ∈ server.updated|backup.updated|alert|event`.

## Data layout

```
<data>/
  spiffo.db, spiffo.db-wal, spiffo.db-shm
  jwt.secret
  backups/        # *.tar.zst / *.tar.gz (0600)
  servers/<slug>/Zomboid/{Server,Saves,db,Logs}   # mock world
  tmp/             # short-lived tar staging
```

Mock worlds are real files, so backups, downloads, restores and the config
editor behave exactly like production (minus a running PZ JVM).

## Verify

```bash
cd backend
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
cargo build --release   # optional
```

`cargo test` runs:
- INI parse/write preservation and validation;
- SandboxVars parse/write with comments, quoting and nested-table preservation;
- Source RCON packet encoding, multipart decode and PZ `players` parsing;
- slug/filesystem path traversal guards, tar checksum/compression safety;
- router-level regression/integration tests: setup race and hash guard, login
  throttle/header rotation, query-token restriction, logout invalidation,
  servers/players/mods/config/logs/dashboard/system/audit, settings rollback,
  405/413 envelopes, operation locks, backup create/download/delete guards,
  restore staging and rollback, quit/start, concurrent port allocation, seed
  idempotence/startup cleanup, and a live-Docker restore-path test using
  ephemeral alpine containers/volumes.

Manual Docker smoke (light image, no PZ download):

```bash
SPIFFO_RUNTIME=docker SPIFFO_DEMO_SEED=0 \
SPIFFO_DATA_DIR=/tmp/spiffo-docker SPIFFO_BIND=127.0.0.1:18084 \
cargo run
# create a server with {"name":"Probe","image":"alpine:3.22"}
```

## Known MVP limits

- Single admin (the data model has a role field but no user-management API).
- Logs, metrics and login throttling are in-memory and reset on restart; backups,
  servers, players, mods, settings and audit persist in SQLite.
- Docker disk usage reports the container writable layer; volume usage is not
  periodically measured.
- PZ whitelist is read from `Server/whitelist.txt` into the DB; panel whitelist
  edits write Steam IDs back. Ban reasons are panel-side metadata on top of RCON
  `banuser`.
- When no `mod.info` or hint is available, new Workshop entries fall back to
  the Workshop ID with a visible warning; the three seeded demo mods and the
  mock demo have curated IDs.
- Restore keeps a rollback safety backup; `createSafetyBackup:false` removes it
  after a successful restore.