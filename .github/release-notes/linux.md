## Arch Client Launcher {{VERSION}} — Linux

A complete rewrite in Rust: one small native binary, no Python or Qt. See the [changelog](https://github.com/archclientdev/Arch-client-launcher/blob/linux/CHANGELOG.md) for everything that changed.

### Downloads

| File | Use it for |
|---|---|
| `ArchClient-{{VERSION}}-amd64.deb` / `-arm64.deb` | Debian, Ubuntu, Linux Mint, Pop!_OS |
| `ArchClient-{{VERSION}}-x86_64.rpm` / `-aarch64.rpm` | Fedora, openSUSE, RHEL-like (glibc 2.35+) |
| `ArchClient-{{VERSION}}-x86_64.pkg.tar.zst` | Arch Linux, CachyOS, Manjaro (`sudo pacman -U <file>`) |
| `ArchClient-{{VERSION}}-x86_64.AppImage` / `-aarch64.AppImage` | Any distribution, no install |
| `ArchClient-{{VERSION}}-linux-x86_64.tar.gz` / `-aarch64.tar.gz` | Portable archive with `install.sh` (installs into `~/.local`, no root) |
| `ArchClient-source-v{{VERSION}}.zip` | Source code |
| `SHA256SUMS-linux.txt` | Checksums (`sha256sum -c SHA256SUMS-linux.txt`) |

### Requirements
- glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+, Mint 21+, Arch/CachyOS, ...). On older systems build from source with `packaging/linux/build.sh`.
- OpenGL 2.0+ (Mesa software rendering works) and X11 or Wayland.
- Optional: WebKitGTK 4.1 (`webkit2gtk-4.1`) for the built-in browser. Without it, links open in your default browser.
