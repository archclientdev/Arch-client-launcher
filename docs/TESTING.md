# What is tested

| Area | How | Status |
|---|---|---|
| Core logic (UUIDs, PKCE, token encryption, path safety, redaction, config compatibility, omnibox rules, blocklist, `options.txt`, sound synthesis, i18n completeness) | `cargo test -p archcore` on every workflow run | ✅ |
| Whole install/launch pipeline: Java download, vanilla + Fabric install, command building, fake game start, Microsoft/Xbox sign-in, Modrinth + modpacks, hash rejection | `crates/core/examples/e2e.rs` against `tools/mockserver.py` on every workflow run | ✅ |
| Linux x86_64 and aarch64 builds, `.deb`, `.rpm`, `.AppImage`, `.tar.gz`, pacman package | Built by `linux.yml` on Ubuntu 22.04 (x86_64 and ARM runners) and an Arch Linux container; `arch-client --selftest` runs on the runner | ✅ |
| Windows x64 and x86 builds and installers | Built by `windows.yml` with Rust 1.77.2 / MSVC on `windows-latest`; `arch-client --selftest` runs on the runner for both architectures | ✅ |
| macOS universal app, `.dmg`, `.zip` | Built by `macos.yml` on `macos-latest`; `arch-client --selftest` runs on the runner | ✅ |
| Linux GUI and browser | Run in a virtual X server during development; every page visited, the Play flow executed against the mock servers | ✅ (manual) |
| GUI and browser on real Windows and macOS desktops | `--selftest` only checks the non-graphical parts there | ⚠️ not exercised automatically |
| Windows 7 / 8 / 8.1 and 32-bit machines | Built with the Windows 7-compatible toolchain (Rust 1.77.2, static CRT); no runner exists to execute them | ⚠️ |
| Real Mojang, Modrinth, Adoptium, Fabric/Quilt/Forge/NeoForge and Microsoft services | The test servers imitate their documented formats | ⚠️ only exercised by users so far |
| Forge / NeoForge installer run | Code path exists; no automated test | ⚠️ |
| Translucent window with a compositor, HiDPI, native Wayland | | ⚠️ |

If something fails on your machine, attach the log from *Console → Error logs*; tokens are masked automatically.
