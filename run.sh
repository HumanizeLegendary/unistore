#!/usr/bin/env bash
# Сборка серверной части (при необходимости) и запуск UniStore в окне Electron.
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$DIR"

ELECTRON_DIR="$DIR/electron"
ELECTRON_BIN="$ELECTRON_DIR/node_modules/electron/dist/electron"

if [ ! -x "$ELECTRON_BIN" ]; then
  echo "Не найден Electron. Установите зависимости: cd \"$ELECTRON_DIR\" && npm install" >&2
  exit 1
fi

# Пересобираем Rust-часть, только если бинарника нет или исходники/статика новее.
need_build=0
if [ ! -x target/release/unistore ]; then
  need_build=1
elif [ -n "$(find src static assets Cargo.toml -newer target/release/unistore -print -quit 2>/dev/null)" ]; then
  need_build=1
fi
if [ "$need_build" = "1" ]; then
  cargo build --release
fi

exec "$ELECTRON_BIN" "$ELECTRON_DIR" "$@"
