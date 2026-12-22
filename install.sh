#!/usr/bin/env bash
# Spiffo Panel - one-command installer
#
# Your server. Your rules. No surprises.
#
# Generates a private .env, builds the panel + PZ images, starts the stack and
# waits for health. Safe to re-run: existing .env values are preserved, the old
# file is backed up, and secrets are only generated when missing.
set -Eeuo pipefail
umask 077

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

VERSION="0.1.0"
INTERACTIVE=1
ASSUME_YES=0
NON_INTERACTIVE=0
DRY_RUN=0
DEV=0
NO_START=0
SKIP_BUILD=0
BUILD_PZ=1
MODE=""
MODE_EXPLICIT=0
PORT_FLAG=""
DATA_DIR_FLAG=""
DOMAIN_FLAG=""

# --- presentation -----------------------------------------------------------
if [[ -t 1 && -z "${NO_COLOR:-}" && "${TERM:-dumb}" != "dumb" ]]; then
  C_RESET=$'\033[0m'; C_BOLD=$'\033[1m'; C_DIM=$'\033[2m'
  C_ORANGE=$'\033[38;5;208m'; C_LIME=$'\033[38;5;154m'
  C_CYAN=$'\033[38;5;81m'; C_AMBER=$'\033[38;5;214m'
  C_RED=$'\033[38;5;203m'; C_VIOLET=$'\033[38;5;141m'
else
  C_RESET=""; C_BOLD=""; C_DIM=""; C_ORANGE=""; C_LIME=""
  C_CYAN=""; C_AMBER=""; C_RED=""; C_VIOLET=""
fi

banner() {
  printf '%s' "$C_ORANGE"
  cat <<'BANNER'
        /\    /\
       /  \__/  \        S P I F F O   P A N E L
      |  o    o  |       ---------------------------
      |     __   |       Your server. Your rules.
       \   /  \  /       No surprises.
        \_/    \_/
BANNER
  printf '%s' "$C_RESET"
  printf '  %sDockerized Project Zomboid control plane - installer v%s%s\n' \
    "$C_DIM" "$VERSION" "$C_RESET"
}

hr() { printf '%s------------------------------------------------------------%s\n' "$C_DIM" "$C_RESET"; }
step() { printf '\n%s[%s/8]%s %s%s%s\n' "$C_ORANGE" "$1" "$C_RESET" "$C_BOLD" "$2" "$C_RESET"; }
info() { printf '  %s\n' "$*"; }
ok()   { printf '  %s[ok]%s %s\n' "$C_LIME" "$C_RESET" "$*"; }
warn() { printf '  %s[!]%s  %s\n' "$C_AMBER" "$C_RESET" "$*" >&2; }
note() { printf '  %s%s%s\n' "$C_DIM" "$*" "$C_RESET"; }
die()  { printf '\n  %s[fail]%s %s\n' "$C_RED" "$C_RESET" "$*" >&2; exit 1; }
dry_note() { printf '  %s[dry-run]%s %s\n' "$C_CYAN" "$C_RESET" "$*"; }

usage() {
  banner
  cat <<'USAGE'

Usage: ./install.sh [options]

Runtime:
  --dind                 Private Docker daemon (default, recommended)
  --socket               Use the host Docker socket (root-equivalent)
  --dev                  Development stack: cargo-watch API, debug logs
  --port N               Panel web port (default 8080)
  --data-dir PATH        Bind data + backups to PATH instead of volumes
  --domain NAME          Public hostname hint for URLs / reverse proxy

Non-interactive:
  -y, --yes              Assume yes for confirmation prompts
  --non-interactive      Never prompt; use flags, environment, old .env
  --dry-run              Print the plan; write/build/start nothing
  --no-start             Configure and prepare, do not start
  --skip-build           Reuse existing api/web/PZ images
  --build-pz             Build spiffo/pz-server (default)
  --no-build-pz          Do not build the PZ image
  -h, --help             This help

Examples:
  ./install.sh
  ./install.sh --yes --port 9090
  ./install.sh --socket --non-interactive
  ./install.sh --dry-run --non-interactive
  ./install.sh --dev

Data is kept in Docker volumes unless --data-dir is used. Existing .env is
backed up; secrets are preserved across runs. Docker is never installed by
this script and nothing is downloaded with curl | sh.
USAGE
}

trap 'on_error $LINENO' ERR
on_error() {
  local status=$? line="${1:-?}"
  (( status == 0 )) && return 0
  printf '\n  %s[fail]%s unexpected failure at line %s (status %s)\n' \
    "$C_RED" "$C_RESET" "$line" "$status" >&2
  if [[ -f .env ]] && command -v docker >/dev/null 2>&1; then
    set +e
    printf '\n  Recent service state:\n'
    compose_cmd ps 2>&1 | sed 's/^/    /' | tail -n 20
    compose_cmd logs --tail=40 api web 2>&1 | sed 's/^/    /' | tail -n 80
  fi
  printf '\n  Diagnostics: ./scripts/doctor.sh\n' >&2
  exit "$status"
}

ENV_TMP=""
cleanup_tmp() {
  [[ -n "$ENV_TMP" && -f "$ENV_TMP" ]] && rm -f "$ENV_TMP"
  return 0
}
trap cleanup_tmp EXIT

# --- argument parsing -------------------------------------------------------
while (( $# )); do
  case "$1" in
    --help|-h) usage; exit 0 ;;
    --yes|-y) ASSUME_YES=1; shift ;;
    --dind) MODE="dind"; MODE_EXPLICIT=1; shift ;;
    --socket) MODE="socket"; MODE_EXPLICIT=1; shift ;;
    --dev) DEV=1; shift ;;
    --port) [[ $# -ge 2 ]] || die "--port needs a value"; PORT_FLAG="$2"; shift 2 ;;
    --port=*) PORT_FLAG="${1#*=}"; shift ;;
    --non-interactive) NON_INTERACTIVE=1; shift ;;
    --data-dir) [[ $# -ge 2 ]] || die "--data-dir needs a path"; DATA_DIR_FLAG="$2"; shift 2 ;;
    --data-dir=*) DATA_DIR_FLAG="${1#*=}"; shift ;;
    --domain) [[ $# -ge 2 ]] || die "--domain needs a name"; DOMAIN_FLAG="$2"; shift 2 ;;
    --domain=*) DOMAIN_FLAG="${1#*=}"; shift ;;
    --no-start) NO_START=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --build-pz) BUILD_PZ=1; shift ;;
    --no-build-pz) BUILD_PZ=0; shift ;;
    --) shift; break ;;
    *) die "unknown option: $1 (try --help)" ;;
  esac
done

if (( NON_INTERACTIVE )) || [[ ! -t 0 ]] || [[ ! -t 1 ]]; then
  INTERACTIVE=0
fi
if (( NON_INTERACTIVE )); then
  INTERACTIVE=0
fi

