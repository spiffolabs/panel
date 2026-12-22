# Spiffo Panel - deployment, operations and security

This is the operator guide for the Docker deployment. The installer is the
supported entry point; everything here is what it does or what to do when it
does not.

## 1. Topology

```
                       Internet / LAN
                             |
                    :8080 or TLS proxy
                             v
                   +-------------------+
                   | spiffo-web        |  nginx, read-only rootfs
                   | SPA + /api proxy  |
                   +---------+---------+
                             | bridge "spiffo" (web + api)
                   +---------v---------+
                   | spiffo-api        |  Rust, uid 10001
                   | /data (SQLite)    |
                   +---+-----------+---+
      internal bridge  |           |  internal bridge
      "spiffo-dockerapi"           "spiffo-dind-rcon"
                       |           |
            +----------v----+   +--v------------------+
            | dockerproxy   |   | spiffo-dind         |  privileged, CPU/RAM/PID caps
            | socat         |   | docker:29-dind      |  unix socket only (dind-run)
            +-------+-------+   |  +--------------+   |
                    | unix sock |  | spiffo-pz-*  |   |  PZ servers, volumes
                    +-----------+  +--------------+   |
                                +----------+----------+
                                           | bridge "spiffo-dind-egress" (images, SteamCMD)
                                           |
                              host: UDP 16261-16300 only
```

Only `web` publishes a port to the host. `api` is internal. The DinD daemon
listens **only on a unix socket** in the shared `dind-run` volume. `dockerproxy`
(socat) exposes that socket as TCP 2375 on the **internal-only**
`spiffo-dockerapi` network, which is shared only with `api`. PZ containers run
on dind's inner bridge and cannot reach the proxy or the Docker API at all —
verified by an inner-container probe in the test suite. PZ RCON stays on the
internal `spiffo-dind-rcon` network (not published); only UDP game traffic is
published to the host. `dind` uses `spiffo-dind-egress` for pulling images and
SteamCMD downloads.

Socket mode replaces `spiffo-dind` with a bind mount of the host Docker socket
(`SPIFFO_DOCKER_SOCK`, configurable for rootless). The api container still talks
to `web` over the private network, but Docker operations affect the host daemon,
and PZ RCON ports are published on the host — firewall the TCP range.

## 2. Requirements

- Linux host, x86_64 (Project Zomboid app 380870 is x86_64 only).
- Docker Engine 24+ with Compose v2.24+ (`env_file.required` and named
  build contexts); Docker 29 + Compose v5 is the tested baseline.
- 4 GB RAM and 20 GB free disk minimum; 8 GB / 40 GB+ recommended.
- UDP 16261-16300 reachable for players. RCON TCP 27015-27040 is internal to
  DinD by default; in socket mode it is published on the host and must be
  firewalled.
- The host Docker daemon must allow privileged containers for DinD. Rootless
  Docker is supported only in `--socket` mode.

The installer never installs Docker and never executes `curl | sh`. If Docker
is missing it prints the exact commands for Debian/Ubuntu, Fedora and Arch and
exits.

## 3. Install

```bash
cd panel
./install.sh
```

The installer:

1. Checks OS/arch, Docker + Compose, RAM/disk, required tools and port
   collisions.
2. Asks for the panel port, PZ UDP/TCP port ranges, data directory, DinD
   limits, optional Steam key, optional domain and optional bootstrap admin.
   `--non-interactive` uses flags/environment/defaults. The full PZ ranges are
   checked for host collisions, not just their first port.
3. Backs up an existing `.env`, writes a new one from `.env.example` with
   `chmod 600`, preserves old secrets and unrelated settings, and generates a
   JWT secret. A bootstrap admin password is generated only if requested.
4. Builds `spiffo/api` and `spiffo/web` on the host. In DinD mode it starts the
   daemon and builds `spiffo/pz-server` **inside dind** (the daemons have
   separate image stores); socket mode builds PZ on the host.
5. Waits for DinD, the PZ image, `/api/v1/health`, the web front door and a
   Docker API ping from inside the panel, then prints the URL, setup URL, data
   location and commands.

Useful forms:

