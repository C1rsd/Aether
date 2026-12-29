#!/usr/bin/env bash
set -euo pipefail

HOST="${WALLPIN_HOST:-127.0.0.1}"
PORT="${WALLPIN_PORT:-4782}"
BASE="http://${HOST}:${PORT}"

cmd="${1:-help}"
case "$cmd" in
  random)
    curl -fsS -X POST "${BASE}/api/wallpapers/random/apply" | cat
    echo ""
    ;;
  next)
    pl="${2:-1}"
    res="$(curl -fsS -X POST "${BASE}/api/playlists/${pl}/next")"
    wid="$(printf '%s' "$res" | sed -n 's/.*"id":\([0-9]*\).*/\1/p' | head -n1)"
    if [[ -n "$wid" ]]; then
      curl -fsS -X POST -H "Content-Type: application/json" -d '{}' "${BASE}/api/wallpapers/${wid}/apply" | cat
      echo ""
    else
      echo "No se pudo obtener el siguiente fondo de la playlist ${pl}"
      exit 1
    fi
    ;;
  restore)
    curl -fsS -X POST "${BASE}/api/engine/restore" | cat
    echo ""
    ;;
  stop)
    curl -fsS -X POST -H "Content-Type: application/json" -d '{"monitor":"all"}' "${BASE}/api/engine/stop" | cat
    echo ""
    ;;
  eco)
    curl -fsS -X POST -H "Content-Type: application/json" -d '{"preset":"eco"}' "${BASE}/api/power/preset" | cat
    echo ""
    ;;
  sddm-test)
    curl -fsS -X POST "${BASE}/api/sddm/test" | cat
    echo ""
    ;;
  *)
    echo "Uso: ./wallpin-cli.sh {random|next [playlist_id]|restore|stop|eco|sddm-test}"
    ;;
esac
