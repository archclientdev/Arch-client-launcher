<div align="center">

<img src="assets/img/icon-256.png" width="96" alt="Arch Client logo">

# Arch Client Launcher

**A fast, lightweight Minecraft launcher with a built-in browser — written in Rust.**

[![Linux](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/linux.yml/badge.svg?branch=linux)](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/linux.yml)
[![Windows](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/windows.yml/badge.svg?branch=windows)](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/windows.yml)
[![macOS](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/macos.yml/badge.svg?branch=macos)](https://github.com/archclientdev/Arch-client-launcher/actions/workflows/macos.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

[Download](#download) · [Features](#features) · [Build from source](#build-from-source) · [Security](#security) · [Contributing](CONTRIBUTING.md)

<img src="docs/screenshots/launcher-home.png" width="720" alt="Arch Client Launcher — home page">

</div>

---

Version 2 is a ground-up rewrite of the Python/PyQt6 launcher. It is a single native executable of about 10 MB — no Python, no Qt, no installer dependencies — and it keeps the look, the workflow and the `config.json` of the previous version.

## Download

Every OS has its own branch and its own release. Pick yours on the [Releases page](https://github.com/archclientdev/Arch-client-launcher/releases):

| OS | Release | Packages |
|---|---|---|
| **Windows** 7 SP1 · 8 · 8.1 · 10 · 11 (x64 and x86) | `v2.0.1-windows` | installer `.exe`, portable `.zip` |
| **macOS** 10.13+ (Intel and Apple Silicon) | `v2.0.1-macos` | `.dmg`, `.zip` (universal app) |
| **Linux** (Arch, CachyOS, Ubuntu, Mint, Debian, Fedora, openSUSE, Void, …) x86_64 and aarch64 | `v2.0.1-linux` | `.deb`, `.rpm`, `.pkg.tar.zst`, `.AppImage`, `.tar.gz` |

Each release also contains the source archive and a `SHA256SUMS-*.txt` file. For comparison, the Windows installer shrank from 34 MB to about 5 MB and the Linux `.deb` from 69 MB to about 4 MB.

## Features

- **All loaders** — Vanilla, Fabric, Quilt, Forge and NeoForge. Missing game files, loader and Java are downloaded automatically (portable Temurin, no admin rights needed).
- **Accounts** — offline accounts and Microsoft accounts (OAuth2 + PKCE; you provide your own Azure application `client_id`, as before).
- **Mods and modpacks** — search Modrinth for mods, resource packs and shaders, install them with their required dependencies, and install or import `.mrpack` modpacks into separate instances.
- **Performance tuning** — performance mods per loader, an optimized `options.txt`, and OS-specific tweaks: gamemode / MangoHud / jemalloc / huge pages / NUMA on Linux, GPU preference / Game Mode / CPU priority / power plan on Windows, `caffeinate` on macOS.
- **Built-in browser** — a separate window on the operating system's own web engine (WebView2, WKWebView, WebKitGTK): tabs, bookmarks, history, downloads, find in page, zoom, printing, DevTools, private windows, a choice of search engines, HTTPS-only mode, tracker blocking and permission lockdown.
- **Sound and animation** — synthesized UI sounds with proper envelopes (no audio library needed), smooth page transitions, sliding selectors and toasts.
- **Truly cross-platform** — one code base; per-OS code paths for Windows 7/8.1/10/11, macOS and Linux (X11 and Wayland).

<div align="center">
<img src="docs/screenshots/launcher-optimize.png" width="400" alt="Optimize page"> <img src="docs/screenshots/launcher-settings.png" width="400" alt="Settings page">
<img src="docs/screenshots/browser-window.png" width="820" alt="Arch Browser window">
</div>

## Platform notes

| | Notes |
|---|---|
| **Windows 7 / 8 / 8.1** | Built with Rust 1.77.2, the last release that supports these systems. The C runtime is linked statically, so no Visual C++ Redistributable is needed. The browser needs the WebView2 Runtime **109** (the last version for these systems); without it, links open in the default browser. |
| **Windows x86 (32-bit)** | Java 32-bit is limited to about 1.4 GB of heap; the launcher caps the memory and switches to the serial GC automatically. |
| **macOS** | Universal binary. The app is ad-hoc signed, not notarized: on first launch use right-click → *Open*, or `xattr -dr com.apple.quarantine ArchClient.app`. |
| **Linux** | Packages need glibc 2.35+. On older systems or other architectures, build from source with `packaging/linux/build.sh`. The browser needs WebKitGTK 4.1 (`webkit2gtk-4.1`); it is optional. |

## Build from source

You need Rust. The repository pins **1.77.2** (`rust-toolchain.toml`) so the Windows 7 build keeps working; any newer Rust also builds Windows 10+, Linux and macOS.

```sh
git clone https://github.com/archclientdev/Arch-client-launcher
cd Arch-client-launcher
cargo build --release --locked -p arch-client -p arch-browser
./target/release/arch-client --selftest     # quick headless check
./target/release/arch-client
```

Helper scripts:

| Platform | Command | Output |
|---|---|---|
| Linux | `packaging/linux/build.sh`, then `packaging/linux/install.sh` | `dist/`, installed into `~/.local/opt/arch-client` |
| Linux | `packaging/linux/package.sh <version> <arch> <bin-dir> <out-dir>` | `.tar.gz`, `.deb`, `.rpm`, `.AppImage` |
| Arch / CachyOS | `cd packaging/linux && makepkg -si` | pacman package |
| Windows | `packaging\windows\build.ps1 [-Arch x64\|x86\|both] [-Installer]` | `dist\*.zip` (and Inno Setup installers) |
| macOS | `packaging/macos/build.sh` | `dist/ArchClient.app`, `.dmg`, `.zip` |

Linux build dependencies for the browser: `libwebkit2gtk-4.1-dev libgtk-3-dev` (Debian/Ubuntu), `webkit2gtk-4.1 gtk3` (Arch), `webkit2gtk4.1-devel gtk3-devel` (Fedora).

## Upgrading from the Python version

The settings file (`config.json`) is read as-is from the same location, including accounts and tuning options. Microsoft refresh tokens are encrypted the first time the file is saved. Your `.minecraft` folder, mods and worlds are untouched.

## Security

- Microsoft refresh tokens are encrypted on disk with XChaCha20-Poly1305. The key is derived from a random per-install key file (mode 0600), the machine id and the user name, so copying `config.json` alone to another machine does not expose the account. It does **not** protect against other processes running as your own user.
- Downloads use HTTPS only. Files with a published hash (SHA-1 for Mojang, SHA-512 for Modrinth, SHA-256 for Java) are verified and rejected on mismatch; files without a hash are only fetched from a short list of trusted hosts.
- Archive extraction blocks `../`, absolute paths, drive letters, symlinks that leave the destination folder and decompression bombs.
- Microsoft sign-in uses PKCE and a `state` check on a loopback port and rejects requests whose `Host` header is not localhost.
- Access tokens are masked in the console, in log files and in error reports.
- Log4Shell hardening is applied to every launch (`-Dlog4j2.formatMsgNoLookups=true` plus Mojang's patched logging configuration for old versions).
- The browser only accepts privileged commands from its own internal pages, which carry a per-session random nonce. Web pages can only send keyboard shortcuts and a favicon URL. Executable downloads are blocked until you explicitly allow them, and the "open" button never launches executables.
- Tracker blocking blocks top-level navigations by domain and filters sub-requests with an injected script. It is best-effort, not a replacement for a full content blocker.

Please report vulnerabilities privately — see [SECURITY.md](SECURITY.md).

## Project layout

```
crates/core      launcher logic (no GUI): config, Mojang/loader installers, Java, auth, Modrinth, tuning, sound
crates/launcher  the egui application (arch-client)
crates/browser   the browser window (arch-browser), built on wry + tao
assets/          fonts, icons, logo
packaging/       Linux, Windows and macOS packaging scripts
tools/           mock servers and generators used for offline testing
docs/            architecture notes, testing report, screenshots
```

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/TESTING.md](docs/TESTING.md).

## Branches and releases

The three branches `linux`, `windows` and `macos` contain the same source tree. Pushing to a branch runs its workflow, which builds and tests that platform and publishes the release `v<version>-<os>` with all assets.

## License

GPL-3.0-or-later, like the original project. Bundled assets: Inter and JetBrains Mono fonts (SIL Open Font License 1.1), Lucide icons (ISC).
