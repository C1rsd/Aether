#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE="${1:-web}"

if [[ "$MODE" == "native" ]]; then
  BIN="$PROJECT_DIR/target/release/aether-slint"
  if [[ ! -x "$BIN" ]]; then
    (cd "$PROJECT_DIR" && cargo build --release -p aether-slint)
  fi
  exec "$BIN"
fi

export WALLPIN_HOST="${WALLPIN_HOST:-127.0.0.1}"
export WALLPIN_PORT="${WALLPIN_PORT:-4782}"
export WALLPIN_STATIC_DIR="${WALLPIN_STATIC_DIR:-$PROJECT_DIR/wallpin-web/static}"

BIN="$PROJECT_DIR/target/release/wallpin-web"
if [[ ! -x "$BIN" ]]; then
  (cd "$PROJECT_DIR" && cargo build --release -p wallpin-web)
fi

URL="http://${WALLPIN_HOST}:${WALLPIN_PORT}"
"$BIN" &
SERVER_PID=$!
cleanup() { kill "$SERVER_PID" >/dev/null 2>&1 || true; }
trap cleanup EXIT INT TERM

for _ in $(seq 1 40); do
  if curl -fsS "${URL}/api/health" >/dev/null 2>&1; then break; fi
  sleep 0.1
done

if [[ "${WALLPIN_NO_BROWSER:-0}" != "1" ]]; then
  if command -v chromium >/dev/null 2>&1; then
    chromium --app="$URL" --class=aether-wallpin >/dev/null 2>&1 &
  elif command -v google-chrome-stable >/dev/null 2>&1; then
    google-chrome-stable --app="$URL" --class=aether-wallpin >/dev/null 2>&1 &
  elif command -v brave >/dev/null 2>&1; then
    brave --app="$URL" --class=aether-wallpin >/dev/null 2>&1 &
  elif command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$URL" >/dev/null 2>&1 &
  fi
fi

wait "$SERVER_PID"
