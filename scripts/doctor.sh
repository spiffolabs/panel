#!/usr/bin/env bash
# Spiffo Panel - read-only diagnostics. Never starts, stops or changes anything.
# Usage: ./scripts/doctor.sh [--help]
set -uo pipefail
umask 077

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR" || exit 1

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  cat <<'EOF'
Spiffo Panel doctor - read-only checks

  Runs: repo layout, .env permissions, Docker/compose, compose config,
        container health, Docker connectivity (dind or socket), API + web
        health, ports, volumes, disk and the PZ image.

  Exit code 0 = no failures (warnings allowed), 1 = at least one failure.
EOF
  exit 0
fi

if [[ -t 1 && -z "${NO_COLOR:-}" && "${TERM:-dumb}" != "dumb" ]]; then
  R=$'\033[0m'; B=$'\033[1m'; O=$'\033[38;5;208m'
  G=$'\033[38;5;154m'; Y=$'\033[38;5;214m'; RD=$'\033[38;5;203m'
else
  R=""; B=""; O=""; G=""; Y=""; RD=""
fi

PASS=0; WARN=0; FAIL=0
ok()   { PASS=$((PASS + 1)); printf '  %s[ok]%s   %s\n' "$G" "$R" "$*"; }
warn() { WARN=$((WARN + 1)); printf '  %s[warn]%s %s\n' "$Y" "$R" "$*"; }
bad()  { FAIL=$((FAIL + 1)); printf '  %s[fail]%s %s\n' "$RD" "$R" "$*"; }
section() { printf '\n%s%s%s\n' "$B" "$*" "$R"; }
env_value() {
  local key="$1"
  [[ -f .env ]] || return 0
  local line
  line="$(grep -m1 -E "^${key}=" .env 2>/dev/null || true)"
  [[ -n "$line" ]] || return 0
  line="${line#*=}"; line="${line%$'\r'}"
  [[ "$line" == \"*\" && "$line" == *\" ]] && line="${line:1:${#line}-2}"
  printf '%s' "$line"
}

MODE="dind"
if [[ "$(env_value SPIFFO_DOCKER_HOST)" == *docker.sock* ]]; then MODE="socket"; fi
COMPOSE_FILES=(-f docker-compose.yml)
PROFILES="dind"
if [[ "$MODE" == "socket" ]]; then
  COMPOSE_FILES+=(-f deploy/socket.override.yml)
  PROFILES=""
fi
compose() {
  env COMPOSE_PROFILES="$PROFILES" docker compose --env-file .env "${COMPOSE_FILES[@]}" "$@"
}

printf '%s' "$O"
cat <<'EOF'
        /\    /\
       /  \__/  \        S P I F F O   D O C T O R
      |  o    o  |       read-only diagnostics
      |     __   |
       \   /  \  /
        \_/    \_/
EOF
printf '%s\n' "$R"
printf '  Repository: %s\n' "$ROOT_DIR"

section "Repository and environment"
for f in docker-compose.yml install.sh .env.example deploy/nginx.conf deploy/socket.override.yml; do
  [[ -f "$f" ]] && ok "$f present" || bad "$f missing"
done
if [[ -f .env ]]; then
  PERM="$(stat -c %a .env 2>/dev/null || printf '?')"
  if [[ "$PERM" == "600" ]]; then ok ".env permissions 600"
  else warn ".env permissions are $PERM (expected 600): chmod 600 .env"; fi
  ok "runtime mode: $MODE"
else
  bad ".env missing - run ./install.sh"
fi

PANEL_PORT="$(env_value PANEL_PORT)"; PANEL_PORT="${PANEL_PORT:-8080}"
PZ_UDP_RANGE="$(env_value SPIFFO_PZ_UDP_RANGE)"; PZ_UDP_RANGE="${PZ_UDP_RANGE:-16261-16300}"
PZ_TCP_RANGE="$(env_value SPIFFO_PZ_TCP_RANGE)"; PZ_TCP_RANGE="${PZ_TCP_RANGE:-27015-27040}"
PZ_IMAGE="$(env_value SPIFFO_PZ_IMAGE)"; PZ_IMAGE="${PZ_IMAGE:-spiffo/pz-server:latest}"

section "Host"
ok "kernel $(uname -srm)"
MEM_MB="$(awk '/MemTotal/ {printf "%d", $2 / 1024}' /proc/meminfo 2>/dev/null || printf '0')"
(( MEM_MB >= 4096 )) && ok "memory ${MEM_MB} MB" || warn "memory ${MEM_MB} MB (4 GB+ recommended)"
DISK_PATH="$ROOT_DIR"
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  DISK_PATH="$(docker info --format '{{.DockerRootDir}}' 2>/dev/null || printf '%s' "$ROOT_DIR")"
  [[ -d "$DISK_PATH" ]] || DISK_PATH="$ROOT_DIR"
fi
AVAIL_GB="$(df -Pk "$DISK_PATH" | awk 'NR==2 {printf "%d", $4 / 1024 / 1024}')"
(( AVAIL_GB >= 20 )) && ok "disk ${AVAIL_GB} GB free at $DISK_PATH" \
  || warn "disk ${AVAIL_GB} GB free at $DISK_PATH (20 GB+ recommended)"

section "Docker"
if ! command -v docker >/dev/null 2>&1; then
  bad "docker CLI not found"
elif ! docker info >/dev/null 2>&1; then
  bad "Docker daemon unreachable (permission denied or not running)"
else
  ok "Docker $(docker version --format '{{.Server.Version}}' 2>/dev/null)"
  if docker compose version >/dev/null 2>&1; then
    ok "Compose $(docker compose version --short 2>/dev/null)"
  else
    bad "Docker Compose v2 plugin missing"
  fi
  if docker info --format '{{.SecurityOptions}}' 2>/dev/null | grep -q rootless; then
    [[ "$MODE" == "dind" ]] && bad "rootless Docker cannot run dind; use --socket" \
      || warn "rootless Docker with socket mode"
  fi
fi

if [[ -f .env ]] && command -v docker >/dev/null 2>&1; then
  section "Compose"
  if compose config -q >/tmp/spiffo-doctor-compose.log 2>&1; then
    ok "compose config valid"
  else
    bad "compose config invalid (see /tmp/spiffo-doctor-compose.log)"
  fi
  compose ps 2>/dev/null | sed 's/^/  /'
fi

section "Containers"
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  for svc in spiffo-api spiffo-web; do
    if docker inspect "$svc" >/dev/null 2>&1; then
      STATE="$(docker inspect -f '{{.State.Status}}' "$svc" 2>/dev/null)"
      HEALTH="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}n/a{{end}}' "$svc" 2>/dev/null)"
      if [[ "$STATE" == "running" && ( "$HEALTH" == "healthy" || "$HEALTH" == "n/a" ) ]]; then
        ok "$svc running, health $HEALTH"
      else
        bad "$svc state=$STATE health=$HEALTH"
      fi
    else
      bad "$svc not found (is the stack started?)"
    fi
  done
  if [[ "$MODE" == "dind" ]]; then
    if docker inspect spiffo-dind >/dev/null 2>&1; then
      HEALTH="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}n/a{{end}}' spiffo-dind 2>/dev/null)"
      [[ "$HEALTH" == "healthy" ]] && ok "spiffo-dind healthy" || bad "spiffo-dind health=$HEALTH"
    else
      bad "spiffo-dind not found"
    fi
    if docker inspect -f '{{json .HostConfig.PortBindings}}' spiffo-dind 2>/dev/null | grep -q '"2375/tcp"'; then
      bad "dind port 2375 is published to the host; remove that mapping"
    else
      ok "dind API is not published on the host"
    fi
  else
    if [[ -S /var/run/docker.sock ]]; then
      SOCK_GID="$(stat -c %g /var/run/docker.sock)"
      CFG_GID="$(env_value SPIFFO_DOCKER_GID)"
      [[ "$SOCK_GID" == "$CFG_GID" ]] && ok "docker socket gid $SOCK_GID matches .env" \
        || warn "docker socket gid $SOCK_GID differs from SPIFFO_DOCKER_GID=$CFG_GID"
      ok "host Docker socket present"
    else
      bad "/var/run/docker.sock missing"
    fi
  fi
fi

section "Health endpoints"
if curl -fsS --max-time 4 "http://127.0.0.1:${PANEL_PORT}/api/v1/health" >/tmp/spiffo-doctor-health.json 2>/dev/null; then
  ok "API /api/v1/health responds"
  head -c 300 /tmp/spiffo-doctor-health.json | sed 's/^/  /'; printf '\n'
else
  bad "API /api/v1/health failed on port ${PANEL_PORT}"
fi
curl -fsS --max-time 4 "http://127.0.0.1:${PANEL_PORT}/healthz" >/dev/null 2>&1 \
  && ok "web /healthz responds" || bad "web /healthz failed"

section "Docker connectivity from the panel"
if docker inspect spiffo-api >/dev/null 2>&1; then
  if [[ "$MODE" == "dind" ]]; then
    docker exec spiffo-api curl -fsS --max-time 4 http://dockerproxy:2375/_ping >/dev/null 2>&1 \
      && ok "api -> dockerproxy:2375 works" || bad "api cannot reach dockerproxy:2375"
  else
    docker exec spiffo-api curl -fsS --max-time 4 --unix-socket /var/run/docker.sock http://localhost/_ping >/dev/null 2>&1 \
      && ok "api -> host docker.sock works" || bad "api cannot use /var/run/docker.sock (group id?)"
  fi
fi

section "Images, ports, volumes"
if [[ "$MODE" == "dind" ]] && docker inspect spiffo-dind >/dev/null 2>&1; then
  docker exec spiffo-dind docker image inspect "$PZ_IMAGE" >/dev/null 2>&1 \
    && ok "PZ image present in dind: $PZ_IMAGE" \
    || warn "PZ image missing in dind: $PZ_IMAGE (run ./scripts/load-pz.sh)"
elif docker image inspect "$PZ_IMAGE" >/dev/null 2>&1; then
  ok "PZ image present: $PZ_IMAGE"
else
  warn "PZ image missing: $PZ_IMAGE (run ./install.sh)"
fi
for spec in "tcp:$PANEL_PORT" "udp:${PZ_UDP_RANGE%%-*}" "tcp:${PZ_TCP_RANGE%%-*}"; do
  proto="${spec%%:*}"; p="${spec#*:}"
  if command -v ss >/dev/null 2>&1; then
    if [[ "$proto" == udp ]]; then
      ss -H -lun "sport = :${p}" 2>/dev/null | grep -q . \
        && ok "UDP $p listening" || warn "UDP $p not listening"
    else
      ss -H -ltn "sport = :${p}" 2>/dev/null | grep -q . \
        && ok "TCP $p listening" || warn "TCP $p not listening"
    fi
  fi
done

section "Secrets and storage"
[[ -n "$(env_value SPIFFO_STEAM_API_KEY)" ]] && ok "Steam API key configured" \
  || warn "no Steam API key (workshop search degrades gracefully)"
[[ -n "$(env_value SPIFFO_JWT_SECRET)" ]] && ok "JWT secret present" \
  || warn "no JWT secret in .env (backend may generate one in /data)"
DATA_DIR="$(env_value SPIFFO_DATA_DIR)"
if [[ -n "$DATA_DIR" ]]; then
  ok "host data dir: $DATA_DIR"
else
  ok "data volume: spiffo_spiffo-data"
fi
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  docker volume ls --format '{{.Name}}' | grep -q 'spiffo-data$' \
    && ok "data volume exists" || warn "data volume not found"
  docker system df 2>/dev/null | sed 's/^/  /'
fi

printf '\n%sSummary:%s %d ok, %d warning(s), %d failure(s)\n\n' \
  "$B" "$R" "$PASS" "$WARN" "$FAIL"
(( FAIL == 0 )) && exit 0 || exit 1