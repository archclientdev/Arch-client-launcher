# Contributing

Thanks for helping out! A few things make reviews quick.

## Ground rules
- **Rust 1.77.2 must keep working.** It is the last toolchain that supports Windows 7/8/8.1. Do not add dependencies (or bump versions in `Cargo.lock`) that need a newer compiler. The `rust-version` field and CI will tell you.
- **English only in code**: comments, log messages and error strings. User-facing text goes into `crates/core/src/i18n.rs` (one table with English and Vietnamese; the tests check both are complete).
- Keep the three platform branches (`linux`, `windows`, `macos`) identical: make a change on one branch, then cherry-pick it onto the other two.

## Development
```sh
cargo test --locked -p archcore -- --test-threads=1

# End-to-end test: fake Mojang/Fabric/Adoptium/Microsoft/Modrinth servers, a fake `java`, no real network
python3 tools/mockserver.py 18765 &
. tools/mock-env.sh 18765
ARCH_NO_SYSTEM_JAVA=1 cargo run --locked -p archcore --example e2e

cargo run -p arch-client                 # the launcher
cargo run -p arch-browser -- --url https://example.org
```

Useful environment variables: `ARCH_CONFIG_DIR`, `ARCH_CACHE_DIR` (use a scratch config), `ARCH_ALLOW_MULTI=1` (allow a second launcher window), `ARCH_BROWSER_DEBUG=1` (log browser IPC), `ARCH_TRANSLUCENT=0|1`.

## GUI notes
- egui blends alpha differently from CSS. Use `theme::with_alpha` / `theme::white`, never `Color32::from_rgba_unmultiplied` or `from_white_alpha`.
- Icons come from `assets/svg` and are rendered by `tools/gen_icons.py`.

## Pull requests
Describe what changed and how you tested it (see the PR template). Small, focused PRs are easiest to review.
