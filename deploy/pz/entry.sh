#!/usr/bin/env bash
# Spiffo Panel - Project Zomboid dedicated server entrypoint.
#
# Runs as the unprivileged `steam` user (uid 1000). Generates/patchs the server
# INI from environment variables, downloads app 380870 on first boot, and runs
# start-server.sh with line-buffered logs. The panel talks to this server over
# Source RCON and stops it gracefully via RCON before Docker stop.
set -Eeuo pipefail
umask 027

log()  { printf '[pz] %s\n' "$*"; }
warn() { printf '[pz] WARN: %s\n' "$*" >&2; }
die()  { printf '[pz] ERROR: %s\n' "$*" >&2; exit 1; }

PZ_DIR="${PZ_DIR:-/home/steam/pz}"
PZ_DATA="${PZ_DATA:-/home/steam/Zomboid}"
SERVERNAME="${SERVERNAME:-servertest}"
ADMIN_USERNAME="${ADMIN_USERNAME:-admin}"
ADMIN_PASSWORD="${ADMIN_PASSWORD:-}"
RCON_PORT="${RCON_PORT:-27015}"
RCON_PASSWORD="${RCON_PASSWORD:-}"
PORT="${PORT:-16261}"
UDP_PORT="${UDP_PORT:-16262}"
STEAM_PORT1="${STEAM_PORT1:-8766}"
STEAM_PORT2="${STEAM_PORT2:-8767}"
SERVER_PASSWORD="${SERVER_PASSWORD:-}"
PUBLIC_NAME="${PUBLIC_NAME:-Spiffo Server}"
PUBLIC="${PUBLIC:-false}"
STEAM_VAC="${STEAM_VAC:-true}"
NOSTEAM="${NOSTEAM:-0}"
MEMORY="${MEMORY:-4g}"
MIN_MEMORY="${MIN_MEMORY:-${ZOMBOID_XMS:-}}"
BETA="${BETA:-}"
MODS="${MODS:-}"
WORKSHOP_ITEMS="${WORKSHOP_ITEMS:-}"
FORCE_UPDATE="${FORCE_UPDATE:-0}"
UPDATE_ONLY="${UPDATE_ONLY:-0}"
PZ_APP_ID="${PZ_APP_ID:-380870}"
PZ_BIND_IP="${PZ_BIND_IP:-}"
PZ_UID="${PZ_UID:-10001}"
PZ_GID="${PZ_GID:-10001}"

[[ "$SERVERNAME" =~ ^[A-Za-z0-9._-]+$ ]] \
  || die "SERVERNAME must match [A-Za-z0-9._-] (got: $SERVERNAME)"
[[ "$MEMORY" =~ ^[0-9]+[mMgG]$ ]] \
  || die "MEMORY must look like 4g or 4096m (got: $MEMORY)"
if [[ -n "$MIN_MEMORY" ]]; then
  [[ "$MIN_MEMORY" =~ ^[0-9]+[mMgG]$ ]] \
    || die "MIN_MEMORY must look like 2g or 2048m (got: $MIN_MEMORY)"
fi
for pair in "PORT:$PORT" "UDP_PORT:$UDP_PORT" "RCON_PORT:$RCON_PORT" \
            "STEAM_PORT1:$STEAM_PORT1" "STEAM_PORT2:$STEAM_PORT2"; do
  key="${pair%%:*}"; val="${pair#*:}"
  [[ "$val" =~ ^[0-9]+$ ]] && (( val >= 1 && val <= 65535 )) \
    || die "$key must be a TCP/UDP port between 1 and 65535 (got: $val)"
done

is_true() {
  case "${1,,}" in
    1|true|yes|on) return 0 ;;
    *) return 1 ;;
  esac
}

if [[ "$EUID" -eq 0 ]]; then
  AS_ROOT=1
  run_as_steam() {
    setpriv --reuid="$PZ_UID" --regid="$PZ_GID" --clear-groups \
      env HOME=/home/steam USER=steam LOGNAME=steam "$@"
  }
else
  AS_ROOT=0
  run_as_steam() {
    HOME=/home/steam USER=steam LOGNAME=steam "$@"
  }
fi

