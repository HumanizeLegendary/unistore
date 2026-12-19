#!/usr/bin/env bash
# Собирает Debian-пакет UniStore (amd64) со встроенными Electron и Rust-бэкендом.
# Требования: cargo, npm (только для первой установки зависимостей Electron), dpkg-deb.
# Результат: dist/unistore_<версия>-1_amd64.deb
set -euo pipefail
umask 022

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

APP_ID="io.github.HumanizeLegendary.UniStore"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)"
REVISION="1"
ARCH="amd64"
OUT_DIR="${OUT_DIR:-$ROOT/dist}"
BUILD_DIR="${BUILD_DIR:-$ROOT/build/deb}"
PKG="$BUILD_DIR/unistore_${VERSION}-${REVISION}_${ARCH}"

if [ -z "$VERSION" ]; then
  echo "Не удалось определить версию из Cargo.toml" >&2
  exit 1
fi

# 1. Зависимости Electron (если ещё не установлены).
if [ ! -x "$ROOT/electron/node_modules/electron/dist/electron" ]; then
  echo "==> Установка Electron"
  (cd "$ROOT/electron" && npm ci --no-audit --no-fund)
fi

# 2. Сборка Rust-бэкенда.
echo "==> Сборка Rust-бэкенда"
cargo build --release --locked

# 3. Раскладка файлов пакета.
echo "==> Подготовка файлов пакета"
rm -rf "$PKG"
mkdir -p \
  "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/lib/unistore/electron" \
  "$PKG/usr/lib/unistore/assets" \
  "$PKG/usr/lib/unistore/target/release" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/metainfo" \
  "$PKG/usr/share/doc/unistore" \
  "$PKG/usr/share/icons/hicolor/scalable/apps"

install -m 755 "$ROOT/target/release/unistore" "$PKG/usr/lib/unistore/target/release/unistore"
install -m 644 "$ROOT/assets/unistore-512.png" "$PKG/usr/lib/unistore/assets/unistore-512.png"

install -m 644 \
  "$ROOT/electron/package.json" \
  "$ROOT/electron/main.js" \
  "$ROOT/electron/preload.js" \
  "$PKG/usr/lib/unistore/electron/"
cp -a "$ROOT/electron/node_modules/electron/dist" "$PKG/usr/lib/unistore/electron/dist"
# В пакете песочница Electron работает через user namespaces, setuid не нужен.
chmod 755 "$PKG/usr/lib/unistore/electron/dist/chrome-sandbox"

install -m 755 "$ROOT/packaging/unistore-launcher.sh" "$PKG/usr/bin/unistore"

install -m 644 "$ROOT/data/$APP_ID.desktop" "$PKG/usr/share/applications/$APP_ID.desktop"
install -m 644 "$ROOT/data/$APP_ID.metainfo.xml" "$PKG/usr/share/metainfo/$APP_ID.metainfo.xml"

install -m 644 "$ROOT/assets/unistore.svg" "$PKG/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"
for size in 32 48 64 128 256 512; do
  dir="$PKG/usr/share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  install -m 644 "$ROOT/assets/unistore-$size.png" "$dir/$APP_ID.png"
done

install -m 644 "$ROOT/README.md" "$PKG/usr/share/doc/unistore/README.md"
install -m 644 "$ROOT/LICENSE" "$PKG/usr/share/doc/unistore/LICENSE"
install -m 644 "$ROOT/debian/copyright" "$PKG/usr/share/doc/unistore/copyright"
gzip -9n -c "$ROOT/debian/changelog" > "$PKG/usr/share/doc/unistore/changelog.Debian.gz"
chmod 644 "$PKG/usr/share/doc/unistore/changelog.Debian.gz"

cat > "$PKG/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
EOF
cp "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"
chmod 755 "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"

INSTALLED_SIZE="$(du -sk "$PKG/usr" | cut -f1)"
cat > "$PKG/DEBIAN/control" <<EOF
Package: unistore
Version: ${VERSION}-${REVISION}
Architecture: ${ARCH}
Maintainer: HumanizeLegendary <252461732+HumanizeLegendary@users.noreply.github.com>
Installed-Size: ${INSTALLED_SIZE}
Depends: curl, ca-certificates, libgtk-3-0 | libgtk-3-0t64, libnss3, libxss1, libxtst6, libasound2 | libasound2t64, libgbm1, libxshmfence1, xdg-utils
Recommends: flatpak, snapd, apt
Section: admin
Priority: optional
Homepage: https://github.com/HumanizeLegendary/unistore
Description: unified app store for Flathub, Snap Store and APT
 UniStore is a desktop application that brings Flathub (Flatpak),
 Snap Store and APT together in one window with a GNOME-style
 interface.
 .
 It can search all three sources at once, show icons, screenshots,
 licenses and package details, and install or remove apps and
 packages with a live log.
EOF

( cd "$PKG" && find usr -type f -print0 | sort -z | xargs -0 md5sum ) > "$PKG/DEBIAN/md5sums"
chmod 644 "$PKG/DEBIAN/md5sums"

# 4. Сборка .deb.
mkdir -p "$OUT_DIR"
DEB="$OUT_DIR/unistore_${VERSION}-${REVISION}_${ARCH}.deb"
echo "==> Сборка $DEB"
dpkg-deb --root-owner-group -Zxz --build "$PKG" "$DEB"
echo "Готово: $DEB ($(du -h "$DEB" | cut -f1))"
