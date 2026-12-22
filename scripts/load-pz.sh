#!/usr/bin/env bash
# Spiffo Panel - build the PZ image in the right Docker daemon.
#
# DinD mode: the panel's Docker daemon has a separate image store, so host
# `docker build` is not enough. This streams the small deploy/pz context into
# spiffo-dind and builds there. Starts dind if necessary.
# Socket mode: builds on the host daemon, where the panel will use it.
#
# Usage: ./scripts/load-pz.sh
set -euo pipefail
umask 077

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR" || exit 1

[[ -f .env ]] || { printf 'No .env - run ./install.sh first.\n' >&2; exit 1; }

env_value() {
  local key="$1" line
  line="$(grep -m1 -E "^${key}=" .env 2>/dev/null || true)"
  [[ -n "$line" ]] || return 0
  line="${line#*=}"; line="${line%$'\r'}"
  [[ "$line" == \"*\" && "$line" == *\" ]] && line="${line:1:${#line}-2}"
  printf '%s' "$line"
}

IMAGE="$(env_value SPIFFO_PZ_IMAGE)"; IMAGE="${IMAGE:-spiffo/pz-server:latest}"
DOCKER_HOST_VALUE="$(env_value SPIFFO_DOCKER_HOST)"
MODE="dind"
[[ "$DOCKER_HOST_VALUE" == *docker.sock* ]] && MODE="socket"

printf 'Building %s for %s mode...\n' "$IMAGE" "$MODE"

if [[ "$MODE" == "socket" ]]; then
  docker build -t "$IMAGE" deploy/pz
else
  if [[ "$(docker inspect -f '{{.State.Status}}' spiffo-dind 2>/dev/null || true)" != "running" ]]; then
    printf 'Starting spiffo-dind...\n'
    docker compose --profile dind up -d dind
  fi
  for _ in $(seq 1 90); do
    health="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' spiffo-dind 2>/dev/null || true)"
    [[ "$health" == "healthy" ]] && break
    sleep 2
  done
  if [[ "$health" != "healthy" ]]; then
    printf 'spiffo-dind is not healthy; check: docker logs spiffo-dind\n' >&2
    exit 1
  fi

  # Docker CLI inside dind reads the tar stream and builds in its own store.
  tar -C deploy/pz -cf - . | docker exec -i spiffo-dind sh -c '
    set -e
    dir=/tmp/spiffo-pz-build
    trap "rm -rf $dir" EXIT
    rm -rf "$dir"
    mkdir -p "$dir"
    tar -C "$dir" -xf -
    docker build -t "$1" "$dir"
  ' sh "$IMAGE"
fi

printf '\nBuilt %s in the %s daemon.\n' "$IMAGE" "$MODE"