mkdir -p "$PZ_DIR/steamapps/workshop" "$PZ_DATA/Server" "$PZ_DATA/Logs" "$PZ_DATA/.steam/sdk64"
if (( AS_ROOT )); then
  # The base steamcmd image can leave /home/steam owned by root (layer or
  # volume semantics), which makes SteamCMD fail with "mkdir .steam:
  # Permission denied". Fix the home directory before dropping privileges.
  mkdir -p /home/steam/.steam
  chown "$PZ_UID:$PZ_GID" /home/steam /home/steam/.steam 2>/dev/null || true
  chown "$PZ_UID:$PZ_GID" "$PZ_DIR" "$PZ_DIR/steamapps" \
    "$PZ_DIR/steamapps/workshop" "$PZ_DATA" 2>/dev/null || true
  chown -R "$PZ_UID:$PZ_GID" "$PZ_DATA/Server" "$PZ_DATA/Logs" "$PZ_DATA/.steam" 2>/dev/null || true
  # Fix bind mounts created by older setups. One-time; no-op when owned right.
  for owned in "$PZ_DATA/Saves" "$PZ_DIR/steamapps/workshop"; do
    if [[ -d "$owned" && "$(stat -c %u "$owned" 2>/dev/null || printf 0)" != "$PZ_UID" ]]; then
      warn "fixing ownership of $owned to $PZ_UID:$PZ_GID"
      chown -R "$PZ_UID:$PZ_GID" "$owned" 2>/dev/null || true
    fi
  done
fi

STEAMCMD_BIN="$(command -v steamcmd || true)"
if [[ -z "$STEAMCMD_BIN" ]]; then
  for candidate in "${STEAMCMDDIR:-}/steamcmd.sh" \
                   /home/steam/steamcmd/steamcmd.sh \
                   /usr/games/steamcmd; do
    if [[ -n "$candidate" && -x "$candidate" ]]; then
      STEAMCMD_BIN="$candidate"
      break
    fi
  done
fi
[[ -n "$STEAMCMD_BIN" ]] || die "steamcmd not found in PATH or ~/steamcmd"

# --- Download / update the dedicated server ---------------------------------
MANIFEST="$PZ_DIR/steamapps/appmanifest_${PZ_APP_ID}.acf"
NEED_DOWNLOAD=0
[[ -f "$MANIFEST" ]] || NEED_DOWNLOAD=1
is_true "$FORCE_UPDATE" && NEED_DOWNLOAD=1

download_server() {
  local beta_args=()
  if [[ -n "$BETA" ]]; then
    beta_args=(-beta "$BETA")
  fi
  local attempt
  for attempt in 1 2 3; do
    log "steamcmd app_update $PZ_APP_ID (attempt $attempt/3, beta: ${BETA:-public})"
    if run_as_steam "$STEAMCMD_BIN" +force_install_dir "$PZ_DIR" +login anonymous \
         +app_update "$PZ_APP_ID" "${beta_args[@]}" validate +quit; then
      return 0
    fi
    warn "steamcmd failed; retrying in 5s"
    sleep 5
  done
  return 1
}

if (( NEED_DOWNLOAD )); then
  avail_kb="$(df -Pk "$PZ_DIR" | awk 'NR==2 {print $4}')"
  if [[ -n "$avail_kb" ]] && (( avail_kb < 15 * 1024 * 1024 )); then
    warn "less than 15 GB free under $PZ_DIR; the PZ server download may fail"
  fi
  download_server || die "could not download Project Zomboid app $PZ_APP_ID; see steamcmd output above"
  log "server files installed"
else
  log "server files already present (set FORCE_UPDATE=1 to update)"
fi

[[ -x "$PZ_DIR/start-server.sh" ]] || die "$PZ_DIR/start-server.sh not found after download"

if is_true "$UPDATE_ONLY"; then
  log "UPDATE_ONLY=1: server files are ready; not starting the game"
  exit 0
fi

# --- RCON password ----------------------------------------------------------
RCON_FILE="$PZ_DATA/.spiffo-rcon-password"
if [[ -z "$RCON_PASSWORD" ]]; then
  if [[ -s "$RCON_FILE" ]]; then
    read -r RCON_PASSWORD < "$RCON_FILE"
  else
    RCON_PASSWORD="$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')"
    printf '%s\n' "$RCON_PASSWORD" > "$RCON_FILE"
    chmod 600 "$RCON_FILE"
    (( AS_ROOT )) && chown "$PZ_UID:$PZ_GID" "$RCON_FILE" || true
    warn "RCON_PASSWORD not set; generated one and stored it in $RCON_FILE"
  fi
fi

# --- Server configuration ---------------------------------------------------
INI="$PZ_DATA/Server/${SERVERNAME}.ini"
FIRST_BOOT=0
if [[ ! -f "$INI" ]]; then
  FIRST_BOOT=1
  [[ -n "$ADMIN_PASSWORD" ]] \
    || die "ADMIN_PASSWORD is required on first boot (the server INI does not exist yet)"
fi

