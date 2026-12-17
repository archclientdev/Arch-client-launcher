## Arch Client Launcher {{VERSION}} — macOS

A complete rewrite in Rust: one small native app, no Python or Qt. Universal build for **Intel and Apple Silicon**, macOS 10.13 or newer. See the [changelog](https://github.com/archclientdev/Arch-client-launcher/blob/macos/CHANGELOG.md) for everything that changed.

### Downloads

| File | Use it for |
|---|---|
| `ArchClient-{{VERSION}}-macos-universal.dmg` | Disk image: drag **ArchClient** to *Applications* |
| `ArchClient-{{VERSION}}-macos-universal.zip` | The same app as a zip |
| `ArchClient-source-v{{VERSION}}.zip` | Source code |
| `SHA256SUMS-macos.txt` | Checksums (`shasum -a 256 -c SHA256SUMS-macos.txt`) |

### First launch
The app is ad-hoc signed but not notarized, so Gatekeeper may block it the first time. Right-click the app → **Open**, or run:

```sh
xattr -dr com.apple.quarantine /Applications/ArchClient.app
```
