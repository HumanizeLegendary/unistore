#!/bin/sh
# Обёртка для Flatpak: zypak обеспечивает работу песочницы Chromium/Electron.
set -eu

APP_ID="io.github.HumanizeLegendary.UniStore"
export CHROME_DESKTOP="${CHROME_DESKTOP:-$APP_ID.desktop}"
export UNISTORE_ROOT=/app/main/resources/unistore-root

exec zypak-wrapper.sh /app/main/electron /app/main/resources/app "$@"
