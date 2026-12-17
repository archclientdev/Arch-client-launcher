# What is tested

| Area | How | Status |
|---|---|---|
| Core logic (UUIDs, PKCE, token encryption, path safety, redaction, config compatibility, omnibox rules, blocklist, `options.txt`, sound synthesis, i18n completeness) | `cargo test -p archcore` | ✅ in CI on every run |
| Whole install/launch pipeline: Java download, vanilla + Fabric install, command building, fake game start, Microsoft/Xbox sign-in, Modrinth + modpacks, hash rejection | `crates/core/examples/e2e.rs` against `tools/mockserver.py` | ✅ in CI on every run |
| Linux GUI and browser | Run in a virtual X server; all pages visited, Play flow executed against the mock servers | ✅ (manual, developer machine) |
| Windows / macOS / Linux binaries | Built by the release workflows, then `arch-client --selftest` is executed on the runner | see the workflow runs |
| Real Mojang, Modrinth, Adoptium, Fabric/Quilt/Forge/NeoForge and Microsoft services | The test servers imitate their documented formats | ⚠️ only exercised by users so far |
| Forge / NeoForge installer run | Code path exists; no automated test | ⚠️ |
| Windows 7 / 8 / 8.1 and 32-bit machines | Built with the Windows 7-compatible toolchain; no runner exists to execute them | ⚠️ |

If something fails on your machine, attach the log from *Console → Error logs*; tokens are masked automatically.
