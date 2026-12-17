# Changelog

## 2.0.0

Complete rewrite in Rust.

### New
- Single native executable (about 10 MB) instead of a bundled Python/PyQt6 application.
- **Browser** page and a separate `arch-browser` window: tabs, bookmarks, history, downloads, find in page, zoom, printing, DevTools, private windows, HTTPS-only mode, tracker blocking, permission lockdown, Global Privacy Control.
- **Modpacks**: install from Modrinth or import `.mrpack` files; every modpack is its own instance with the exact loader version it asks for.
- **macOS** support (universal Intel + Apple Silicon app).
- **Windows 7, 8, 8.1, 10, 11** on x64 and x86; every mainstream Linux distribution on x86_64 and aarch64.
- Linux packages: `.deb`, `.rpm`, `.pkg.tar.zst`, `.AppImage`, `.tar.gz`. Windows installers. macOS `.dmg`.
- Reworked UI sounds, page transitions, sliding selectors, toasts and a modal confirmation dialog.
- Rewritten, more factual UI text (English and Vietnamese).

### Security
- Encrypted Microsoft refresh tokens, hash verification for every download, HTTPS-only downloads with a trusted-host list.
- Safe archive extraction (zip-slip, symlinks, decompression bombs).
- PKCE + `state` + `Host` checks for Microsoft sign-in.
- Access tokens masked in logs and error reports; Log4Shell hardening on every launch.

### Compatibility
- Reads the existing `config.json` (accounts and tuning options included).
