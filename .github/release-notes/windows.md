## Arch Client Launcher {{VERSION}} — Windows

A complete rewrite in Rust: one small native executable, no Python or Qt. Runs on **Windows 7 SP1, 8, 8.1, 10 and 11**, both **x64** and **x86 (32-bit)**. See the [changelog](https://github.com/archclientdev/Arch-client-launcher/blob/windows/CHANGELOG.md) for everything that changed.

### Downloads

| File | Use it for |
|---|---|
| `ArchClient-{{VERSION}}-windows-x64-setup.exe` | Installer for 64-bit Windows (per-user, no admin rights needed) |
| `ArchClient-{{VERSION}}-windows-x86-setup.exe` | Installer for 32-bit Windows (also runs on 64-bit) |
| `ArchClient-{{VERSION}}-windows-x64.zip` / `-x86.zip` | Portable: unzip anywhere and run `arch-client.exe` |
| `ArchClient-source-v{{VERSION}}.zip` | Source code |
| `SHA256SUMS-windows.txt` | Checksums (`certutil -hashfile <file> SHA256`) |

### Notes
- Windows 7 / 8 / 8.1: the built-in browser needs the Microsoft Edge WebView2 Runtime, version 109 or older (the last one that supports those systems). Without it the launcher opens links in your default browser.
- The executables are not code-signed, so SmartScreen may show a warning on first launch ("More info" → "Run anyway").
- Java is downloaded automatically (Temurin). On 32-bit Windows the game heap is limited to about 1.4 GB.
