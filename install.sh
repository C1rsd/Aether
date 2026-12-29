#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE="${1:-all}"

echo "==> Instalando Aether v3.6.0.0 (modo: $MODE)"

if command -v pacman >/dev/null 2>&1; then
  sudo pacman -S --needed base-devel cmake pkgconf ffmpeg || true
  if ! command -v linux-wallpaperengine >/dev/null 2>&1; then
    echo "[i] Las escenas de Wallpaper Engine son opcionales; no son necesarias para fondos estáticos o videos."
    echo "    Motores locales gratuitos disponibles: mpvpaper, awww o swaybg."
  fi
fi

cd "$PROJECT_DIR"
case "$MODE" in
  web)
    cargo build --release -p wallpin-web
    ;;
  native)
    cargo build --release -p aether-slint
    ;;
  all|*)
    cargo build --release -p wallpin-web
    cargo build --release -p aether-slint
    ;;
esac

chmod +x "$PROJECT_DIR/run.sh"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$APPS_DIR"
sed "s|__WALLPIN_EXEC__|$PROJECT_DIR/run.sh web|g" "$PROJECT_DIR/wallpin.desktop" > "$APPS_DIR/aether-wallpin.desktop"

echo ""
echo "==> ¡Listo! Ejecutá:"
echo "    ./run.sh web     # Interfaz editorial AETHER + Masonry + Ctrl+K + Plugins"
echo "    ./run.sh native  # Interfaz nativa Slint conectada al motor real"
