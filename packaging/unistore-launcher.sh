#!/bin/sh
# Запуск установленного UniStore (deb-пакет или Flatpak).
set -eu

APP_ID="io.github.HumanizeLegendary.UniStore"
export CHROME_DESKTOP="${CHROME_DESKTOP:-$APP_ID.desktop}"

UNISTORE_ROOT="${UNISTORE_ROOT:-/usr/lib/unistore}"
ELECTRON_BIN="${UNISTORE_ELECTRON_BIN:-$UNISTORE_ROOT/electron/dist/electron}"
ELECTRON_APP="${UNISTORE_ELECTRON_APP:-$UNISTORE_ROOT/electron}"

export UNISTORE_ROOT
exec "$ELECTRON_BIN" "$ELECTRON_APP" "$@"
