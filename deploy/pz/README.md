# spiffo/pz-server

Project Zomboid dedicated server image used by Spiffo Panel. Based on
`steamcmd/steamcmd`, runs the game as the unprivileged `steam` user
(uid/gid 10001). The entrypoint starts as root only to fix volume ownership
and drop privileges.

The game (Steam app `380870`) is **not** downloaded at build time. On first
container start `entry.sh` fetches it into `/home/steam/pz` and generates
`/home/steam/Zomboid/Server/<SERVERNAME>.ini`. Expect the first start to take
several minutes and several GB of disk.

The panel builds this image during installation. In dind mode it must be built
inside the private daemon (separate image store); use the helper:

```bash
./scripts/load-pz.sh
```

Socket mode / standalone host build:

```bash
docker build -t spiffo/pz-server:latest deploy/pz
```

## Environment

| Variable | Default | Purpose |
|---|---|---|
| `SERVERNAME` | `servertest` | INI profile and save folder. `[A-Za-z0-9._-]` only. |
| `ADMIN_USERNAME` | `admin` | First-run admin username. |
| `ADMIN_PASSWORD` | — | **Required on first boot.** Only passed to PZ while the INI is missing. |
| `RCON_PASSWORD` | generated | RCON password. If empty, a secret is generated once and stored in `<data>/.spiffo-rcon-password`. |
| `RCON_PORT` | `27015` | RCON TCP port (also written to the INI). |
| `PORT` | `16261` | Main game UDP port. |
| `UDP_PORT` | `16262` | Direct-connection UDP port. |
| `STEAM_PORT1` / `STEAM_PORT2` | `8766` / `8767` | Steam query ports. |
| `SERVER_PASSWORD` | — | Join password; empty means open server. |
| `PUBLIC_NAME` | `Spiffo Server` | Name shown in the in-game browser. |
| `PUBLIC` | `false` | List the server publicly (`true`/`false`). |
| `STEAM_VAC` | `true` | VAC setting. |
| `NOSTEAM` | `0` | `1` disables Steam integration. |
| `MEMORY` | `4g` | JVM max heap (`-Xmx`), e.g. `4g` or `4096m`. |
| `MIN_MEMORY` | `MEMORY` | JVM initial heap (`-Xms`). Backend also supplies `ZOMBOID_XMS`. |
| `BETA` | — | Steam beta branch. `unstable` no longer exists; use `pre-release` only while a beta is open. |
| `MODS` | — | Mod IDs for the INI (`Mods=`), usually semicolon-separated. |
| `WORKSHOP_ITEMS` | — | Workshop IDs for the INI (`WorkshopItems=`). |
| `FORCE_UPDATE` | `0` | `1` runs `steamcmd ... validate` on this start. |
| `UPDATE_ONLY` | `0` | With `FORCE_UPDATE=1`, update and exit without starting the game. |
| `PZ_DIR` | `/home/steam/pz` | Install directory. The panel mounts a per-server install volume; standalone runs are ephemeral. |
| `PZ_DATA` | `/home/steam/Zomboid` | World, INI, logs. Mount a volume here (owned by 10001). |

Build 42 note: Workshop mod IDs in the INI generally need a leading backslash
(`Mods=\ModID1;\ModID2`). The panel is responsible for writing the exact INI
values; this image applies `MODS` and `WORKSHOP_ITEMS` verbatim when non-empty.

## Volumes and ports

- `/home/steam/Zomboid` — **persist this**. Contains saves, server configs,
  bans/whitelist, logs and the RCON secret file.
- `/home/steam/pz/steamapps/workshop` — mount a volume if you want workshop
  downloads to survive container recreation.
- Ports: `16261/udp`, `16262/udp`, `8766/udp`, `8767/udp`, `27015/tcp` (RCON).

If you bind-mount a host directory for `/home/steam/Zomboid`, it must be
writable by uid/gid 10001.

## Health and shutdown

`HEALTHCHECK` is green when the JVM process is alive **and** the current boot's
`console.log` contains the PZ `SERVER STARTED` marker. First boot has a
30-minute grace period.

Run the server with `--init` (the panel does) and a stop grace period of at
least 120 seconds. The panel sends `save` and `quit` over RCON before stopping
the container. As a fallback, the entrypoint writes `save`, waits 5 seconds,
writes `quit` to the server console, then forwards `SIGTERM` if the game is
still running. PZ saves large worlds
slowly, so a default 10-second Docker stop will lose data.

## Updates and backups

- The panel mounts the install directory as a per-server volume, so game files
  persist across container recreation. To update, run a one-off helper inside
  dind with the same install volume:

  ```bash
  docker exec spiffo-dind docker run --rm \
    -e FORCE_UPDATE=1 -e UPDATE_ONLY=1 \
    -v spiffo-pz-<slug>-install:/home/steam/pz \
    --entrypoint /usr/local/bin/pz-entry.sh \
    spiffo/pz-server:latest
  ```

  Stop the server in the panel, take a backup, then run the updater. Updates
  inside a running container are lost when it is recreated unless the install
  volume is reused.
- Back up `/home/steam/Zomboid` and the workshop volume. Stop the server or save
  via RCON first. `FORCE_UPDATE` and game updates can change save compatibility;
  keep a copy before updating.

## Security

- The game runs as uid 10001, never root. The entrypoint drops privileges with setpriv; only volume ownership uses root.
- RCON is plaintext Source RCON. Publish `27015/tcp` only through dind on a
  trusted network; never expose it directly to the internet. The panel reaches
  it over the private bridge network.
- `ADMIN_PASSWORD` may appear in PZ's console log on first boot. Change it in
  the panel after setup and keep logs private.