```bash
./install.sh --yes                    # accept confirmation prompts
./install.sh --non-interactive        # no prompts; flags/env/old .env only
./install.sh --dry-run --non-interactive
./install.sh --port 9090 --data-dir /srv/spiffo
./install.sh --socket                 # advanced: host Docker socket
./install.sh --no-start               # configure/build only
./install.sh --skip-build             # reuse existing images
./install.sh --no-build-pz
./scripts/load-pz.sh                  # (re)build PZ in the right daemon
./install.sh --dev
```

Secrets are never echoed. The generated `.env` is the only place they live on
disk. Re-running the installer preserves the JWT secret, admin bootstrap, Steam
key and any non-managed keys such as `SPIFFO_PZ_IMAGE` and the PZ ranges.

### Data directory

On SELinux-enforcing hosts (Fedora, RHEL), `--data-dir` bind mounts also
need an SELinux label (`chcon -Rt container_file_t PATH`, or add `:z` to the
volume in a local override). The default named volumes avoid this entirely.

By default panel state and backups are Docker named volumes:
`spiffo_spiffo-data`, `spiffo_spiffo-backups`. `--data-dir PATH` switches data
to a bind mount and puts backups in `PATH/backups` (unless
`SPIFFO_BACKUP_DIR` is set). Bind directories must be writable by uid/gid
10001; the installer offers `sudo chown` for new empty directories and aborts
with the exact `sudo chown` command if ownership cannot be fixed.

## 4. Runtime modes

| | DinD (default) | Socket (advanced) |
|---|---|---|
| Docker daemon | private `docker:29-dind`, privileged | host `/var/run/docker.sock` |
| Blast radius | limited by dind CPU/RAM/PID caps | panel compromise = host root |
| Host packages | none inside the panel | host Docker socket group |
| RCON reach | `SPIFFO_RCON_HOST=dind` over the private network | `SPIFFO_RCON_HOST=host.docker.internal` (host-gateway) |
| Compose profile | `COMPOSE_PROFILES=dind` | `COMPOSE_PROFILES=` |
| Extra compose file | none | `deploy/socket.override.yml` |
| `docker compose config` | works | works with the override |
| Rootless host Docker | not supported | supported if the socket is mounted |

The installer writes `COMPOSE_PROFILES` and a valid `COMPOSE_FILE` to `.env`
(`docker-compose.yml` in dind mode, base + socket override in socket mode), so
plain `docker compose` commands work from the repository root. The installer
still passes `-f` explicitly.

Socket mode grants the panel the host docker group id:

```bash
stat -c %g /var/run/docker.sock     # installer stores this in SPIFFO_DOCKER_GID
```

If the group id changes, rerun `./install.sh --socket` or edit
`SPIFFO_DOCKER_GID` and recreate the api container. Socket mode is
root-equivalent: a compromised panel can mount the host filesystem. Use DinD
unless you specifically need host images or host networking. RCON is reached
through `host.docker.internal` (host-gateway): `127.0.0.1` inside the api
container would be the api itself, not the host.

## 5. Ports

| Port | Protocol | Exposure | Purpose |
|---|---|---|---|
| `${PANEL_PORT}` (8080) | TCP | host | Web UI + `/api` reverse proxy |
| 80 | TCP | private network | nginx inside `spiffo-web` |
| 8080 | TCP | private network | API inside `spiffo-api` |
| 2375 | TCP | internal `spiffo-dockerapi` only | socat proxy from unix socket to api; **never publish** |
| 16261-16300 | UDP | host | PZ game traffic published through dind |
| 27015-27040 | TCP | dind internal (`spiffo-dind-rcon`) | PZ RCON; API reaches `dind:<port>`; not published in DinD mode |
| 8766-8767 | UDP | dind internal | optional Steam query ports, not published by compose |

The ranges live in `.env` as `SPIFFO_PZ_UDP_RANGE` and
`SPIFFO_PZ_TCP_RANGE` and are expanded by compose. `SPIFFO_DIND_*` limits cap
all nested PZ servers together.

For a public server, forward only the UDP range. RCON is plaintext Source
RCON; in DinD mode it never leaves the internal bridge. In `--socket` mode the
backend binds RCON host ports on `0.0.0.0`; firewall TCP 27015-27040. Docker
publishes ports through iptables and can bypass UFW's INPUT rules; use the
`DOCKER-USER` chain or bind services to a LAN address if the host is exposed.

