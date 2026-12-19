#!/usr/bin/env bash
# Устанавливает иконки, ярлык в меню приложений и ярлык на рабочем столе UniStore.
# Удалить: ./install-desktop.sh --uninstall
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_HOME="${XDG_BIN_HOME:-$HOME/.local/bin}"
APP_DIR="$DATA_HOME/applications"
DESKTOP="$APP_DIR/unistore.desktop"
LAUNCHER="$BIN_HOME/unistore"

ICON_SIZES=(32 48 64 128 256 512)
ICON_BASE="$DATA_HOME/icons/hicolor"

refresh_caches() {
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
  fi
  if command -v xdg-desktop-menu >/dev/null 2>&1; then
    xdg-desktop-menu forceupdate >/dev/null 2>&1 || true
  fi
  if [ -f "$ICON_BASE/index.theme" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$ICON_BASE" >/dev/null 2>&1 || true
  fi
}

# Папка рабочего стола текущего пользователя (с учётом локали).
find_desktop_dir() {
  local d=""
  if command -v xdg-user-dir >/dev/null 2>&1; then
    d="$(xdg-user-dir DESKTOP 2>/dev/null || true)"
  fi
  if [ -z "$d" ] || [ "$d" = "$HOME" ]; then
    if [ -d "$HOME/Desktop" ]; then
      d="$HOME/Desktop"
    elif [ -d "$HOME/Рабочий стол" ]; then
      d="$HOME/Рабочий стол"
    fi
  fi
  printf '%s' "$d"
}

DESKTOP_DIR="$(find_desktop_dir)"
DESKTOP_COPY=""
if [ -n "$DESKTOP_DIR" ] && [ -d "$DESKTOP_DIR" ]; then
  DESKTOP_COPY="$DESKTOP_DIR/UniStore.desktop"
fi

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$DESKTOP" "$LAUNCHER" "$ICON_BASE/scalable/apps/unistore.svg"
  for size in "${ICON_SIZES[@]}"; do
    rm -f "$ICON_BASE/${size}x${size}/apps/unistore.png"
  done
  [ -n "$DESKTOP_COPY" ] && rm -f "$DESKTOP_COPY"
  # Копия, установленная предыдущей версией установщика.
  rm -f "$HOME/Desktop/UniStore.desktop" "$HOME/Рабочий стол/UniStore.desktop" 2>/dev/null || true
  refresh_caches
  echo "Ярлыки, лаунчер и иконки UniStore удалены."
  exit 0
fi

# 1. Иконки: SVG для масштабирования и PNG всех основных размеров для панели задач и доков.
mkdir -p "$ICON_BASE/scalable/apps"
install -m 644 "$DIR/assets/unistore.svg" "$ICON_BASE/scalable/apps/unistore.svg"
for size in "${ICON_SIZES[@]}"; do
  src="$DIR/assets/unistore-$size.png"
  if [ ! -f "$src" ]; then
    echo "Предупреждение: нет иконки $src — пропускаю размер $size." >&2
    continue
  fi
  mkdir -p "$ICON_BASE/${size}x${size}/apps"
  install -m 644 "$src" "$ICON_BASE/${size}x${size}/apps/unistore.png"
done

# 2. Лаунчер в ~/.local/bin: путь без пробелов для .desktop и запуск из терминала.
mkdir -p "$BIN_HOME" "$APP_DIR"
run_path="$DIR/run.sh"
quoted_run="'${run_path//\'/\'\\\'\'}'"
{
  printf '%s\n' '#!/usr/bin/env bash'
  printf 'exec %s "$@"\n' "$quoted_run"
} > "$LAUNCHER"
chmod 755 "$LAUNCHER"

# 3. Ярлык для меню приложений: запускает лаунчер, иконка берётся из темы hicolor.
sed \
  -e "s|^Exec=.*|Exec=\"$LAUNCHER\"|" \
  -e "s|^Icon=.*|Icon=unistore|" \
  -e "s|^Path=.*|Path=$DIR|" \
  "$DIR/unistore.desktop" > "$DESKTOP"
chmod 755 "$DESKTOP"
gio set "$DESKTOP" metadata::trusted true >/dev/null 2>&1 || true

# 4. Копия ярлыка на рабочем столе (запускается двойным кликом, без терминала).
if [ -n "$DESKTOP_COPY" ]; then
  install -m 755 "$DESKTOP" "$DESKTOP_COPY"
  chmod 755 "$DESKTOP_COPY"
  # GNOME (Desktop Icons NG) запускает ярлыки с рабочего стола только после отметки «доверенный».
  gio set "$DESKTOP_COPY" metadata::trusted true >/dev/null 2>&1 || true
fi

refresh_caches

echo "Готово. Установлено:"
echo "  ярлык в меню:   $DESKTOP"
if [ -n "$DESKTOP_COPY" ]; then
  echo "  ярлык на столе: $DESKTOP_COPY"
else
  echo "  ярлык на столе: папка рабочего стола не найдена (пропущено)"
fi
echo "  иконка:         $ICON_BASE/{scalable,32x32,48x48,64x64,128x128,256x256,512x512}/apps/unistore.*"
echo "  запуск:         $LAUNCHER"
echo "Ярлык «UniStore» появится в меню приложений (возможно, через несколько секунд)."