ini_set() {
  local key="$1" val="$2" tmp
  tmp="$(mktemp "$PZ_DATA/Server/.ini.XXXXXX")"
  KEY="$key" VAL="$val" awk '
    BEGIN { k = ENVIRON["KEY"]; v = ENVIRON["VAL"]; done = 0 }
    index($0, k "=") == 1 { print k "=" v; done = 1; next }
    { print }
    END { if (!done) print k "=" v }
  ' "$INI" > "$tmp"
  mv "$tmp" "$INI"
  if (( AS_ROOT )); then chown "$PZ_UID:$PZ_GID" "$INI"; fi
}

if (( FIRST_BOOT )); then
  log "first boot: creating $INI"
  umask 077
  cat > "$INI" <<EOF
PublicName=$PUBLIC_NAME
Public=$PUBLIC
Password=$SERVER_PASSWORD
DefaultPort=$PORT
UDPPort=$UDP_PORT
SteamPort1=$STEAM_PORT1
SteamPort2=$STEAM_PORT2
RCONPort=$RCON_PORT
RCONPassword=$RCON_PASSWORD
Mods=$MODS
WorkshopItems=$WORKSHOP_ITEMS
EOF
  umask 027
  chmod 640 "$INI"
  if (( AS_ROOT )); then chown "$PZ_UID:$PZ_GID" "$INI"; fi
fi

# Managed values are applied on every boot so the panel remains authoritative.
ini_set PublicName "$PUBLIC_NAME"
ini_set Public "$PUBLIC"
ini_set DefaultPort "$PORT"
ini_set UDPPort "$UDP_PORT"
ini_set SteamPort1 "$STEAM_PORT1"
ini_set SteamPort2 "$STEAM_PORT2"
ini_set RCONPort "$RCON_PORT"
ini_set RCONPassword "$RCON_PASSWORD"
[[ -n "$SERVER_PASSWORD" ]] && ini_set Password "$SERVER_PASSWORD"
[[ -n "$MODS" ]] && ini_set Mods "$MODS"
[[ -n "$WORKSHOP_ITEMS" ]] && ini_set WorkshopItems "$WORKSHOP_ITEMS"

# Workshop downloads need the matching steamclient library on Linux.
SDK_DST="$PZ_DATA/.steam/sdk64/steamclient.so"
SDK_SRC=""
for lib in /opt/steam/sdk64/steamclient.so \
           "${STEAMCMDDIR:-}/linux64/steamclient.so" \
           /home/steam/steamcmd/linux64/steamclient.so; do
  if [[ -n "$lib" && -f "$lib" ]]; then SDK_SRC="$lib"; break; fi
done
if [[ -z "$SDK_SRC" ]]; then
  SDK_SRC="$(find /home/steam/.local /home/steam/.steam /usr/lib \
    -type f -name steamclient.so -path '*linux64*' 2>/dev/null | head -n1 || true)"
fi
if [[ -n "$SDK_SRC" && "$SDK_SRC" != "$SDK_DST" ]]; then
  install -Dm755 "$SDK_SRC" "$SDK_DST"
  (( AS_ROOT )) && chown "$PZ_UID:$PZ_GID" "$SDK_DST" || true
elif [[ -f "$SDK_DST" ]]; then
  (( AS_ROOT )) && chown "$PZ_UID:$PZ_GID" "$SDK_DST" || true
else
  warn "steamclient.so not found; workshop downloads may fail"
fi

# --- Start ------------------------------------------------------------------
CONSOLE_LOG="$PZ_DATA/console.log"
if [[ -f "$CONSOLE_LOG" ]] && (( $(stat -c%s "$CONSOLE_LOG") > 52428800 )); then
  mv -f "$CONSOLE_LOG" "$CONSOLE_LOG.1"
fi
: > "$CONSOLE_LOG"
(( AS_ROOT )) && chown "$PZ_UID:$PZ_GID" "$CONSOLE_LOG" || true

args=(-Xms"${MIN_MEMORY:-$MEMORY}" -Xmx"$MEMORY" --)
args+=(-servername "$SERVERNAME" -cachedir "$PZ_DATA")
args+=(-port "$PORT" -udpport "$UDP_PORT")
args+=(-steamport1 "$STEAM_PORT1" -steamport2 "$STEAM_PORT2")
args+=(-steamvac "$STEAM_VAC")
[[ -n "$ADMIN_USERNAME" ]] && args+=(-adminusername "$ADMIN_USERNAME")
if [[ -n "$ADMIN_PASSWORD" ]]; then
  # The panel prewrites the INI, so FIRST_BOOT is not reliable. Always apply
  # the configured admin password; PZ logs argv, so treat logs as sensitive.
  args+=(-adminpassword "$ADMIN_PASSWORD")
