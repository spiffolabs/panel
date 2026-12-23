<div align="center">

<img src="docs/assets/spiffo-panel-logo.svg" alt="Spiffo Panel" width="340" />

# SPIFFO PANEL

**Your server. Your rules. No surprises.**

A self-hosted control plane for Project Zomboid dedicated servers.
Rust + Tokio backend · Vue 3 + TypeScript UI · Docker-in-Docker runtime.

`RCON` · `Live logs` · `Players` · `Steam Workshop` · `Full config` · `Compressed backups` · `Hard resource limits`

[![GitHub stars](https://img.shields.io/github/stars/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=812d32)](https://github.com/spiffolabs/panel/stargazers)
[![GitHub forks](https://img.shields.io/github/forks/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=c85b35)](https://github.com/spiffolabs/panel/forks)
[![GitHub issues](https://img.shields.io/github/issues/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=d8aa54)](https://github.com/spiffolabs/panel/issues)
[![Last commit](https://img.shields.io/github/last-commit/spiffolabs/panel/master?style=for-the-badge&logo=github&labelColor=0d1111&color=788d4e)](https://github.com/spiffolabs/panel/commits/master)

[![Rust](https://img.shields.io/badge/Rust-Axum%20%2B%20Tokio-0d1111?style=for-the-badge&logo=rust&logoColor=f4f0e5&labelColor=0d1111&color=c85b35)](#runtime-modes)
[![Vue 3](https://img.shields.io/badge/Vue-3%20%2B%20TypeScript-0d1111?style=for-the-badge&logo=vuedotjs&logoColor=4fc08d&labelColor=0d1111&color=42b883)](#development)
[![Docker](https://img.shields.io/badge/Docker-DinD%20runtime-0d1111?style=for-the-badge&logo=docker&logoColor=white&labelColor=0d1111&color=2496ed)](#runtime-modes)
[![SQLite](https://img.shields.io/badge/Database-SQLite-0d1111?style=for-the-badge&logo=sqlite&logoColor=white&labelColor=0d1111&color=83b5b2)](#architecture)

**English** · [Русский](README.ru.md)

</div>

![Spiffo Panel dashboard](frontend/screenshots/en/dashboard-1440x900.png)

> Spiffo Panel is an independent community project. Not affiliated with The Indie Stone.

---

## What it does

- **Server control without guesswork** — start / stop / restart / save with a
  mandatory world save before every stop, graceful RCON `quit`, and a force-kill
  fallback. Live status, health probes and a full audit trail.
- **A console worth staring at** — colored, filterable log stream over SSE,
  search, pause/autoscroll, download, command history and quick RCON actions.
- **Players, actually managed** — online roster from RCON, known-player history,
  kick/ban/unban, whitelist, access levels, broadcasts, Steam avatars.
- **Mods via Steam Workshop** — search, resolve metadata, add/remove/reorder,
  keep `WorkshopItems=` and `Mods=` in sync, restart-required tracking.
- **Every setting, not a subset** — friendly editors for `servertest.ini` and
  `SandboxVars.lua` with categories, validation, advanced fields and a raw editor.
  Nothing is hidden; unknown keys stay editable.
- **Backups you can trust** — save-first, `zstd`/`gzip` archives, SHA-256
  checksums, retention policies, download, and restore with a safety backup.
- **Docker-in-Docker with hard limits** — the panel manages isolated PZ
  containers inside a dedicated DinD daemon with hard CPU, RAM and PID limits,
  plus a monitored disk budget. Per-server limits sit on top.
- **One bright command** — a transparent installer that checks the host,
  generates secrets, configures limits, builds, starts and verifies the panel.

## Screens

| Console | Configuration |
|---|---|
| ![Console](frontend/screenshots/en/console-1440x900.png) | ![Configuration](frontend/screenshots/en/config-1440x900.png) |
| **Players** | **Mods** |
| ![Players](frontend/screenshots/en/players-1440x900.png) | ![Mods](frontend/screenshots/en/mods-1440x900.png) |
| **Backups** | **Server settings** |
| ![Backups](frontend/screenshots/en/backups-1440x900.png) | ![Server settings](frontend/screenshots/en/settings-1440x900.png) |
| **System** | **Login** |
| ![System](frontend/screenshots/en/system-1440x900.png) | ![Login](frontend/screenshots/en/login-1440x900.png) |

Mobile:

| Dashboard | Login |
|---|---|
| ![Mobile dashboard](frontend/screenshots/en/dashboard-390x844.png) | ![Mobile login](frontend/screenshots/en/login-390x844.png) |

More in [`frontend/screenshots/`](frontend/screenshots/).

---

## Quick start (one command)

Requirements: Linux x86_64, Docker 24+ with Compose v2.24+, 4+ GB RAM,
20+ GB free disk. The default install uses a private Docker-in-Docker daemon.

```bash
git clone https://github.com/spiffolabs/panel.git spiffo-panel
cd spiffo-panel
./install.sh
```

The installer explains every step, generates secrets, asks for panel/DinD limits
(or accepts flags/env), writes a `chmod 600` `.env`, builds the images and waits
for a real health check. Use `--dry-run` to see the plan without any writes.
When it finishes, open the printed URL and complete the setup wizard (admin
account + panel name).

Non-interactive install with explicit limits:

```bash
SPIFFO_DIND_CPUS=4 SPIFFO_DIND_MEMORY=8g SPIFFO_DIND_DISK_GB=100 \
  ./install.sh --non-interactive --dind --port 8080 --data-dir /srv/spiffo
```

Prefer the host Docker socket over DinD:

```bash
./install.sh --socket
```

Run `./install.sh --help` for every flag, including `--dry-run`, `--no-start`,
`--skip-build`, `--dev` and PZ image options. The installer is idempotent and
never overwrites an existing `.env` without a backup.

After install:

```bash
docker compose logs -f api      # panel logs
docker compose ps               # health
./install.sh                    # safe re-run / reconfigure
```

## Development

Two terminals, no Docker required for the demo runtime:

```bash
# 1 — backend with a live simulated PZ server (seed data, logs, players, backups)
cd backend
SPIFFO_RUNTIME=mock SPIFFO_DATA_DIR=./data cargo run

# 2 — frontend
cd frontend
npm install
npm run dev            # http://localhost:5173
```

Open `http://localhost:5173`, complete the setup wizard, and the seeded
**Riverside Requiem** server is ready to play with. The mock runtime produces real
world files, real compressed backups, live logs and believable metrics.

Frontend-only UI work against fixtures:

```bash
cd frontend
VITE_MOCK=1 npm run dev   # demo login: admin / spiffo-admin
```

Quality gates:

```bash
cd backend  && cargo fmt --check && cargo test && cargo clippy --all-targets -- -D warnings
cd frontend && npm run build
```

## Architecture

```
Browser (Vue 3 SPA)
   │ REST /api/v1 + SSE
   ▼
Spiffo API (Rust · Axum · Tokio · SQLx/SQLite)
   │ Runtime trait
   ├── DockerRuntime (Bollard) ──► DinD ──► PZ containers + named volumes
   └── MockRuntime  (dev/demo)
   │
   ├── RCON client (Source RCON)
   ├── Steam Web API (Workshop metadata, avatars)
   └── Backups (tar + zstd/gzip, checksums, retention)
```

- Full API contract: [`docs/API.md`](docs/API.md)
- Architecture and decisions: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Design system: [`docs/DESIGN.md`](docs/DESIGN.md)
- Deployment, DinD, upgrades and troubleshooting: [`docs/DEVOPS.md`](docs/DEVOPS.md)

## Runtime modes

| Mode | Use | Behaviour |
|---|---|---|
| `docker` | production | Panel drives PZ containers through Docker Engine API (DinD by default, socket optional). |
| `mock` | dev, demo, CI | Fully functional simulation: seeded server, generated logs/players/metrics, real backup archives. |

Set `SPIFFO_RUNTIME` in `.env`. Docker failures surface as clean `503`s with
actionable diagnostics in **System**, never as crashes or fake data.

## Configuration

The important knobs (all documented in `.env.example`):

| Variable | Default | Purpose |
|---|---|---|
| `PANEL_PORT` | `8080` | Public HTTP port |
| `SPIFFO_RUNTIME` | `docker` | `docker` or `mock` |
| `SPIFFO_DOCKER_HOST` | `tcp://dockerproxy:2375` | Docker API endpoint (internal socket proxy; `unix:///var/run/docker.sock` in socket mode) |
| `SPIFFO_DATA_DIR` | `/data` | SQLite, world cache, panel state |
| `SPIFFO_STEAM_API_KEY` | empty | Enables Workshop search + avatars |
| `SPIFFO_DIND_CPUS` | installer | Hard CPU limit for DinD |
| `SPIFFO_DIND_MEMORY` | installer | Hard RAM limit for DinD |
| `SPIFFO_DIND_DISK_GB` | installer | Documented/guarded storage budget |
| `SPIFFO_PZ_IMAGE` | `spiffo/pz-server:latest` | PZ server image |
| PZ port ranges | `16261-16300/udp` published, `27015-27040/tcp` internal | Game traffic + RCON |

Steam API key can also be saved later in **System → Steam**. It is write-only
in the UI, stored server-side, and never returned by the API.

## Backups & safety

- World is saved over RCON before stop/restart/backup.
- Archives are `tar` + `zstd` (default) or `gzip`, checksummed with SHA-256.
- Retention by days and count; running backups cannot be deleted. Restore safety
  copies are pinned outside the ordinary quota (with their own bound).
- Restore always stops the server, creates a safety backup, restores, and rolls
  back automatically if anything fails.
- Backups live in a separate volume from panel state. Copy them off-host for
  real disaster recovery.

## Security

- Single-admin bootstrap, Argon2id hashes, HS256 JWT with configurable TTL and
  logout revocation, login throttling, audit log.
- SSE tokens are query-scoped; normal routes require the Authorization header.
- Panel secrets (JWT signing key, Steam API key) are write-only and never returned
  by the API; the generated `.env` is `chmod 600`. The authenticated admin can see
  server config, which includes the RCON password.
- The DinD daemon listens only on a unix socket; a socket proxy exposes it on an
  internal-only network to the API container. No Docker API port is published and
  PZ containers cannot reach it. RCON stays internal; only PZ UDP game ports are
  published.
- Put Spiffo behind TLS (Caddy/nginx/Traefik) for anything beyond localhost.

## Project layout

```
backend/     Rust API, runtimes, RCON, config parsers, backups, scheduler
frontend/    Vue 3 + TypeScript + Tailwind SPA
deploy/      nginx, DinD/socket overrides, PZ server image, doctor script
docs/        API contract, architecture, design system, deployment guide
install.sh   one-command installer
```

## Status

MVP is functional end-to-end in mock mode and against a real Docker daemon.
Roadmap: multi-user RBAC, Steam login, multi-host orchestration, scheduled PZ
version updates, signed short-lived download URLs, richer player analytics.

---

Built for server owners who would rather play than babysit a terminal.