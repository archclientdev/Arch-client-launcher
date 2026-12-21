# Changelog

## 2.0.1

### Fixed
- **Mod, shader, resource pack and modpack thumbnails**: WebP and GIF icons (very common on Modrinth) were never decoded, so many projects showed no image and the list looked like it flickered between runs. All four formats are now supported, large images are downscaled, thumbnails are cached on disk, failed downloads are retried, and projects without an icon fall back to their featured gallery picture.
- **Layout overflow**: text fields added their inner margin on top of the width they were given, which widened the whole page, pushed buttons off the right edge and made rows creep sideways. Fixed on every page; the Home page is now responsive and the layout was checked at 820x600, 940x700 and 1400x900.
- Lists no longer draw scrolled text over the header (the clip rectangle was replaced instead of intersected).
- Minecraft 1.17.x asks for Java 16, which no longer exists on Adoptium; Java 17 is used instead.
- Icons and thumbnails with soft edges are premultiplied in gamma space, so edges are no longer too bright.

### Improved
- New motion system: eased animations that continue smoothly when interrupted, pages slide and fade in, list rows appear one after another, cards lift on hover, buttons react to presses, sliders and selectors have spring-like feedback, toasts overshoot slightly.
- Thumbnails show a pulsing skeleton while loading and fade in.
- Glass cards with depth (soft shadow, top highlight), slim custom sliders, equal-height cards on Home, version and account selectors side by side.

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
