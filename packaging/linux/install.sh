#!/usr/bin/env bash
# Installs Arch Client for the current user (no root needed). Works on any distribution.
# Usage: ./install.sh [directory-with-binaries]        Uninstall: ./uninstall.sh
set -euo pipefail
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
src="${1:-}"
if [ -z "$src" ]; then
  for c in "$script_dir" "$script_dir/../../target/release" "$script_dir/../../dist" "$script_dir/../../bin/linux-$(uname -m)"; do
    if [ -x "$c/arch-client" ]; then src="$(cd "$c" && pwd)"; break; fi
  done
fi
if [ -z "$src" ] || [ ! -x "$src/arch-client" ]; then
  echo "Could not find the arch-client binary. Run ./packaging/linux/build.sh first, or pass the directory that contains it." >&2
  exit 1
fi
prefix="${PREFIX:-$HOME/.local/opt/arch-client}"
mkdir -p "$prefix" "$HOME/.local/bin"
install -m755 "$src/arch-client" "$prefix/arch-client"
if [ -x "$src/arch-browser" ]; then install -m755 "$src/arch-browser" "$prefix/arch-browser"; fi
ln -sf "$prefix/arch-client" "$HOME/.local/bin/arch-client"
"$prefix/arch-client" --install-shortcuts >/dev/null || true
echo "Installed to $prefix"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "Note: add \$HOME/.local/bin to your PATH to run 'arch-client' from a terminal.";; esac

# The built-in browser needs WebKitGTK 4.1 at runtime.
have_webkit() { ldconfig -p 2>/dev/null | grep -q 'libwebkit2gtk-4.1' || ls /usr/lib*/libwebkit2gtk-4.1.so* /usr/lib/*/libwebkit2gtk-4.1.so* >/dev/null 2>&1; }
if ! have_webkit; then
  echo
  echo "The built-in browser needs WebKitGTK 4.1, which was not found. Install it with:"
  if   command -v pacman >/dev/null;       then echo "  sudo pacman -S --needed webkit2gtk-4.1 gtk3"
  elif command -v apt-get >/dev/null;      then echo "  sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0     (Ubuntu 22.04+, Debian 12+, Mint 21+)"
  elif command -v dnf >/dev/null;          then echo "  sudo dnf install webkit2gtk4.1 gtk3"
  elif command -v zypper >/dev/null;       then echo "  sudo zypper install libwebkit2gtk-4_1-0 gtk3"
  elif command -v xbps-install >/dev/null; then echo "  sudo xbps-install -S webkit2gtk gtk+3"
  elif command -v apk >/dev/null;          then echo "  sudo apk add webkit2gtk-4.1 gtk+3.0"
  fi
  echo "It is optional: the launcher works without it and opens web pages in your default browser instead."
fi