## 6. Volumes and backups

| Volume | Container path | Contents |
|---|---|---|
| `spiffo_spiffo-data` | `/data` | SQLite DB, settings, secrets, panel data |
| `spiffo_spiffo-backups` | `/data/backups` | panel backup archives |
| `spiffo_dind-storage` | DinD `/var/lib/docker` | PZ images, PZ worlds, nested volumes |
| `spiffo-pz-<slug>-data` | PZ `/home/steam/Zomboid` | world, INI, bans/whitelist |
| `spiffo-pz-<slug>-install` | PZ `/home/steam/pz` | dedicated server files (persists updates) |
| `spiffo-pz-<slug>-mods` | PZ workshop path | workshop content |

PZ world volumes live inside the DinD volume on the host. The panel's backup
feature is the supported way to archive a running world; it saves over RCON
first. Direct host copies of `spiffo_dind-storage` are only safe with the stack
stopped.

Back up panel state (creates `backups/spiffo-data-<timestamp>.tgz` plus a
SHA-256 file; the archive contains secrets, so encrypt it):

```bash
docker compose stop api       # optional, for a consistent SQLite copy
./scripts/backup.sh
docker compose start api
```

Back up the panel backup archives the same way with
`spiffo_spiffo-backups:/src:ro`. For bind data directories, tar the directory
directly (stop the api first for a consistent SQLite copy).

Restore:

```bash
docker compose stop api web
docker run --rm -v spiffo_spiffo-data:/dst -v "$PWD/backups":/src \
  alpine:3.22 sh -c 'cd /dst && tar xzf /src/spiffo-data-YYYY-MM-DD-HHMM.tgz'
docker compose up -d
```

Test restores on a copy. A backup that has never been restored is a hope, not
a backup.

## 7. Operations

```bash
docker compose ps
docker compose logs -f api web
docker compose logs -f dind          # dind mode only
docker compose stop                  # preserve containers/volumes
docker compose down                  # remove containers; volumes remain
./scripts/doctor.sh                  # read-only diagnostics
curl -fsS http://127.0.0.1:8080/api/v1/health
curl -fsS http://127.0.0.1:8080/healthz
```

Stop PZ servers in the panel (which saves over RCON) before `docker compose
stop`/`down`. The dind daemon shutdown sends SIGTERM to nested containers; the
PZ image tries `save` + `quit` on the console as a fallback, but large worlds
can still be cut off.

Inside DinD, PZ containers are managed by the panel. To inspect them without
touching host containers:

```bash
docker exec spiffo-dind docker ps
docker exec spiffo-dind docker logs --tail 100 <pz-container>
```

### Upgrade

```bash
# pull new source / image tags first
./install.sh --non-interactive
```

The installer preserves `.env`, rebuilds api/web/PZ, and recreates the stack.
Panel backups are not automatic during upgrade: take one from the UI or the
commands above before applying a release that may migrate SQLite. To pin
versions, set `SPIFFO_VERSION` and `SPIFFO_PZ_IMAGE` in `.env`; to roll back,
point them at the previous tags, ensure the images exist, and
`docker compose up -d --force-recreate`. Down-migrations may not exist.

PZ game files live in per-server install volumes (`spiffo-pz-<slug>-install`),
so recreating a PZ container alone does not upgrade the game. Stop the server
in the panel, take a backup, then run a one-off updater inside dind with
`FORCE_UPDATE=1 UPDATE_ONLY=1` and the install volume mounted at
`/home/steam/pz` (see `deploy/pz/README.md`).

### Dev mode

`./install.sh --dev` starts the production web image plus an API dev target
with `cargo watch`, debug logs and API published on `127.0.0.1:18080`. The
frontend still needs `docker compose build web` after changes. For Vite HMR,
run `npm run dev` in `frontend/`; its proxy targets `localhost:8080`, so point
it at the exposed API (`127.0.0.1:18080`) in `vite.config.ts` or use the web
container. Set `SPIFFO_RUNTIME=mock` in `.env` for UI-only work without DinD.

