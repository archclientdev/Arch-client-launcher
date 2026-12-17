#!/usr/bin/env bash
set -euo pipefail
prefix="${PREFIX:-$HOME/.local/opt/arch-client}"
if [ -x "$prefix/arch-client" ]; then "$prefix/arch-client" --remove-shortcuts >/dev/null || true; fi
rm -rf "$prefix"; rm -f "$HOME/.local/bin/arch-client"
echo "Removed. Your settings stay in ~/.config/arch-client-launcher (delete it by hand if you want a clean slate)."
