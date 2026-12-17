#!/usr/bin/env bash
# Builds the Linux release assets (tar.gz, .deb, .rpm, .AppImage) from already-built binaries.
# Usage: package.sh <version> <x86_64|aarch64> <directory-with-binaries> <output-directory>
set -euo pipefail
VERSION="$1"; ARCH="$2"; BIN="$(cd "$3" && pwd)"; OUT="$4"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "$ARCH" in x86_64) DEB=amd64;; aarch64) DEB=arm64;; *) echo "unsupported arch $ARCH" >&2; exit 1;; esac
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
DESKTOP="$ROOT/packaging/linux/arch-client.desktop"; ICON="$ROOT/assets/img/icon-256.png"

# --- tar.gz (portable; contains install.sh)
T="ArchClient-$VERSION-linux-$ARCH"; mkdir -p "$WORK/$T"
cp "$BIN/arch-client" "$BIN/arch-browser" "$WORK/$T/"
cp "$ROOT/LICENSE" "$ROOT/README.md" "$ROOT/packaging/linux/install.sh" "$ROOT/packaging/linux/uninstall.sh" "$DESKTOP" "$WORK/$T/"
tar -C "$WORK" --owner=0 --group=0 -czf "$OUT/$T.tar.gz" "$T"

# --- .deb
D="$WORK/deb"; mkdir -p "$D/DEBIAN" "$D/usr/bin" "$D/usr/share/applications" "$D/usr/share/icons/hicolor/256x256/apps" "$D/usr/share/doc/arch-client"
install -m755 "$BIN/arch-client" "$BIN/arch-browser" "$D/usr/bin/"
install -m644 "$DESKTOP" "$D/usr/share/applications/arch-client.desktop"
install -m644 "$ICON" "$D/usr/share/icons/hicolor/256x256/apps/arch-client.png"
install -m644 "$ROOT/LICENSE" "$D/usr/share/doc/arch-client/copyright"
SIZE=$(du -sk "$D/usr" | cut -f1)
cat > "$D/DEBIAN/control" <<CTRL
Package: arch-client
Version: $VERSION
Section: games
Priority: optional
Architecture: $DEB
Installed-Size: $SIZE
Depends: libc6 (>= 2.35), libgl1, libxkbcommon0
Recommends: libwebkit2gtk-4.1-0, libgtk-3-0, gamemode
Maintainer: Arch Client <noreply@github.com>
Homepage: https://github.com/archclientdev/Arch-client-launcher
Description: Arch Client - Minecraft launcher
 A lightweight Minecraft launcher with Fabric, Quilt, Forge and NeoForge support,
 Modrinth mods and modpacks, per-OS performance tuning and a built-in browser.
CTRL
dpkg-deb --root-owner-group --build "$D" "$OUT/ArchClient-$VERSION-$DEB.deb" >/dev/null

# --- .rpm
if command -v rpmbuild >/dev/null; then
  R="$WORK/rpm"; mkdir -p "$R"/{BUILD,RPMS,SOURCES,SPECS}
  cat > "$R/SPECS/arch-client.spec" <<SPEC
Name: arch-client
Version: $VERSION
Release: 1
Summary: Arch Client - Minecraft launcher
License: GPL-3.0-or-later
URL: https://github.com/archclientdev/Arch-client-launcher
%global debug_package %{nil}
%global _build_id_links none
%global __strip /bin/true
%description
A lightweight Minecraft launcher with Fabric, Quilt, Forge and NeoForge support,
Modrinth mods and modpacks, per-OS performance tuning and a built-in browser.
%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications %{buildroot}/usr/share/icons/hicolor/256x256/apps
install -m755 $BIN/arch-client $BIN/arch-browser %{buildroot}/usr/bin/
install -m644 $DESKTOP %{buildroot}/usr/share/applications/arch-client.desktop
install -m644 $ICON %{buildroot}/usr/share/icons/hicolor/256x256/apps/arch-client.png
%files
/usr/bin/arch-client
/usr/bin/arch-browser
/usr/share/applications/arch-client.desktop
/usr/share/icons/hicolor/256x256/apps/arch-client.png
SPEC
  rpmbuild -bb --define "_topdir $R" --target "$ARCH" "$R/SPECS/arch-client.spec" >/dev/null
  cp "$R"/RPMS/*/arch-client-*.rpm "$OUT/ArchClient-$VERSION-$ARCH.rpm"
else
  echo "rpmbuild not found: skipping .rpm" >&2
fi

# --- AppImage (the host still provides GTK/WebKitGTK for the browser)
A="$WORK/AppDir"; mkdir -p "$A/usr/bin"
install -m755 "$BIN/arch-client" "$BIN/arch-browser" "$A/usr/bin/"
install -m644 "$DESKTOP" "$A/arch-client.desktop"; cp "$ICON" "$A/arch-client.png"; cp "$ICON" "$A/.DirIcon"
cat > "$A/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/arch-client" "$@"
RUN
chmod +x "$A/AppRun"
TOOL="$WORK/appimagetool"
curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
chmod +x "$TOOL"
ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$A" "$OUT/ArchClient-$VERSION-$ARCH.AppImage" >/dev/null 2>&1
ls -la "$OUT"