## 8. Resource limits

Defaults are chosen from host RAM; the installer validates the minimums below.
The dind caps are hard limits for everything inside it. Per-server PZ limits
are applied by the panel on top.

| Host | dind RAM | dind CPUs | pids | PZ servers | Notes |
|---|---|---|---|---|---|
| 4 GB | 2g | 2 | 2048 | 1 small (2-3 GB heap) | tight; panel + build cache need room |
| 8 GB | 4g | 4 | 4096 | 1-2 | recommended minimum |
| 16 GB | 8g | 4 | 4096 | 2-3 | leave 4+ GB for host/panel |
| 32 GB | 16g | 8 | 8192 | 4+ | raise disk budget too |

Minimum accepted: 1 CPU, 2048m RAM, 512 pids, 20 GB disk budget. A PZ JVM
needs roughly 1 GB overhead above its `MEMORY` heap, so do not set dind memory
equal to the sum of PZ heaps.

The nested DinD daemon reports the host's CPU/RAM in `docker info` (and in the
panel's System page); the `cpus`/`mem_limit` values are cgroup caps enforced by
the host, not visible inside the daemon. Do not size PZ heaps from the reported
host total.

`SPIFFO_DIND_DISK_GB` is a **budget check only**, not a quota. Compose does not
set a Docker storage quota because overlay2 on ext4 cannot enforce one. Real
quotas require XFS with project quotas and a storage-opt configuration outside
this repo. Watch `docker exec spiffo-dind docker system df` and host disk.

## 9. Security hardening

- **Never publish 2375.** The DinD API is unauthenticated by design inside the
  private network. Publishing it is host root.
- **Prefer DinD to socket mode.** Socket mode is root-equivalent and bypasses
  the resource caps. If you use it, restrict who can reach the panel.
- **TLS at a reverse proxy.** Bind the panel to localhost or a private address
  and terminate TLS in Caddy/nginx/Traefik. SSE needs response buffering off
  and a long read timeout.
- **Firewall PZ.** Open UDP 16261-16300 to players. Do not expose RCON TCP
  27015-27040 publicly; it is plaintext. Docker's published ports bypass UFW
  INPUT; add rules in `DOCKER-USER`.
- **Secrets.** `.env` is 600. Backups contain the panel DB (users, sessions,
  Steam key) and must be encrypted and access-controlled. Rotating
  `SPIFFO_JWT_SECRET` invalidates sessions; rotating the Steam key requires
  updating it in the panel settings too. `docker compose config` resolves
  `.env` and can print secrets: never paste its output into an issue.
- **Least privilege.** api runs as uid 10001, PZ as uid 10001, web has a
  read-only rootfs and `no-new-privileges`. dind is necessarily privileged;
  treat it as a trust boundary.
- **Updates.** Rebuild images rather than pulling arbitrary `latest` from
  untrusted registries. Pin tags for reproducible rollbacks. Keep the host
  Docker daemon patched.
- **Logs.** Container logs are capped at 10 MB x 3. PZ logs live in its data
  volume. nginx's access log deliberately logs `$uri` instead of `$request` so
  SSE `?ticket=` values (short-lived, single-use) do not land in logs. Do not
  paste logs containing first-boot `ADMIN_PASSWORD` or RCON secrets into issues.

Example Caddy:

