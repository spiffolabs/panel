#!/usr/bin/env bash
# Spiffo Panel - back up panel state (SQLite DB, settings, secrets).
#
# PZ worlds live inside dind. Use the panel's Backups page for those: it saves
# over RCON first. This script covers the panel data volume only.
#
# Usage: ./scripts/backup.sh [OUTPUT_DIR]
set -euo pipefail
umask 077

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR" || exit 1

OUT_DIR="${1:-$ROOT_DIR/backups}"
TS="$(date +%Y%m%d-%H%M%S)"
FILE="$OUT_DIR/spiffo-data-$TS.tgz"
mkdir -p "$OUT_DIR"
chmod 700 "$OUT_DIR"

env_value() {
  local key="$1" line
  [[ -f .env ]] || return 0
  line="$(grep -m1 -E "^${key}=" .env 2>/dev/null || true)"
  [[ -n "$line" ]] || return 0
  line="${line#*=}"; line="${line%$'\r'}"
  [[ "$line" == \"*\" && "$line" == *\" ]] && line="${line:1:${#line}-2}"
  printf '%s' "$line"
}

DATA_DIR="$(env_value SPIFFO_DATA_DIR)"
printf 'Backing up panel state to %s\n' "$FILE"
printf 'For a consistent SQLite copy, stop the api first: docker compose stop api\n'

if [[ -n "$DATA_DIR" ]]; then
  [[ -d "$DATA_DIR" ]] || { printf 'Data dir not found: %s\n' "$DATA_DIR" >&2; exit 1; }
  tar -C "$DATA_DIR" -czf "$FILE" .
else
  VOLUME="$(docker volume ls --format '{{.Name}}' 2>/dev/null \
    | grep -E '(^|_)spiffo-data$' | head -n1 || true)"
  VOLUME="${VOLUME:-spiffo_spiffo-data}"
  docker run --rm -v "$VOLUME:/src:ro" alpine:3.22 \
    tar -C /src -czf - . > "$FILE"
fi

chmod 600 "$FILE"
sha256sum "$FILE" | tee "$FILE.sha256"
chmod 600 "$FILE.sha256"
printf '\nDone: %s\n' "$FILE"
printf 'It contains panel secrets and the user database: store it encrypted.\n'