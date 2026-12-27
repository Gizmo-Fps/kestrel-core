#!/usr/bin/env bash
set -euo pipefail

echo "=============================================="
echo "  Kestrel Core — Quick Installer (Panel/Node)"
echo "=============================================="

if ! command -v docker >/dev/null 2>&1; then
  echo "[!] Docker is required. Install it from https://get.docker.com"
  exit 1
fi

MODE="${1:-panel}"
INSTALL_DIR="${KESTREL_DIR:-/opt/kestrel-core}"

mkdir -p "$INSTALL_DIR"
cd "$INSTALL_DIR"

if [ ! -d ".git" ]; then
  git clone https://github.com/Gizmo-Fps/kestrel-core.git .
else
  git pull --ff-only
fi

if [ "$MODE" = "panel" ]; then
  echo "[+] Starting Kestrel Core Panel on port 3000..."
  docker compose up -d --build kestrel-panel
  echo "[✓] Kestrel Core Panel is running!"
elif [ "$MODE" = "daemon" ]; then
  if [ ! -f "kestreld.toml" ]; then
    echo "[!] Paste your kestreld.toml from the Kestrel Panel Admin into $INSTALL_DIR/kestreld.toml first."
    exit 1
  fi
  echo "[+] Starting Kestrel Daemon (kestreld) on port 8443..."
  docker compose up -d --build kestreld
  echo "[✓] Kestrel Daemon is running!"
else
  echo "Usage: $0 [panel|daemon]"
  exit 1
fi
