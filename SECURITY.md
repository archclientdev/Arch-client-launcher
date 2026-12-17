# Security policy

## Reporting a vulnerability

Please **do not** open a public issue for security problems. Use GitHub's private reporting instead:
<https://github.com/archclientdev/Arch-client-launcher/security/advisories/new>

Include the launcher version, your operating system, and steps to reproduce. You can expect an answer within a few days.

## Supported versions

Only the latest release of each platform receives security fixes.

## Threat model in short

- The launcher downloads and runs code (game files, Java, loaders, mods). It verifies hashes published by Mojang, Modrinth and Adoptium, accepts downloads over HTTPS only, and refuses unhashed files from hosts outside a short allow-list.
- Sign-in tokens are encrypted at rest. This protects a copied `config.json`; it cannot protect against malware already running as your user.
- The built-in browser treats every web page as untrusted: only internal pages that carry a per-session nonce can issue privileged commands.
- Mods and modpacks run with the full permissions of the game. Only install content you trust.
