# Architecture

```
arch-client (egui)  ──uses──▶  archcore  ◀──uses──  arch-browser (wry + tao)
      │                                                    ▲
      └──────────── spawns ────────────────────────────────┘   shared files: browser/settings.json, browser/data.json
```

## archcore (`crates/core`)
Everything that is not drawing: `paths`, `platform` (OS/arch/RAM/GPU detection, per-OS branches), `config` (reads the Python-era `config.json`), `secure` (token encryption, safe paths, redaction, URL policy), `net` (HTTP, hash-verified downloads, offline cache), `archive` (safe zip/tar.gz), `mojang` (version JSON → libraries/assets/natives → launch command), `loaders` (Fabric, Quilt, Forge, NeoForge), `java` (discovery + Temurin download), `auth` (offline UUIDs, Microsoft/Xbox/XSTS/Minecraft sign-in), `modrinth` (search, dependencies, `.mrpack`), `launch` (JVM flags, per-OS tuning, process start), `optimize`, `sound` (synthesis + playback), `i18n`, `shortcuts`, `browserdata` (settings, omnibox rules, blocklist).

All service URLs go through `endpoints.rs` and can be redirected with `ARCH_*_URL` variables, which is how the offline end-to-end test works.

## arch-client (`crates/launcher`)
A single-window egui app. Background work runs on threads and talks to the UI through an `mpsc` channel (`Msg` in `app.rs`); long jobs share one `busy` slot and a cancel flag. Custom widgets live in `widgets.rs`, one file per page in `pages/`. The window is undecorated and drawn by hand (rounded, optionally translucent).

## arch-browser (`crates/browser`)
One tao window containing a toolbar webview (HTML, `ui/toolbar.html`) and one child webview per tab. Internal pages (`arch://newtab`, `history`, `bookmarks`, `downloads`, `settings`, `warn`) are served by a custom protocol from one HTML template. On Linux the child webviews live in a `gtk::Fixed`; on Windows/macOS they are native child views.

WebKitGTK shares the user-content manager (init scripts and the IPC handler) between all webviews of one `WebContext`. The toolbar therefore gets its own context and only the first tab registers scripts, IPC and the protocol; IPC messages from tabs cannot be attributed to a tab and are matched by URL or the active tab.

Security boundary: web pages can post messages, but privileged commands must carry the per-session nonce that is only embedded in internal pages.

## Releases
`linux`, `windows` and `macos` branches hold the same source. Each has a workflow (`.github/workflows/<os>.yml`) that runs the tests, builds and self-tests the binaries, packages them and creates the `v<version>-<os>` release.
