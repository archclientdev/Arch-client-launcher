#!/usr/bin/env bash
# Builds Arch Client from source on your own machine (useful for old glibc, musl or other architectures).
# Needs: rustup or Rust >= 1.77, a C compiler and pkg-config.
# The built-in browser also needs the WebKitGTK development files:
#   Debian/Ubuntu: libwebkit2gtk-4.1-dev libgtk-3-dev   Arch: webkit2gtk-4.1 gtk3   Fedora: webkit2gtk4.1-devel gtk3-devel
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
command -v cargo >/dev/null || { echo "cargo not found. Install Rust from https://rustup.rs" >&2; exit 1; }
pkgs="-p arch-client"
if pkg-config --exists webkit2gtk-4.1 2>/dev/null; then pkgs="$pkgs -p arch-browser"; else echo "Skipping arch-browser: webkit2gtk-4.1 development files not found (the launcher still works)."; fi
cargo build --release --locked $pkgs
mkdir -p dist
cp target/release/arch-client dist/
if [ -f target/release/arch-browser ]; then cp target/release/arch-browser dist/; fi
dist/arch-client --selftest
echo "Done: dist/  ->  run ./packaging/linux/install.sh"
