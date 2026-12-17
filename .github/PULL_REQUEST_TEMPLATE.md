## What does this change?

## How was it tested?
- [ ] `cargo test --locked -p archcore -- --test-threads=1`
- [ ] End-to-end test with `tools/mockserver.py` (see CONTRIBUTING.md)
- [ ] Ran the GUI on: <!-- Windows / macOS / Linux -->

## Checklist
- [ ] Code comments and log messages are in English; UI text goes through `crates/core/src/i18n.rs` (English + Vietnamese)
- [ ] No new dependency that needs a Rust newer than 1.77.2 (Windows 7 support)