```
panel.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

Example nginx TLS front:

```nginx
server {
    listen 443 ssl http2;
    server_name panel.example.com;
    # ssl_certificate ...;
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_buffering off;          # SSE
        proxy_read_timeout 3600s;
    }
}
```

## 10. Troubleshooting

### dind will not start

- `docker inspect spiffo-dind --format '{{.State.Error}}'`.
- Rootless Docker cannot create the privileged dind container. Use `--socket`.
- Hosts that block privileged containers (hardened kernels, some PaaS) cannot
  run dind. Use socket mode with equivalent host isolation.
- Check that overlay2 works on the host filesystem and there is free space.

### Port already in use

```bash
ss -lntup | grep -E '8080|16261|27015'
```

Change `PANEL_PORT` with `--port`, or rerun the installer with
`SPIFFO_PZ_UDP_RANGE` / `SPIFFO_PZ_TCP_RANGE` set (they are written to `.env`).
Ranges must keep the same size on both sides. The installer checks every port
in both ranges before writing anything and lets interactive users re-enter a
free range.

### Disk full / dind storage growth

`SPIFFO_DIND_DISK_GB` does not stop growth. Inspect:

```bash
docker exec spiffo-dind docker system df
docker exec spiffo-dind docker system df -v
```

Prune unused images/build cache only when no PZ server is starting. PZ world
volumes are data: never `docker system prune --volumes` on dind without a
verified backup. The `spiffo_dind-storage` volume sits on the host filesystem;
check `df -h` on `/var/lib/docker` or the configured volume location.

### Health checks failing

```bash
docker compose ps
docker compose logs --tail=100 api web
docker inspect -f '{{json .State.Health}}' spiffo-api | head -c 1000
```

The API healthcheck is `curl /api/v1/health`; web uses `/healthz`. DinD health
is `docker info`. The PZ image's healthcheck requires the current boot's
`console.log` to contain `SERVER STARTED` and the JVM process to be alive;
first boot has a 30-minute grace period because SteamCMD downloads the game.

### 502 from web

The API is down or still starting. Web depends on api healthy at startup but
nginx resolves `api` at request time, so an api restart should recover without
reloading web. Check `docker compose logs api`. If the API cannot reach Docker,
`/api/v1/system` reports 503-style diagnostics; verify mode, socket gid, or
`tcp://dockerproxy:2375` (DinD) / `unix:///var/run/docker.sock` (socket).

### RCON does not connect

- The panel writes `RCONPort`/`RCONPassword` through the PZ image env.
- In DinD mode, PZ containers must publish RCON inside dind and the api must
  reach `dind:<port>`. Check `docker exec spiffo-dind docker ps` and the panel's
  `rcon` health check.
- In socket mode the api container reaches host-published RCON through
  `host.docker.internal` (compose adds `host-gateway`). `127.0.0.1` inside the
  container is the api itself, not the host.
- RCON is plaintext; do not debug it across untrusted networks.

### First PZ start is slow or fails

The PZ image downloads app 380870 on first container start. Several GB and
minutes are normal. Check the PZ container logs through the panel or
`docker exec spiffo-dind docker logs`. If SteamCMD fails, check disk space,
outbound HTTPS to Steam, and the `BETA` value (`unstable` no longer exists;
use empty or `pre-release`).

### Steam key rejected

Steam Web API keys are 32 hex characters. An empty key is supported: workshop
search degrades, metadata still works for known IDs. The installer checks the
format and never prints the key.

### Lost admin / reset

There is no offline password reset command in this MVP. Restore the panel data
volume from backup, or remove the SQLite DB for a fresh setup (destroys panel
state and server registrations). Always back up before destructive actions.

## 11. Validation performed

```bash
bash -n install.sh
docker compose --env-file .env.example config -q                  # dind
COMPOSE_PROFILES= docker compose --env-file .env.example \
  -f docker-compose.yml -f deploy/socket.override.yml config -q  # socket
./install.sh --dry-run --non-interactive
./scripts/doctor.sh
./scripts/load-pz.sh
```

The frontend image needs the `deploy` named build context, which compose
provides automatically. Standalone:

```bash
docker build --build-context deploy=./deploy -f frontend/Dockerfile frontend
```

## 12. File map

| Path | Purpose |
|---|---|
| `docker-compose.yml` | api, web, dind profile, networks, volumes |
| `deploy/socket.override.yml` | host socket, gid, host-gateway RCON |
| `deploy/dev.override.yml` | cargo-watch API, debug ports |
| `deploy/nginx.conf` | full nginx config, SPA, SSE, security headers |
| `deploy/pz/Dockerfile`, `deploy/pz/entry.sh` | PZ dedicated server image |
| `backend/Dockerfile`, `frontend/Dockerfile` | multi-stage builds |
| `install.sh` | installer |
| `scripts/doctor.sh` | read-only diagnostics |
| `scripts/backup.sh` | tar panel state volume or bind directory |
| `scripts/load-pz.sh` | build PZ image inside dind (or host in socket mode) |
| `.env.example` | every setting, documented |