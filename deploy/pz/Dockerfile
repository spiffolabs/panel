# syntax=docker/dockerfile:1.7
# Project Zomboid dedicated server image for Spiffo Panel.
#
# Deliberately does NOT download app 380870 at build time: the ~5 GB server is
# fetched by entry.sh on first container start into the container filesystem.
# Container stop/start keeps it; recreating the container downloads again.
#
# Build: docker build -t spiffo/pz-server:latest deploy/pz

FROM steamcmd/steamcmd:ubuntu-24

LABEL org.opencontainers.image.title="spiffo-pz-server" \
      org.opencontainers.image.description="Project Zomboid dedicated server for Spiffo Panel"

USER root

SHELL ["/bin/bash", "-o", "pipefail", "-c"]

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        procps \
        util-linux \
        lib32gcc-s1 \
        lib32stdc++6 \
        lib32z1 \
    && rm -rf /var/lib/apt/lists/*

# Unprivileged runtime user. The conventional home keeps the standard PZ paths
# (/home/steam/Zomboid) that the panel and existing tooling expect.
RUN groupadd --gid 10001 steam \
    && useradd --uid 10001 --gid 10001 --create-home \
         --home-dir /home/steam --shell /bin/bash steam

# Keep a readable copy of Steam's 64-bit client library outside /root so PZ
# workshop downloads work as uid 10001.
RUN set -eu; \
    lib="$(find /root/.local /usr/lib -type f -name steamclient.so -path '*linux64*' 2>/dev/null | head -n1 || true)"; \
    if [ -n "$lib" ]; then install -Dm755 "$lib" /opt/steam/sdk64/steamclient.so; fi

ENV PZ_DIR=/home/steam/pz \
    PZ_DATA=/home/steam/Zomboid \
    PZ_APP_ID=380870 \
    PZ_UID=10001 \
    PZ_GID=10001 \
    SERVERNAME=servertest \
    ADMIN_USERNAME=admin \
    ADMIN_PASSWORD= \
    RCON_PORT=27015 \
    RCON_PASSWORD= \
    PORT=16261 \
    UDP_PORT=16262 \
    STEAM_PORT1=8766 \
    STEAM_PORT2=8767 \
    SERVER_PASSWORD= \
    PUBLIC_NAME="Spiffo Server" \
    PUBLIC=false \
    STEAM_VAC=true \
    NOSTEAM=0 \
    MEMORY=4g \
    MIN_MEMORY= \
    BETA= \
    MODS= \
    WORKSHOP_ITEMS= \
    FORCE_UPDATE=0 \
    TZ=UTC

RUN mkdir -p "$PZ_DIR" \
             "$PZ_DATA/Server" \
             "$PZ_DATA/Logs" \
             "$PZ_DATA/.steam/sdk64" \
    && chown -R steam:steam /home/steam \
    && chmod 750 "$PZ_DATA"

COPY --chown=root:root entry.sh /usr/local/bin/pz-entry.sh
RUN chmod 755 /usr/local/bin/pz-entry.sh

# The entrypoint starts as root only to fix volume ownership, then drops the
# game to uid 10001 with setpriv. The game process never runs as root.
# hadolint ignore=DL3002
USER root
WORKDIR /home/steam

VOLUME ["/home/steam/Zomboid"]

EXPOSE 16261/udp 16262/udp 8766/udp 8767/udp 27015/tcp

# Healthy only after this boot's console shows the server started marker AND
# the java process is alive. First boot downloads the game: 30 minute grace.
HEALTHCHECK --interval=30s --timeout=10s --start-period=1800s --retries=5 \
    CMD ["/bin/sh", "-c", "pgrep -f '[z]ombie.network.GameServer' >/dev/null 2>&1 && grep -q 'SERVER STARTED' \"$PZ_DATA/console.log\" 2>/dev/null"]

STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/local/bin/pz-entry.sh"]