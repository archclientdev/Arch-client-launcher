//! Security: sign-in token encryption, path traversal protection, token masking in logs and download URL checks.
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

const PREFIX: &str = "enc1:";

fn machine_id() -> String {
    if let Ok(s) = std::fs::read_to_string("/etc/machine-id") { return s.trim().to_string(); }
    for k in ["COMPUTERNAME", "HOSTNAME", "HOST"] {
        if let Ok(v) = std::env::var(k) { if !v.is_empty() { return v; } }
    }
    String::from("unknown-host")
}

/// 256-bit key = SHA-256(random key file in the config directory + machine-id + user name).
/// Copying config.json alone to another machine will not decrypt the tokens.
fn key() -> [u8; 32] {
    let kf = crate::paths::config_dir().join(".keyring");
    let mut seed = std::fs::read(&kf).unwrap_or_default();
    if seed.len() != 32 {
        seed = vec![0u8; 32];
        let _ = getrandom::getrandom(&mut seed);
        let _ = crate::util::write_atomic(&kf, &seed, true);
    }
    let mut h = Sha256::new();
    h.update(b"arch-client/token-key/v1");
    h.update(&seed);
    h.update(machine_id().as_bytes());
    h.update(std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default().as_bytes());
    h.finalize().into()
}

pub fn encrypt(plain: &str) -> String {
    if plain.is_empty() || plain.starts_with(PREFIX) { return plain.to_string(); }
    let c = XChaCha20Poly1305::new((&key()).into());
    let mut nonce = [0u8; 24];
    let _ = getrandom::getrandom(&mut nonce);
    match c.encrypt(XNonce::from_slice(&nonce), plain.as_bytes()) {
        Ok(ct) => format!("{PREFIX}{}{}", hex::encode(nonce), hex::encode(ct)),
        Err(_) => String::new(),
    }
}

/// Decrypts; a string without the prefix is treated as a legacy (unencrypted) token and returned as-is.
pub fn decrypt(s: &str) -> Option<String> {
    let Some(body) = s.strip_prefix(PREFIX) else { return Some(s.to_string()) };
    if body.len() < 48 { return None; }
    let nonce = hex::decode(&body[..48]).ok()?;
    let ct = hex::decode(&body[48..]).ok()?;
    let c = XChaCha20Poly1305::new((&key()).into());
    let pt = c.decrypt(XNonce::from_slice(&nonce), ct.as_ref()).ok()?;
    String::from_utf8(pt).ok()
}

/// Joins a relative path onto `root`, rejecting `..`, absolute paths, drive letters and NUL bytes (zip-slip protection).
pub fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains('\0') { return None; }
    let rel = rel.replace('\\', "/");
    let mut out = root.to_path_buf();
    for comp in Path::new(&rel).components() {
        match comp {
            Component::Normal(c) => {
                let s = c.to_string_lossy();
                if s.contains(':') { return None; }
                out.push(c);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out == root { return None; }
    Some(out)
}

/// A safe file name (no path separators).
pub fn safe_file_name(name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." || n.contains(['/', '\\', '\0', ':']) || n.len() > 200 { return None; }
    Some(n.to_string())
}

/// Masks access/refresh tokens in log text before it is shown or written to disk.
pub fn redact(s: &str) -> String {
    let mut out = s.to_string();
    for flag in ["--accessToken", "--session", "--xuid", "--clientId", "--uuid"] {
        let mut from = 0;
        while let Some(i) = out[from..].find(flag) {
            let start = from + i + flag.len();
            let rest = &out[start..];
            let skip = rest.len() - rest.trim_start().len();
            let tok_start = start + skip;
            let tok_len = out[tok_start..].find(char::is_whitespace).unwrap_or(out[tok_start..].len());
            if tok_len > 0 && flag != "--uuid" { out.replace_range(tok_start..tok_start + tok_len, "***"); }
            from = tok_start + 3.min(out.len() - tok_start);
        }
    }
    // JWT (three base64url segments separated by dots)
    let mut res = String::with_capacity(out.len());
    for word in out.split_inclusive(char::is_whitespace) {
        let w = word.trim_end();
        let parts: Vec<&str> = w.split('.').collect();
        let jwt = parts.len() == 3 && w.len() > 60 && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '='));
        if jwt { res.push_str("***"); res.push_str(&word[w.len()..]); } else { res.push_str(word); }
    }
    res
}

/// Hosts allowed when NO hash accompanies the download (files with a hash are always verified by hash instead of by host).
pub const TRUSTED_HOSTS: &[&str] = &[
    "piston-data.mojang.com", "piston-meta.mojang.com", "launchermeta.mojang.com", "launcher.mojang.com",
    "libraries.minecraft.net", "resources.download.minecraft.net", "maven.fabricmc.net", "meta.fabricmc.net",
    "maven.quiltmc.org", "meta.quiltmc.org", "maven.minecraftforge.net", "files.minecraftforge.net",
    "maven.neoforged.net", "api.adoptium.net", "github.com", "objects.githubusercontent.com",
    "release-assets.githubusercontent.com", "cdn.modrinth.com", "api.modrinth.com", "repo1.maven.org",
    "api.minecraftservices.com", "sessionserver.mojang.com",
];

pub fn check_url(url: &str, need_trusted: bool) -> Result<(), String> {
    let u = url::Url::parse(url).map_err(|e| format!("Invalid URL: {e}"))?;
    let host = u.host_str().unwrap_or("").to_lowercase();
    let local = host == "localhost" || host == "127.0.0.1";
    if u.scheme() != "https" && !(local && u.scheme() == "http") {
        return Err(format!("Refusing to download over an unencrypted channel: {url}"));
    }
    if need_trusted && !local && !TRUSTED_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) {
        return Err(format!("Host {host} is not on the trusted list and the file has no hash"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn join_blocks_traversal() {
        let r = Path::new("/tmp/x");
        assert!(safe_join(r, "../etc/passwd").is_none());
        assert!(safe_join(r, "/etc/passwd").is_none());
        assert!(safe_join(r, "a/../../b").is_none());
        assert!(safe_join(r, "C:\\Windows\\a").is_none());
        assert_eq!(safe_join(r, "mods/a.jar").unwrap(), r.join("mods").join("a.jar"));
        assert_eq!(safe_join(r, "mods\\b.jar").unwrap(), r.join("mods").join("b.jar"));
    }
    #[test]
    fn redacts_tokens() {
        let s = "java --username Bob --accessToken abc123XYZ --version 1.21";
        let r = redact(s);
        assert!(!r.contains("abc123XYZ") && r.contains("--username Bob"), "{r}");
    }
    #[test]
    fn crypto_roundtrip() {
        std::env::set_var("ARCH_CONFIG_DIR", std::env::temp_dir().join("arch-test-cfg"));
        let e = encrypt("refresh-token-value");
        assert!(e.starts_with("enc1:") && !e.contains("refresh-token"));
        assert_eq!(decrypt(&e).as_deref(), Some("refresh-token-value"));
        assert_eq!(decrypt("plain-old").as_deref(), Some("plain-old"));
        let mut bad = e.clone(); bad.pop(); bad.push('0');
        assert!(decrypt(&bad).is_none() || decrypt(&bad).as_deref() != Some("refresh-token-value"));
    }
    #[test]
    fn url_rules() {
        assert!(check_url("http://example.com/a.jar", false).is_err());
        assert!(check_url("https://evil.example/a.jar", true).is_err());
        assert!(check_url("https://evil.example/a.jar", false).is_ok());
        assert!(check_url("https://cdn.modrinth.com/data/x/y.jar", true).is_ok());
    }
}