fi
if is_true "$NOSTEAM"; then
  args+=(-nosteam)
fi
[[ -n "$PZ_BIND_IP" ]] && args+=(-ip "$PZ_BIND_IP")

log "server=$SERVERNAME memory=$MEMORY game=${PORT}/udp direct=${UDP_PORT}/udp rcon=${RCON_PORT}/tcp"
log "data=$PZ_DATA mods=$( [[ -n "$MODS" ]] && printf 'set' || printf 'none' )"
[[ "$BETA" == "unstable" ]] && warn "Steam branch 'unstable' no longer exists; use 'pre-release' while a beta is open"
[[ -n "$ADMIN_PASSWORD" ]] \
  && warn "ADMIN_PASSWORD is passed on the command line and may appear in PZ logs"

cd "$PZ_DIR"
log "starting Project Zomboid as uid $PZ_UID (console marker: 'SERVER STARTED')"
CONSOLE_FIFO="$PZ_DATA/.console.fifo"
rm -f "$CONSOLE_FIFO"
mkfifo "$CONSOLE_FIFO"
chmod 600 "$CONSOLE_FIFO"
if (( AS_ROOT )); then chown "$PZ_UID:$PZ_GID" "$CONSOLE_FIFO"; fi
exec 3<>"$CONSOLE_FIFO"
launch=()
if (( AS_ROOT )); then
  launch=(setpriv --reuid="$PZ_UID" --regid="$PZ_GID" --clear-groups \
          env HOME=/home/steam USER=steam LOGNAME=steam)
fi
# PZ prints `-adminpassword <value>` from argv at startup. Filter secrets
# before they reach console.log (and therefore Docker/panel logs).
redact_logs() {
  # mawk's fflush() does not flush a pipe; -W interactive line-buffers output.
  awk -W interactive '
    function scrub(s, secret,   out, i) {
      if (secret == "") return s
      out = ""
      while ((i = index(s, secret)) > 0) {
        out = out substr(s, 1, i - 1) "***"
        s = substr(s, i + length(secret))
      }
      return out s
    }
    BEGIN { admin = ENVIRON["ADMIN_PASSWORD"]; rcon = ENVIRON["RCON_PASSWORD"] }
    {
      line = scrub($0, admin)
      line = scrub(line, rcon)
      print line
      fflush()
    }
  ' >> "$CONSOLE_LOG"
}
# PZ only flushes its console stream when stdout is a regular file. Keep the
# raw stream in an ephemeral root-only file outside the data volume, then
# tail it through the redactor into console.log (and Docker/panel logs).
rm -f /tmp/spiffo-pz-console.* 2>/dev/null || true
RAW_LOG="$(mktemp /tmp/spiffo-pz-console.XXXXXX)"
exec 4> >(redact_logs)
tail -n +1 -F "$RAW_LOG" >&4 &
filter_pid=$!
if command -v setsid >/dev/null 2>&1; then
  setsid "${launch[@]}" "$PZ_DIR/start-server.sh" "${args[@]}" < "$CONSOLE_FIFO" >> "$RAW_LOG" 2>&1 &
else
  "${launch[@]}" "$PZ_DIR/start-server.sh" "${args[@]}" < "$CONSOLE_FIFO" >> "$RAW_LOG" 2>&1 &
fi
server_pid=$!
exec 4>&-

tail -n +1 -F "$CONSOLE_LOG" &
tail_pid=$!

cleanup() {
  kill "$tail_pid" "$filter_pid" 2>/dev/null || true
  rm -f "$CONSOLE_FIFO" "$RAW_LOG" 2>/dev/null || true
}
trap cleanup EXIT

on_term() {
  log "received stop signal: sending save + quit to the server console"
  if kill -0 "$server_pid" 2>/dev/null; then
    printf 'save\n' >&3 2>/dev/null || true
    sleep 5
    printf 'quit\n' >&3 2>/dev/null || true
  fi
  local waited=0
  while kill -0 "$server_pid" 2>/dev/null && (( waited < 100 )); do
    sleep 1
    waited=$((waited + 1))
  done
  if kill -0 "$server_pid" 2>/dev/null; then
    log "console shutdown timed out; sending SIGTERM"
    kill -TERM -- "-$server_pid" 2>/dev/null \
      || kill -TERM "$server_pid" 2>/dev/null || true
    sleep 5
  fi
  kill -KILL -- "-$server_pid" 2>/dev/null || true
  exit 0
}
trap on_term TERM INT

set +e
wait "$server_pid"
status=$?
set -e

log "server exited with status $status"
exit "$status"