# --- helpers ----------------------------------------------------------------
env_value() {
  local key="$1" file="${2:-.env}" line
  [[ -f "$file" ]] || return 0
  line="$(grep -m1 -E "^${key}=" "$file" 2>/dev/null || true)"
  [[ -n "$line" ]] || return 0
  line="${line#*=}"
  line="${line%$'\r'}"
  if [[ "$line" == \"*\" && "$line" == *\" ]]; then
    line="${line:1:${#line}-2}"
  fi
  printf '%s' "$line"
}

# CLI flag > environment > existing .env > default
choose() {
  local flag="$1" envname="$2" old="$3" fallback="$4"
  if [[ -n "$flag" ]]; then printf '%s' "$flag"
  elif [[ -n "${!envname:-}" ]]; then printf '%s' "${!envname}"
  elif [[ -n "$old" ]]; then printf '%s' "$old"
  else printf '%s' "$fallback"
  fi
}

ask() {
  local label="$1" default="$2" input=""
  if (( ! INTERACTIVE )); then
    ASK_REPLY="$default"
    printf '  %s: %s%s (default)%s\n' "$label" "$C_CYAN" "$default" "$C_RESET"
    return 0
  fi
  printf '  %s [%s%s%s]: ' "$label" "$C_CYAN" "$default" "$C_RESET"
  IFS= read -r input || input=""
  ASK_REPLY="${input:-$default}"
}

ask_yes_no() {
  local prompt="$1" default="${2:-n}" input="" suffix="[y/N]"
  [[ "$default" == "y" ]] && suffix="[Y/n]"
  if (( ASSUME_YES )); then return 0; fi
  if (( ! INTERACTIVE )); then [[ "$default" == "y" ]]; return; fi
  printf '  %s %s ' "$prompt" "$suffix"
  IFS= read -r input || input=""
  input="${input:-$default}"
  [[ "$input" =~ ^[Yy] ]]
}

is_true() {
  case "${1,,}" in 1|true|yes|on) return 0 ;; *) return 1 ;; esac
}

mem_to_mb() {
  local v="${1,,}" n unit
  [[ "$v" =~ ^([0-9]+)([mg])$ ]] || return 1
  n="${BASH_REMATCH[1]}"; unit="${BASH_REMATCH[2]}"
  if [[ "$unit" == "g" ]]; then printf '%s' $((n * 1024)); else printf '%s' "$n"; fi
}

valid_port() { [[ "$1" =~ ^[0-9]+$ ]] && (( 10#$1 >= 1 && 10#$1 <= 65535 )); }

range_valid() {
  [[ "$1" =~ ^([0-9]+)-([0-9]+)$ ]] || return 1
  local a="${BASH_REMATCH[1]}" b="${BASH_REMATCH[2]}"
  (( a >= 1 && b <= 65535 && a <= b ))
}

port_in_range() {
  local p="$1" range="$2"
  range_valid "$range" || return 1
  local a="${range%%-*}" b="${range##*-}"
  (( 10#$p >= a && 10#$p <= b ))
}



# Canonicalise and reject dangerous bind paths before any chmod/chown.
validate_bind_path() {
  local label="$1" raw="$2" canonical
  [[ -n "$raw" ]] || { printf '%s' ""; return 0; }
  [[ "$raw" == /* ]] || die "$label must be an absolute path (got: $raw)"
  [[ "$raw" != *:* ]] || die "$label must not contain ':' (Compose bind syntax)"
  [[ "$raw" != *$'\n'* ]] || die "$label must not contain a newline"
  canonical="$(realpath -m -- "$raw" 2>/dev/null)" || die "$label cannot be resolved: $raw"
  [[ "$canonical" != *:* ]] || die "$label resolves to a path containing ':'"
  case "$canonical/" in
    //|/etc/*|/usr/*|/bin/*|/sbin/*|/boot/*|/proc/*|/sys/*|/dev/*|/run/*)
      die "$label must not be inside a system directory: $canonical" ;;
  esac
  case "$canonical" in
    /|/etc|/usr|/bin|/sbin|/boot|/proc|/sys|/dev|/run|/home|/root|/var|/tmp|/opt|/srv|/mnt|/media)
      die "$label must be a dedicated subdirectory, not $canonical" ;;
  esac
  printf '%s' "$canonical"
}

# Prepare an owned bind directory. Creation and chmod happen only for missing
# or empty directories owned by the invoking user; existing non-empty data is
# never chmod/chown-ed automatically.
BIND_PATHS=()
BIND_LABELS=()
BIND_CHMOD=()
bind_check_dir() {
  local dir="$1" label="$2" ignore="$3" owner entries
  if [[ -e "$dir" ]]; then
    [[ -d "$dir" ]] || die "$label is not a directory: $dir"
    owner="$(stat -c %u "$dir")"
    entries="$(find "$dir" -mindepth 1 -maxdepth 1 \
      ${ignore:+! -name "$ignore"} -print -quit 2>/dev/null || true)"
    if [[ -n "$entries" ]]; then
      [[ "$owner" == "10001" ]] \
        || die "$label is not empty and is owned by uid $owner; refusing to change its permissions. Run: sudo chown -R 10001:10001 '$dir'"
      BIND_CHMOD+=(0)
    elif [[ "$owner" == "10001" ]]; then
      BIND_CHMOD+=(0)
    elif [[ "$owner" == "$EUID" ]]; then
      BIND_CHMOD+=(1)
    else
      die "$label is empty but owned by uid $owner; refusing to chmod. Run: sudo chown 10001:10001 '$dir'"
    fi
  else
    mkdir -p -- "$dir" || die "$label cannot be created (check parent permissions): $dir"
    BIND_CHMOD+=(1)
  fi
  BIND_PATHS+=("$dir")
  BIND_LABELS+=("$label")
}

bind_finalize_dirs() {
  local i dir label owner
  for i in "${!BIND_PATHS[@]}"; do
    dir="${BIND_PATHS[$i]}"; label="${BIND_LABELS[$i]}"
    if [[ "${BIND_CHMOD[$i]}" == "1" ]]; then
      chmod 750 -- "$dir" || die "cannot chmod $dir"
    fi
    owner="$(stat -c %u "$dir")"
    [[ "$owner" == "10001" ]] && continue
    if [[ "$EUID" -eq 0 ]]; then
      chown 10001:10001 "$dir" && continue
      die "cannot chown $dir to 10001"
    fi
    if (( INTERACTIVE )); then
      printf '  %s is owned by uid %s; the api runs as 10001.\n' "$dir" "$owner"
      printf '  Run sudo chown 10001:10001? [y/N] '
      local yes=""; IFS= read -r yes || yes=""
      if [[ "$yes" =~ ^[Yy] ]] && sudo chown 10001:10001 "$dir"; then
        continue
      fi
    fi
    die "$label must be owned by uid 10001. Run: sudo chown -R 10001:10001 '$dir' and rerun"
  done
}

command_missing_help() {
  cat <<'EOF'
  Docker Engine and the Compose v2 plugin are required.
  This installer never installs Docker and never runs curl | sh.

  Debian / Ubuntu:
    sudo apt-get update
    sudo apt-get install -y docker.io docker-compose-v2
    sudo systemctl enable --now docker
    sudo usermod -aG docker "$USER"      # then log out and back in

  Fedora:
    sudo dnf install -y docker docker-compose
    sudo systemctl enable --now docker
    sudo usermod -aG docker "$USER"

  Arch:
    sudo pacman -S docker docker-compose
    sudo systemctl enable --now docker
    sudo usermod -aG docker "$USER"

  Official install guide: https://docs.docker.com/engine/install/
EOF
}

port_in_use() {
  local port="$1" proto="${2:-tcp}"
  if command -v ss >/dev/null 2>&1; then
    if [[ "$proto" == udp ]]; then
      ss -H -lun "sport = :${port}" 2>/dev/null | grep -q . && return 0
    else
      ss -H -ltn "sport = :${port}" 2>/dev/null | grep -q . && return 0
    fi
    return 1
  fi
  if [[ "$proto" == tcp ]]; then
    (exec 3<>"/dev/tcp/127.0.0.1/${port}") 2>/dev/null && return 0
  fi
  return 1
}

OUR_PORTS=" "
load_our_ports() {
  local names c host
  OUR_PORTS=" "
  command -v docker >/dev/null 2>&1 || return 0
  names="$(docker ps --filter name=spiffo- --format '{{.Names}}' 2>/dev/null || true)"
  for c in $names; do
    while read -r _ host; do
      [[ -n "$host" ]] || continue
      OUR_PORTS+="${host##*:} "
    done < <(docker port "$c" 2>/dev/null | awk '{print $1, $3}')
  done
}

is_our_mapping() {
  [[ " $OUR_PORTS " == *" $1 "* ]]
}

# Print the first port in RANGE that is in use and not owned by this stack.
range_conflict() {
  local proto="$1" range="$2" start end p
  start="${range%%-*}"; end="${range##*-}"
  for ((p = start; p <= end; p++)); do
    if port_in_use "$p" "$proto" && ! is_our_mapping "$p"; then
      printf '%s' "$p"
      return 0
    fi
  done
  return 1
}

spin_wait() {
  local label="$1" timeout="$2"; shift 2
  local start=$SECONDS i=0 frames='|/-\'
  while (( SECONDS - start < timeout )); do
    if "$@"; then
      if [[ -t 1 ]]; then printf '\r  %s[ok]%s %-44s\n' "$C_LIME" "$C_RESET" "$label"; fi
      return 0
    fi
    if [[ -t 1 ]]; then
      printf '\r  %s%s%s %-52s (%ss)' "$C_CYAN" "${frames:i:1}" "$C_RESET" "$label" "$((SECONDS - start))"
      i=$(( (i + 1) % 4 ))
    fi
    sleep 1
  done
  if [[ -t 1 ]]; then printf '\r  %s[!!]%s %-52s (%ss)\n' "$C_RED" "$C_RESET" "$label" "$timeout"; fi
  return 1
}

dind_healthy() {
  [[ "$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' spiffo-dind 2>/dev/null || true)" == "healthy" ]]
}
api_healthy() { curl -fsS --max-time 2 -o /dev/null "http://127.0.0.1:${PANEL_PORT}/api/v1/health" 2>/dev/null; }
web_healthy() { curl -fsS --max-time 2 -o /dev/null "http://127.0.0.1:${PANEL_PORT}/healthz" 2>/dev/null; }
dockerproxy_ready() {
  docker exec spiffo-api curl -fsS --max-time 2 http://dockerproxy:2375/_ping >/dev/null 2>&1
}

set_env() {
  local key="$1" val="$2" file="$3" tmp
  tmp="$(mktemp "$ROOT_DIR/.env.set.XXXXXX")"
  if ! KEY="$key" VAL="$val" awk '
    BEGIN { k = ENVIRON["KEY"]; v = ENVIRON["VAL"]; done = 0 }
    index($0, k "=") == 1 { if (!done) { print k "=" v; done = 1 } next }
    { print }
    END { if (!done) print k "=" v }
  ' "$file" > "$tmp"; then
    rm -f "$tmp"
    return 1
  fi
  mv "$tmp" "$file"
}

compose_files=(-f docker-compose.yml)
compose_profiles="dind"
configure_compose_mode() {
  compose_files=(-f docker-compose.yml)
  if [[ "$MODE" == "socket" ]]; then
    compose_files+=(-f deploy/socket.override.yml)
    compose_profiles=""
  else
    compose_profiles="dind"
  fi
  if (( DEV )); then
    compose_files+=(-f deploy/dev.override.yml)
  fi
  return 0
}

compose_cmd() {
  env COMPOSE_PROFILES="$compose_profiles" \
    docker compose --env-file .env "${compose_files[@]}" "$@"
}

compose_cmd_example() {
  env COMPOSE_PROFILES="$compose_profiles" \
    docker compose --env-file .env.example "${compose_files[@]}" "$@"
}

show_failure_logs() {
  local reason="$1"
  printf '\n  %s[fail]%s %s\n' "$C_RED" "$C_RESET" "$reason" >&2
  set +e
  printf '\n  Container state:\n'
  compose_cmd ps 2>&1 | sed 's/^/    /' | tail -n 20
  printf '\n  Last logs:\n'
  local services=(api web)
  [[ "$MODE" == "dind" ]] && services+=(dind)
  compose_cmd logs --tail=60 "${services[@]}" 2>&1 | sed 's/^/    /' | tail -n 120
  set -e
  cat >&2 <<EOF

  What to check:
    - dind needs a host Docker daemon that allows --privileged. Rootless Docker
      cannot run dind; use --socket instead.
    - Port ${PANEL_PORT} and the PZ ranges must be free. ./scripts/doctor.sh
      reports conflicts.
    - Disk: dind stores images and PZ worlds in the spiffo_dind-storage volume.
    - Logs: docker compose logs -f api web
    - The stack is left running for inspection; stop it with:
        docker compose down
EOF
  exit 1
}

# --- preflight --------------------------------------------------------------
banner
step 1 "Preflight"

[[ -f docker-compose.yml && -f .env.example && -f deploy/nginx.conf ]] \
  || die "run this script from the Spiffo Panel repository root"
ok "repository layout"

if [[ "$(uname -s)" != "Linux" ]]; then
  if (( DRY_RUN )); then warn "Linux is required for production (detected $(uname -s))"
  else die "Spiffo Panel targets Linux hosts; detected $(uname -s)"; fi
else
  ok "Linux host"
fi

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ok "architecture $ARCH" ;;
  aarch64|arm64) warn "arm64: the panel runs, but Project Zomboid app 380870 is x86_64-only" ;;
  *) warn "untested architecture: $ARCH" ;;
esac

for tool in curl openssl realpath; do
  command -v "$tool" >/dev/null 2>&1 || die "$tool is required (install it with your package manager)"
done
ok "curl, openssl and realpath"

HOST_MB="$(awk '/MemTotal/ {printf "%d", $2 / 1024}' /proc/meminfo 2>/dev/null || printf '0')"
HOST_CPUS="$(nproc 2>/dev/null || printf '2')"
(( HOST_MB >= 4096 )) && ok "memory ${HOST_MB} MB" \
  || warn "only ${HOST_MB} MB RAM; 4 GB+ recommended for panel + one PZ server"

DISK_PATH="$ROOT_DIR"
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  DISK_PATH="$(docker info --format '{{.DockerRootDir}}' 2>/dev/null || printf '%s' "$ROOT_DIR")"
  [[ -d "$DISK_PATH" ]] || DISK_PATH="$ROOT_DIR"
fi
AVAIL_GB="$(df -Pk "$DISK_PATH" | awk 'NR==2 {printf "%d", $4 / 1024 / 1024}')"
(( AVAIL_GB >= 20 )) && ok "disk ${AVAIL_GB} GB free at $DISK_PATH" \
  || warn "only ${AVAIL_GB} GB free at $DISK_PATH; 20 GB+ recommended for images and worlds"

HAVE_DOCKER=1
if ! command -v docker >/dev/null 2>&1; then
  HAVE_DOCKER=0
  command_missing_help
  if (( DRY_RUN )); then warn "dry-run: continuing without Docker"
  else die "Docker is not installed"; fi
elif ! docker info >/dev/null 2>&1; then
  HAVE_DOCKER=0
  cat >&2 <<'EOF'
  Docker is installed but the daemon is not reachable.
  Check: systemctl status docker
  Permission denied? Add your user to the docker group, then log out/in:
    sudo usermod -aG docker "$USER"
  Rootless Docker: dind is unsupported; use --socket.
EOF
  if (( DRY_RUN )); then warn "dry-run: continuing without a reachable daemon"
  else die "cannot talk to the Docker daemon"; fi
else
  DOCKER_VERSION="$(docker version --format '{{.Server.Version}}' 2>/dev/null || printf 'unknown')"
  ok "Docker $DOCKER_VERSION"
fi

if (( HAVE_DOCKER )) && ! docker compose version >/dev/null 2>&1; then
  HAVE_DOCKER=0
  command_missing_help
  if (( DRY_RUN )); then warn "dry-run: continuing without the Compose plugin"
  else die "the Docker Compose v2 plugin is missing"; fi
elif (( HAVE_DOCKER )); then
  COMPOSE_VER="$(docker compose version --short 2>/dev/null | sed 's/^v//' | cut -d- -f1)"
  ok "Compose ${COMPOSE_VER:-v2}"
  if [[ -n "$COMPOSE_VER" ]] && ! awk -v v="$COMPOSE_VER" 'BEGIN {
        split(v, a, "."); exit !(a[1] > 2 || (a[1] == 2 && a[2] >= 24))
      }'; then
    warn "Compose $COMPOSE_VER is old; v2.24+ is required"
    warn "for env_file.required and named build contexts"
  fi
fi

if (( HAVE_DOCKER )) && docker info --format '{{.SecurityOptions}}' 2>/dev/null | grep -q rootless; then
  warn "rootless Docker detected: --dind will not work, use --socket"
fi

# --- configuration ----------------------------------------------------------
step 2 "Configuration"

OLD_PORT="$(env_value PANEL_PORT .env)"
OLD_DATA="$(env_value SPIFFO_DATA_DIR .env)"
OLD_DOMAIN="$(env_value SPIFFO_DOMAIN .env)"
OLD_CPUS="$(env_value SPIFFO_DIND_CPUS .env)"
OLD_MEM="$(env_value SPIFFO_DIND_MEMORY .env)"
OLD_PIDS="$(env_value SPIFFO_DIND_PIDS .env)"
OLD_DISK="$(env_value SPIFFO_DIND_DISK_GB .env)"
OLD_PROFILES="$(env_value COMPOSE_PROFILES .env)"
OLD_DOCKER_HOST="$(env_value SPIFFO_DOCKER_HOST .env)"
OLD_VERSION="$(env_value SPIFFO_VERSION .env)"
OLD_PZ_IMAGE="$(env_value SPIFFO_PZ_IMAGE .env)"
OLD_UDP_RANGE="$(env_value SPIFFO_PZ_UDP_RANGE .env)"
OLD_TCP_RANGE="$(env_value SPIFFO_PZ_TCP_RANGE .env)"
OLD_RUNTIME="$(env_value SPIFFO_RUNTIME .env)"

if [[ -z "$MODE" ]]; then
  if [[ "$OLD_DOCKER_HOST" == *docker.sock* ]]; then
    MODE="socket"
  elif [[ "$OLD_PROFILES" == *dind* ]]; then
    MODE="dind"
  else
    MODE="dind"
  fi
fi

if (( INTERACTIVE )) && (( ! MODE_EXPLICIT )); then
  info "Runtime mode:"
  note "  1) dind   private Docker daemon, isolated, recommended"
  note "  2) socket host Docker socket, root-equivalent, advanced"
  local_mode=""
  printf '  Mode [dind/socket] (%s%s%s): ' "$C_CYAN" "$MODE" "$C_RESET"
  IFS= read -r local_mode || local_mode=""
  [[ -n "$local_mode" ]] && MODE="$local_mode"
fi
MODE="${MODE,,}"
[[ "$MODE" == "dind" || "$MODE" == "socket" ]] \
  || die "runtime mode must be dind or socket (got: $MODE)"

if [[ "$MODE" == "socket" ]]; then
  warn "socket mode is root-equivalent: the panel controls host Docker"
  if (( INTERACTIVE )) && (( ! ASSUME_YES )); then
    if ! ask_yes_no "Continue with socket mode?" "n"; then
      MODE="dind"
      info "switched back to dind"
    fi
  fi
  if [[ "$MODE" == "socket" ]]; then
    DOCKER_SOCK="$(choose "" SPIFFO_DOCKER_SOCK "$(env_value SPIFFO_DOCKER_SOCK .env)" "/var/run/docker.sock")"
    [[ "$DOCKER_SOCK" == "~"* ]] && DOCKER_SOCK="${DOCKER_SOCK/#\~/$HOME}"
    [[ "$DOCKER_SOCK" == /* ]] || die "SPIFFO_DOCKER_SOCK must be an absolute path"
    DOCKER_SOCK="$(realpath -m -- "$DOCKER_SOCK")"
    [[ -S "$DOCKER_SOCK" ]] \
      || die "Docker socket not found: $DOCKER_SOCK (rootless: set SPIFFO_DOCKER_SOCK=\$XDG_RUNTIME_DIR/docker.sock)"
    DOCKER_SOCKET_GID="$(choose "" SPIFFO_DOCKER_GID "$(stat -c %g "$DOCKER_SOCK" 2>/dev/null || printf '0')" "0")"
    ok "host Docker socket $DOCKER_SOCK gid $DOCKER_SOCKET_GID"
  fi
else
  DOCKER_SOCK=""
  DOCKER_SOCKET_GID=""
fi
configure_compose_mode

PANEL_PORT="$(choose "$PORT_FLAG" PANEL_PORT "$OLD_PORT" "8080")"
if (( INTERACTIVE )); then
  ask "Panel web port" "$PANEL_PORT"
  PANEL_PORT="$ASK_REPLY"
  while ! valid_port "$PANEL_PORT"; do
    warn "invalid panel port: $PANEL_PORT"
    ask "Panel web port" "8080"; PANEL_PORT="$ASK_REPLY"
  done
else
  valid_port "$PANEL_PORT" || die "invalid panel port: $PANEL_PORT"
fi

DATA_DIR="$(choose "$DATA_DIR_FLAG" SPIFFO_DATA_DIR "$OLD_DATA" "")"
OLD_BACKUP="$(env_value SPIFFO_BACKUP_DIR .env)"
if [[ -n "$DATA_DIR" ]]; then
  [[ "$DATA_DIR" == "~"* ]] && DATA_DIR="${DATA_DIR/#\~/$HOME}"
  if [[ -n "${SPIFFO_BACKUP_DIR:-}" ]]; then
    BACKUP_DIR="$SPIFFO_BACKUP_DIR"
  elif [[ "$DATA_DIR" == "$OLD_DATA" && -n "$OLD_BACKUP" ]]; then
    BACKUP_DIR="$OLD_BACKUP"
  else
    BACKUP_DIR="$DATA_DIR/backups"
  fi
else
  BACKUP_DIR="$(choose "" SPIFFO_BACKUP_DIR "$OLD_BACKUP" "")"
  [[ "$BACKUP_DIR" == "~"* ]] && BACKUP_DIR="${BACKUP_DIR/#\~/$HOME}"
fi

DOMAIN="$(choose "$DOMAIN_FLAG" SPIFFO_DOMAIN "$OLD_DOMAIN" "")"
DOMAIN="${DOMAIN#http://}"; DOMAIN="${DOMAIN#https://}"; DOMAIN="${DOMAIN%%/*}"; DOMAIN="${DOMAIN%%:*}"
if [[ -n "$DOMAIN" && ! "$DOMAIN" =~ ^[A-Za-z0-9.-]+$ ]]; then
  warn "domain looks unusual: $DOMAIN (hostname only, no scheme/path/port)"
fi

if (( INTERACTIVE )); then
  ask "Public domain (optional, hostname only)" "$DOMAIN"
  DOMAIN="${ASK_REPLY#http://}"; DOMAIN="${DOMAIN#https://}"; DOMAIN="${DOMAIN%%/*}"; DOMAIN="${DOMAIN%%:*}"
  ask "Data dir (empty = Docker named volume, absolute path)" "$DATA_DIR"
  DATA_DIR="${ASK_REPLY%/}"
  if [[ -n "$DATA_DIR" ]]; then
    [[ "$DATA_DIR" == "~"* ]] && DATA_DIR="${DATA_DIR/#\~/$HOME}"
    if [[ -n "${SPIFFO_BACKUP_DIR:-}" ]]; then
      backup_default="$SPIFFO_BACKUP_DIR"
    elif [[ "$DATA_DIR" == "$OLD_DATA" && -n "$OLD_BACKUP" ]]; then
      backup_default="$OLD_BACKUP"
    else
      backup_default="$DATA_DIR/backups"
    fi
    ask "Backups dir (absolute path)" "$backup_default"
    BACKUP_DIR="${ASK_REPLY%/}"
    [[ "$BACKUP_DIR" == "~"* ]] && BACKUP_DIR="${BACKUP_DIR/#\~/$HOME}"
  fi
fi

# Canonicalise before any filesystem mutation, reject system paths/symlink
# escapes/colons, then enforce a no-parent-cycle relationship.
DATA_DIR="$(validate_bind_path "Data dir" "$DATA_DIR")"
BACKUP_DIR="$(validate_bind_path "Backups dir" "$BACKUP_DIR")"
if [[ -n "$DATA_DIR" && "$BACKUP_DIR" == "$DATA_DIR" ]]; then
  die "the backups dir must differ from the data dir"
fi
if [[ -n "$DATA_DIR" && -n "$BACKUP_DIR" && "$DATA_DIR" == "$BACKUP_DIR"/* ]]; then
  die "the backups dir must not be a parent of the data dir"
fi

# Resource defaults sized for the host.
if (( HOST_MB >= 32768 )); then DEFAULT_MEM="16g"
elif (( HOST_MB >= 16384 )); then DEFAULT_MEM="8g"
elif (( HOST_MB >= 8192 )); then DEFAULT_MEM="4g"
else DEFAULT_MEM="2g"; fi
DEFAULT_CPUS="$HOST_CPUS"
(( DEFAULT_CPUS > 4 )) && DEFAULT_CPUS=4
(( DEFAULT_CPUS < 1 )) && DEFAULT_CPUS=1
DEFAULT_DISK=50
(( AVAIL_GB < 60 )) && DEFAULT_DISK=25

DIND_CPUS="$(choose "" SPIFFO_DIND_CPUS "$OLD_CPUS" "$DEFAULT_CPUS")"
DIND_MEMORY="$(choose "" SPIFFO_DIND_MEMORY "$OLD_MEM" "$DEFAULT_MEM")"
DIND_PIDS="$(choose "" SPIFFO_DIND_PIDS "$OLD_PIDS" "4096")"
DIND_DISK="$(choose "" SPIFFO_DIND_DISK_GB "$OLD_DISK" "$DEFAULT_DISK")"

if [[ "$MODE" == "dind" ]]; then
  if (( INTERACTIVE )); then
    info "dind limits (minimum: 1 CPU, 2g RAM, 512 pids, 20 GB budget)"
    ask "dind CPUs" "$DIND_CPUS"; DIND_CPUS="$ASK_REPLY"
    ask "dind memory (m/g)" "$DIND_MEMORY"; DIND_MEMORY="$ASK_REPLY"
    ask "dind pids limit" "$DIND_PIDS"; DIND_PIDS="$ASK_REPLY"
    ask "dind disk budget GB" "$DIND_DISK"; DIND_DISK="$ASK_REPLY"
  fi
  [[ "$DIND_CPUS" =~ ^[0-9]+([.][0-9]+)?$ ]] \
    || die "SPIFFO_DIND_CPUS must be a number like 2 or 2.5 (got: $DIND_CPUS)"
  awk -v c="$DIND_CPUS" 'BEGIN { exit !(c >= 1) }' \
    || die "SPIFFO_DIND_CPUS must be at least 1"
  DIND_MEM_MB="$(mem_to_mb "$DIND_MEMORY")" \
    || die "SPIFFO_DIND_MEMORY must look like 4g or 4096m (got: $DIND_MEMORY)"
  (( DIND_MEM_MB >= 2048 )) || die "SPIFFO_DIND_MEMORY must be at least 2048m"
  (( DIND_MEM_MB <= HOST_MB )) \
    || die "SPIFFO_DIND_MEMORY (${DIND_MEM_MB} MB) exceeds host RAM (${HOST_MB} MB)"
  (( DIND_MEM_MB > HOST_MB * 85 / 100 )) \
    && warn "dind memory is >85% of host RAM; leave room for the OS and page cache"
  [[ "$DIND_PIDS" =~ ^[0-9]+$ ]] && (( DIND_PIDS >= 512 )) \
    || die "SPIFFO_DIND_PIDS must be an integer >= 512"
  [[ "$DIND_DISK" =~ ^[0-9]+$ ]] && (( DIND_DISK >= 20 )) \
    || die "SPIFFO_DIND_DISK_GB must be an integer >= 20"
  if awk -v c="$DIND_CPUS" -v h="$HOST_CPUS" 'BEGIN { exit !(c > h) }'; then
    warn "dind CPUs ($DIND_CPUS) exceed host CPUs ($HOST_CPUS)"
  fi
  if (( AVAIL_GB < DIND_DISK )); then
    warn "dind disk budget ${DIND_DISK} GB exceeds free space (${AVAIL_GB} GB at $DISK_PATH)"
  fi
else
  mem_to_mb "$DIND_MEMORY" >/dev/null 2>&1 \
    || die "SPIFFO_DIND_MEMORY must look like 4g or 4096m (got: $DIND_MEMORY)"
  [[ "$DIND_PIDS" =~ ^[0-9]+$ ]] && (( DIND_PIDS >= 512 )) \
    || die "SPIFFO_DIND_PIDS must be an integer >= 512"
  ok "socket mode: dind limits are stored but not applied"
fi

UDP_RANGE="$(choose "" SPIFFO_PZ_UDP_RANGE "$OLD_UDP_RANGE" "16261-16300")"
TCP_RANGE="$(choose "" SPIFFO_PZ_TCP_RANGE "$OLD_TCP_RANGE" "27015-27040")"

if (( INTERACTIVE )); then
  while :; do
    ask "PZ game UDP range" "$UDP_RANGE"; UDP_RANGE="$ASK_REPLY"
    if ! range_valid "$UDP_RANGE"; then
      warn "range must look like 16261-16300"; continue
    fi
    conflict="$(range_conflict udp "$UDP_RANGE" || true)"
    if [[ -n "$conflict" ]]; then
      warn "UDP $conflict is already in use; choose another range"; continue
    fi
    break
  done
  while :; do
    ask "PZ RCON TCP range" "$TCP_RANGE"; TCP_RANGE="$ASK_REPLY"
    if ! range_valid "$TCP_RANGE"; then
      warn "range must look like 27015-27040"; continue
    fi
    if [[ "$MODE" == "socket" ]]; then
      conflict="$(range_conflict tcp "$TCP_RANGE" || true)"
      if [[ -n "$conflict" ]]; then
        warn "TCP $conflict is already in use; choose another range"; continue
      fi
    fi
    break
  done
else
  range_valid "$UDP_RANGE" || die "SPIFFO_PZ_UDP_RANGE must look like 16261-16300"
  range_valid "$TCP_RANGE" || die "SPIFFO_PZ_TCP_RANGE must look like 27015-27040"
fi

if port_in_range "$PANEL_PORT" "$UDP_RANGE" || port_in_range "$PANEL_PORT" "$TCP_RANGE"; then
  die "panel port $PANEL_PORT overlaps a PZ port range; choose another --port"
fi
if [[ "$PANEL_PORT" == "2375" || "$PANEL_PORT" == "2376" ]]; then
  die "panel port $PANEL_PORT is reserved for the Docker API"
fi

# Host port checks happen before anything is written or started.
load_our_ports
if port_in_use "$PANEL_PORT" tcp; then
  if is_our_mapping "$PANEL_PORT"; then
    ok "panel port $PANEL_PORT is owned by the existing Spiffo stack"
  elif (( DRY_RUN )); then
    warn "panel port $PANEL_PORT is already in use"
  else
    die "port $PANEL_PORT is already in use; choose another with --port N"
  fi
else
  ok "panel port $PANEL_PORT is free"
fi

conflict="$(range_conflict udp "$UDP_RANGE" || true)"
if [[ -z "$conflict" ]]; then
  ok "PZ UDP range $UDP_RANGE free"
elif (( DRY_RUN )); then
  warn "PZ UDP port $conflict in $UDP_RANGE is already in use"
else
  die "PZ UDP port $conflict in $UDP_RANGE is in use; set SPIFFO_PZ_UDP_RANGE to free ports"
fi

if [[ "$MODE" == "socket" ]]; then
  conflict="$(range_conflict tcp "$TCP_RANGE" || true)"
  if [[ -n "$conflict" ]]; then
    if (( DRY_RUN )); then
      warn "PZ RCON TCP port $conflict in $TCP_RANGE is already in use"
    else
      die "PZ RCON TCP port $conflict in $TCP_RANGE is in use; set SPIFFO_PZ_TCP_RANGE to free ports"
    fi
  fi
  warn "socket mode: the backend publishes PZ RCON on 0.0.0.0 in $TCP_RANGE"
  warn "firewall that TCP range from the internet; RCON is plaintext"
else
  ok "PZ RCON TCP range $TCP_RANGE stays inside dind (no host mapping)"
fi

if (( INTERACTIVE )) && (( ! DRY_RUN )) && (( ! ASSUME_YES )) && (( ! NON_INTERACTIVE )); then
  if ! ask_yes_no "Write this configuration and continue?" "y"; then
    info "cancelled; nothing was changed"
    exit 0
  fi
fi

# --- secrets and .env -------------------------------------------------------
step 3 "Secrets and .env"
OLD_ADMIN="$(env_value SPIFFO_ADMIN_PASSWORD .env)"
OLD_JWT="$(env_value SPIFFO_JWT_SECRET .env)"
OLD_STEAM="$(env_value SPIFFO_STEAM_API_KEY .env)"

ADMIN_PASSWORD="$(choose "" SPIFFO_ADMIN_PASSWORD "$OLD_ADMIN" "")"
if [[ -z "$ADMIN_PASSWORD" ]] && (( INTERACTIVE )); then
  printf '  Bootstrap an admin password now? (No = first-run setup wizard) [y/N] '
  boot=""; IFS= read -r boot || boot=""
  if [[ "$boot" =~ ^[Yy] ]]; then
    ADMIN_PASSWORD="$(openssl rand -hex 16)"
    ok "bootstrap admin generated (stored in .env, not printed)"
  fi
fi
if [[ -n "$ADMIN_PASSWORD" && ${#ADMIN_PASSWORD} -lt 8 ]]; then
  warn "existing bootstrap admin password is shorter than 8 chars; ignoring it"
  ADMIN_PASSWORD=""
fi
[[ -n "$ADMIN_PASSWORD" ]] || note "no bootstrap admin: use the setup wizard on first visit"

JWT_SECRET="$(choose "" SPIFFO_JWT_SECRET "$OLD_JWT" "")"
if [[ -n "$JWT_SECRET" && ${#JWT_SECRET} -lt 32 ]]; then
  warn "existing JWT secret is shorter than 32 chars; generating a new one"
  JWT_SECRET=""
fi
if [[ -z "$JWT_SECRET" ]]; then
  JWT_SECRET="$(openssl rand -hex 32)"
  ok "generated JWT secret"
else
  ok "preserved JWT secret"
fi

STEAM_KEY="$(choose "" SPIFFO_STEAM_API_KEY "$OLD_STEAM" "")"
if (( INTERACTIVE )); then
  if [[ -n "$STEAM_KEY" ]]; then
    note "Steam API key already configured (Enter keeps it)"
  fi
  while :; do
    printf '  Steam Web API key (hidden, optional, Enter keeps/skips): '
    key_in=""; IFS= read -rs key_in || key_in=""
    printf '\n'
    if [[ -z "$key_in" ]]; then break; fi
    if [[ "$key_in" =~ ^[0-9A-Fa-f]{32}$ ]]; then
      STEAM_KEY="$key_in"; break
    fi
    warn "Steam API keys are 32 hex characters; try again or press Enter to skip"
  done
elif [[ -n "$STEAM_KEY" && ! "$STEAM_KEY" =~ ^[0-9A-Fa-f]{32}$ ]]; then
  die "SPIFFO_STEAM_API_KEY must be 32 hex characters (or empty)"
fi

RUNTIME="$(choose "" SPIFFO_RUNTIME "$OLD_RUNTIME" "docker")"
TRUST_PROXY="$(choose "" SPIFFO_TRUST_PROXY "$(env_value SPIFFO_TRUST_PROXY .env)" "true")"
case "${TRUST_PROXY,,}" in
  true|1|yes|on|false|0|no|off) ;;
  *) die "SPIFFO_TRUST_PROXY must be true or false (got: $TRUST_PROXY)" ;;
esac
IMAGE_TAG="$(choose "" SPIFFO_VERSION "$OLD_VERSION" "latest")"
PZ_IMAGE="$(choose "" SPIFFO_PZ_IMAGE "$OLD_PZ_IMAGE" "spiffo/pz-server:latest")"

if [[ "$MODE" == "dind" ]]; then
  COMPOSE_PROFILES_VALUE="dind"
  COMPOSE_FILE_VALUE="docker-compose.yml"
  DOCKER_HOST_VALUE="tcp://dockerproxy:2375"
  RCON_HOST_VALUE="dind"
else
  COMPOSE_PROFILES_VALUE=""
  COMPOSE_FILE_VALUE="docker-compose.yml:deploy/socket.override.yml"
  DOCKER_HOST_VALUE="unix:///var/run/docker.sock"
  RCON_HOST_VALUE="host.docker.internal"
fi

if (( DRY_RUN )); then
  dry_note "would back up .env (if present), write .env chmod 600"
  dry_note "mode=$MODE profiles='$COMPOSE_PROFILES_VALUE' docker='$DOCKER_HOST_VALUE'"
  dry_note "secrets: jwt=${JWT_SECRET:+generated/preserved} admin=${ADMIN_PASSWORD:+set} steam=${STEAM_KEY:+set}"
else
  [[ -f .env ]] && chmod 600 .env 2>/dev/null || true
  BACKUP_PATH=""
  if [[ -f .env ]]; then
    BACKUP_PATH=".env.backup.$(date +%Y%m%d-%H%M%S)"
    n=1
    while [[ -e "$BACKUP_PATH" ]]; do BACKUP_PATH="${BACKUP_PATH%-*}-$n"; n=$((n + 1)); done
    cp -p .env "$BACKUP_PATH"
    chmod 600 "$BACKUP_PATH"
    ok "backed up existing .env -> $BACKUP_PATH"
  fi

  BIND_PATHS=(); BIND_LABELS=(); BIND_CHMOD=()
  if [[ -n "$DATA_DIR" ]]; then
    bind_check_dir "$DATA_DIR" "Data dir" "backups"
  fi
  if [[ -n "$BACKUP_DIR" ]]; then
    bind_check_dir "$BACKUP_DIR" "Backups dir" ""
  fi
  bind_finalize_dirs
  if [[ -n "$DATA_DIR" ]]; then
    AV_DATA_GB="$(df -Pk "$DATA_DIR" | awk 'NR==2 {printf "%d", $4 / 1024 / 1024}')"
    (( AV_DATA_GB < DIND_DISK )) \
      && warn "data dir has ${AV_DATA_GB} GB free, below the ${DIND_DISK} GB budget"
  fi

  ENV_TMP="$(mktemp "$ROOT_DIR/.env.XXXXXX")"
  {
    printf '# Generated by Spiffo Panel install.sh on %s\n' "$(date -Is)"
    [[ -n "$BACKUP_PATH" ]] && printf '# Previous .env: %s\n' "$BACKUP_PATH"
    printf '# Do not commit. chmod 600 is enforced by install.sh.\n\n'
    cat .env.example
  } > "$ENV_TMP"

  MANAGED_KEYS=(
    PANEL_PORT SPIFFO_DOMAIN COMPOSE_PROFILES COMPOSE_FILE
    SPIFFO_RUNTIME SPIFFO_DOCKER_HOST SPIFFO_RCON_HOST SPIFFO_DOCKER_GID
    SPIFFO_DOCKER_SOCK SPIFFO_TRUST_PROXY
    SPIFFO_DATA_DIR SPIFFO_BACKUP_DIR SPIFFO_ADMIN_PASSWORD
    SPIFFO_JWT_SECRET SPIFFO_STEAM_API_KEY SPIFFO_DIND_CPUS
    SPIFFO_DIND_MEMORY SPIFFO_DIND_PIDS SPIFFO_DIND_DISK_GB
    SPIFFO_PZ_IMAGE SPIFFO_VERSION SPIFFO_PZ_UDP_RANGE SPIFFO_PZ_TCP_RANGE
  )
  is_managed() {
    local k="$1" m
    for m in "${MANAGED_KEYS[@]}"; do [[ "$k" == "$m" ]] && return 0; done
    return 1
  }

  # Preserve anything else the operator added to the old .env (backend tuning,
  # PZ image/ports, version pins). Managed keys are overwritten below.
  if [[ -f .env && -n "$BACKUP_PATH" ]]; then
    while IFS= read -r old_line; do
      [[ "$old_line" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]] || continue
      old_key="${old_line%%=*}"
      old_val="${old_line#*=}"
      old_val="${old_val%$'\r'}"
      is_managed "$old_key" || set_env "$old_key" "$old_val" "$ENV_TMP"
    done < .env
  fi

  set_env PANEL_PORT "$PANEL_PORT" "$ENV_TMP"
  set_env SPIFFO_DOMAIN "$DOMAIN" "$ENV_TMP"
  set_env COMPOSE_PROFILES "$COMPOSE_PROFILES_VALUE" "$ENV_TMP"
  set_env COMPOSE_FILE "$COMPOSE_FILE_VALUE" "$ENV_TMP"
  set_env SPIFFO_RUNTIME "$RUNTIME" "$ENV_TMP"
  set_env SPIFFO_DOCKER_HOST "$DOCKER_HOST_VALUE" "$ENV_TMP"
  set_env SPIFFO_RCON_HOST "$RCON_HOST_VALUE" "$ENV_TMP"
  set_env SPIFFO_DOCKER_GID "$DOCKER_SOCKET_GID" "$ENV_TMP"
  set_env SPIFFO_DOCKER_SOCK "$DOCKER_SOCK" "$ENV_TMP"
  set_env SPIFFO_TRUST_PROXY "$TRUST_PROXY" "$ENV_TMP"
  set_env SPIFFO_DATA_DIR "$DATA_DIR" "$ENV_TMP"
  set_env SPIFFO_BACKUP_DIR "$BACKUP_DIR" "$ENV_TMP"
  set_env SPIFFO_ADMIN_PASSWORD "$ADMIN_PASSWORD" "$ENV_TMP"
  set_env SPIFFO_JWT_SECRET "$JWT_SECRET" "$ENV_TMP"
  set_env SPIFFO_STEAM_API_KEY "$STEAM_KEY" "$ENV_TMP"
  set_env SPIFFO_DIND_CPUS "$DIND_CPUS" "$ENV_TMP"
  set_env SPIFFO_DIND_MEMORY "$DIND_MEMORY" "$ENV_TMP"
  set_env SPIFFO_DIND_PIDS "$DIND_PIDS" "$ENV_TMP"
  set_env SPIFFO_DIND_DISK_GB "$DIND_DISK" "$ENV_TMP"
  set_env SPIFFO_PZ_IMAGE "$PZ_IMAGE" "$ENV_TMP"
  set_env SPIFFO_VERSION "$IMAGE_TAG" "$ENV_TMP"
  set_env SPIFFO_PZ_UDP_RANGE "$UDP_RANGE" "$ENV_TMP"
  set_env SPIFFO_PZ_TCP_RANGE "$TCP_RANGE" "$ENV_TMP"

  mv "$ENV_TMP" .env
  ENV_TMP=""
  chmod 600 .env
  ok ".env written (chmod 600, mode $MODE)"
fi

# --- compose validation -----------------------------------------------------
step 4 "Validate compose"
if (( HAVE_DOCKER )); then
  if (( DRY_RUN )); then
    if compose_cmd_example config -q >/tmp/spiffo-compose-check.log 2>&1; then
      ok "compose config valid (dind/socket + overrides)"
    else
      tail -n 20 /tmp/spiffo-compose-check.log | sed 's/^/    /'
      die "docker compose config failed (dry-run uses .env.example)"
    fi
  else
    if compose_cmd config -q >/tmp/spiffo-compose-check.log 2>&1; then
      ok "compose config valid"
    else
      tail -n 20 /tmp/spiffo-compose-check.log | sed 's/^/    /'
      die "docker compose config failed for the generated .env"
    fi
  fi
else
  warn "skipping compose validation (Docker unavailable)"
fi

# --- build panel ------------------------------------------------------------
step 5 "Build panel images"
if (( SKIP_BUILD )); then
  warn "skipping api/web build (--skip-build)"
  if (( HAVE_DOCKER )); then
    docker image inspect "spiffo/api:${IMAGE_TAG}" >/dev/null 2>&1 \
      || warn "image spiffo/api:${IMAGE_TAG} is not present"
    docker image inspect "spiffo/web:${IMAGE_TAG}" >/dev/null 2>&1 \
      || warn "image spiffo/web:${IMAGE_TAG} is not present"
  fi
elif (( DRY_RUN )); then
  dry_note "would run: docker compose build api web"
else
  [[ -f backend/Cargo.toml ]] || die "backend/Cargo.toml not found; backend is not ready"
  [[ -f frontend/package.json ]] || die "frontend/package.json not found; frontend is not ready"
  info "building api + web (first Rust build can take several minutes)"
  compose_cmd build api web || show_failure_logs "image build failed"
  ok "api and web images built"
fi

# --- build PZ image ---------------------------------------------------------
step 6 "Project Zomboid image"
if (( BUILD_PZ )); then
  if (( SKIP_BUILD )); then
    warn "skipping PZ image build (--skip-build)"
  elif (( DRY_RUN )); then
    if [[ "$MODE" == "socket" ]]; then
      dry_note "would run: docker build -t $PZ_IMAGE deploy/pz"
    else
      dry_note "would build $PZ_IMAGE inside dind after startup"
    fi
  elif [[ "$MODE" == "socket" ]]; then
    [[ -f deploy/pz/Dockerfile ]] || die "deploy/pz/Dockerfile is missing"
    docker build --tag "$PZ_IMAGE" deploy/pz || show_failure_logs "PZ image build failed"
    ok "built $PZ_IMAGE (game downloads on the server's first start)"
  else
    info "PZ image will be built inside dind after the daemon is up"
  fi
else
  warn "PZ image build disabled (--no-build-pz)"
  if (( HAVE_DOCKER )) && [[ "$MODE" == "socket" ]]; then
    docker image inspect "$PZ_IMAGE" >/dev/null 2>&1 \
      || warn "image $PZ_IMAGE is not present; PZ servers will not start until it is built"
  fi
fi

# --- start ------------------------------------------------------------------
if [[ "$PANEL_PORT" == "80" ]]; then
  PANEL_URL="http://localhost"
else
  PANEL_URL="http://localhost:${PANEL_PORT}"
fi
LAN_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
LAN_URL=""
if [[ -n "$LAN_IP" && "$LAN_IP" != 127.* && "$LAN_IP" != ::1 ]]; then
  if [[ "$PANEL_PORT" == "80" ]]; then LAN_URL="http://${LAN_IP}"
  else LAN_URL="http://${LAN_IP}:${PANEL_PORT}"; fi
fi
PUBLIC_URL=""
[[ -n "$DOMAIN" ]] && PUBLIC_URL="https://${DOMAIN}"

if (( NO_START )); then
  step 7 "Start"
  info "not starting (--no-start); images and .env are ready"
  if [[ "$MODE" == "dind" ]] && (( BUILD_PZ )) && (( ! SKIP_BUILD )); then
    info "after starting, build the PZ image inside dind: ./scripts/load-pz.sh"
  fi
else
  step 7 "Start stack and health checks"
  if (( DRY_RUN )); then
    dry_note "would run: docker compose up -d --remove-orphans"
  else
    compose_cmd up -d --remove-orphans || show_failure_logs "docker compose up failed"
    ok "containers started"

    WAIT_DIND=180
    WAIT_API=180
    (( DEV )) && WAIT_API=900
    if [[ "$MODE" == "dind" ]]; then
      spin_wait "waiting for the dind daemon" "$WAIT_DIND" dind_healthy \
        || show_failure_logs "dind did not become healthy"
      if (( BUILD_PZ )) && (( ! SKIP_BUILD )); then
        info "building the PZ image inside dind (first run pulls the base image)"
        ./scripts/load-pz.sh || show_failure_logs "PZ image build inside dind failed"
        ok "PZ image present in dind"
      else
        docker exec spiffo-dind docker image inspect "$PZ_IMAGE" >/dev/null 2>&1 \
          || warn "PZ image $PZ_IMAGE is not in dind; run ./scripts/load-pz.sh"
      fi
    fi
    spin_wait "waiting for /api/v1/health" "$WAIT_API" api_healthy \
      || show_failure_logs "API health check did not pass"

    if [[ "$RUNTIME" == "docker" ]]; then
      if [[ "$MODE" == "dind" ]]; then
        spin_wait "waiting for the Docker API proxy" 30 dockerproxy_ready \
          || show_failure_logs "api cannot reach dockerproxy:2375"
      else
        docker exec spiffo-api curl -fsS --max-time 4 \
          --unix-socket /var/run/docker.sock http://localhost/_ping >/dev/null 2>&1 \
          || show_failure_logs "api cannot open /var/run/docker.sock (check SPIFFO_DOCKER_GID)"
      fi
      ok "panel can reach the Docker runtime"
    fi

    spin_wait "waiting for the web front door" 60 web_healthy \
      || show_failure_logs "web health check did not pass"
    ok "health checks passed"
  fi
fi

# --- summary ----------------------------------------------------------------
if (( DRY_RUN )); then
  step 8 "Summary"
  hr
  printf '  %sDRY RUN COMPLETE - nothing was written, built or started%s\n' "$C_CYAN" "$C_RESET"
  hr
  printf '  Mode:      %s\n' "$MODE"
  printf '  Panel:     %s\n' "$PANEL_URL"
  printf '  Setup:     %s/setup\n' "$PANEL_URL"
  [[ -n "$LAN_URL" ]] && printf '  LAN:       %s\n' "$LAN_URL"
  [[ -n "$PUBLIC_URL" ]] && printf '  Public:    %s (TLS via your proxy)\n' "$PUBLIC_URL"
  printf '  Data:      %s\n' "${DATA_DIR:-Docker volume spiffo_spiffo-data}"
  printf '  Limits:    %s CPU / %s / %s pids / %s GB budget\n' \
    "$DIND_CPUS" "$DIND_MEMORY" "$DIND_PIDS" "$DIND_DISK"
  printf '  PZ traffic: UDP %s published; RCON TCP %s internal only\n' "$UDP_RANGE" "$TCP_RANGE"
  printf '  Build:     %s\n' "$( (( SKIP_BUILD)) && printf 'skip (--skip-build)' || printf 'api + web + pz image' )"
  printf '\n  Run without --dry-run to apply.\n\n'
  exit 0
fi

if (( NO_START )); then
  step 8 "Summary"
  hr
  printf '\n  %sCONFIGURATION READY%s\n' "$C_LIME" "$C_RESET"
  hr
  printf '  Start with: %sdocker compose up -d%s\n' "$C_CYAN" "$C_RESET"
  if [[ "$MODE" == "dind" ]] && (( BUILD_PZ )) && (( ! SKIP_BUILD )); then
    printf '  PZ image:   %s./scripts/load-pz.sh%s (after start)\n' "$C_CYAN" "$C_RESET"
  fi
  printf '  Panel:      %s\n' "$PANEL_URL"
  [[ -n "$PUBLIC_URL" ]] && printf '  Public:     %s\n' "$PUBLIC_URL"
  printf '  Data:       %s\n' "${DATA_DIR:-Docker volume spiffo_spiffo-data}"
  printf '  Logs:       docker compose logs -f api web\n\n'
  exit 0
fi

step 8 "Summary"
DATA_LABEL="${DATA_DIR:-Docker volume spiffo_spiffo-data}"
if [[ -n "$DATA_DIR" ]]; then DATA_LABEL="$DATA_DIR"; fi

box_line() { printf '| %-66.66s |\n' "$1"; }
printf '\n%s+--------------------------------------------------------------------+%s\n' "$C_LIME" "$C_RESET"
box_line "SPIFFO PANEL IS LIVE"
printf '%s+--------------------------------------------------------------------+%s\n' "$C_LIME" "$C_RESET"
MODE_LABEL="$MODE"
[[ "$MODE" == "dind" ]] && MODE_LABEL="dind (resource-capped private Docker)"
box_line "Panel:      $PANEL_URL"
[[ -n "$LAN_URL" ]] && box_line "LAN:        $LAN_URL"
[[ -n "$PUBLIC_URL" ]] && box_line "Public:     $PUBLIC_URL (TLS via proxy)"
box_line "First run:  $PANEL_URL/setup"
box_line "Mode:       $MODE_LABEL"
box_line "Data:       $DATA_LABEL"
box_line "PZ traffic: UDP $UDP_RANGE published; RCON TCP $TCP_RANGE internal"
box_line "Logs:       docker compose logs -f api web"
box_line "Stop:       docker compose stop (stop servers first)"
box_line "Update:     ./install.sh --non-interactive"
box_line "Backup:     ./scripts/backup.sh"
box_line "Diagnose:   ./scripts/doctor.sh"
printf '%s+--------------------------------------------------------------------+%s\n' "$C_LIME" "$C_RESET"
printf '\n  %sNext steps%s\n' "$C_BOLD" "$C_RESET"
if [[ -n "$ADMIN_PASSWORD" ]]; then
  printf '   1. Open %s and sign in as admin (password in .env)\n' "$PANEL_URL"
  printf '   2. Change the bootstrap password in the panel settings\n'
else
  printf '   1. Open %s and create the admin account\n' "${C_CYAN}${PANEL_URL}/setup${C_RESET}"
  printf '   2. Use the setup wizard; no bootstrap password was generated\n'
fi
printf '   3. Create your first Project Zomboid server from the dashboard\n'
printf '   4. Allow UDP %s for players; keep RCON TCP %s closed\n' "$UDP_RANGE" "$TCP_RANGE"
if [[ -n "$DOMAIN" ]]; then
  printf '   5. Terminate TLS for %s at your reverse proxy (see docs/DEVOPS.md)\n' "$DOMAIN"
else
  printf '   5. For internet access put TLS in front; do not expose RCON directly\n'
printf '   6. Stop PZ servers in the panel before docker compose stop/down\n'
fi
if (( DEV )); then
  printf '\n  %sdev:%s API hot reload on http://127.0.0.1:%s, debug logs on\n' \
    "$C_VIOLET" "$C_RESET" "${SPIFFO_DEV_API_PORT:-18080}"
fi
printf '\n  Secrets are in .env (chmod 600). Nothing was printed to the logs.\n\n'