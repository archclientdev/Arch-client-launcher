//! HTTP: JSON fetching, hash-verified downloads, retries and an offline cache.
use crate::util::{now_secs, Ctx, Res};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

pub fn user_agent() -> String {
    format!("ArchClient/{} ({}; {})", crate::paths::APP_VERSION, std::env::consts::OS, crate::platform::arch_label())
}

pub fn agent() -> &'static ureq::Agent {
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .user_agent(&user_agent())
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(40))
            .timeout_write(Duration::from_secs(40))
            .redirects(5)
            .build()
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hash { None, Sha1(String), Sha256(String), Sha512(String) }

impl Hash {
    pub fn sha1(s: &str) -> Hash { if s.is_empty() { Hash::None } else { Hash::Sha1(s.to_lowercase()) } }
    pub fn sha512(s: &str) -> Hash { if s.is_empty() { Hash::None } else { Hash::Sha512(s.to_lowercase()) } }
    pub fn sha256(s: &str) -> Hash { if s.is_empty() { Hash::None } else { Hash::Sha256(s.to_lowercase()) } }
    pub fn is_none(&self) -> bool { matches!(self, Hash::None) }
}

enum Hasher { None, S1(Sha1), S256(Sha256), S512(Sha512) }
impl Hasher {
    fn new(h: &Hash) -> Self {
        match h { Hash::None => Hasher::None, Hash::Sha1(_) => Hasher::S1(Sha1::new()), Hash::Sha256(_) => Hasher::S256(Sha256::new()), Hash::Sha512(_) => Hasher::S512(Sha512::new()) }
    }
    fn update(&mut self, b: &[u8]) {
        match self { Hasher::None => {}, Hasher::S1(h) => h.update(b), Hasher::S256(h) => h.update(b), Hasher::S512(h) => h.update(b) }
    }
    fn hex(self) -> String {
        match self { Hasher::None => String::new(), Hasher::S1(h) => hex::encode(h.finalize()), Hasher::S256(h) => hex::encode(h.finalize()), Hasher::S512(h) => hex::encode(h.finalize()) }
    }
}

fn expected(h: &Hash) -> &str {
    match h { Hash::None => "", Hash::Sha1(s) | Hash::Sha256(s) | Hash::Sha512(s) => s }
}

pub fn file_matches(path: &Path, want: &Hash) -> bool {
    if want.is_none() { return path.is_file(); }
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut hs = Hasher::new(want);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match f.read(&mut buf) { Ok(0) => break, Ok(n) => hs.update(&buf[..n]), Err(_) => return false }
    }
    hs.hex() == expected(want)
}

fn err_text(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(c, _) => format!("HTTP {c}"),
        ureq::Error::Transport(t) => t.to_string(),
    }
}

pub fn is_network_error(msg: &str) -> bool {
    let m = msg.to_lowercase();
    ["dns", "connect", "timed out", "network", "resolve", "tls", "connection", "unreachable"].iter().any(|k| m.contains(k))
}

pub fn get_text(url: &str) -> Res<String> {
    crate::secure::check_url(url, false)?;
    let mut last = String::new();
    for i in 0..3 {
        match agent().get(url).call() {
            Ok(r) => return r.into_string().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(c, _)) if (400..500).contains(&c) && c != 429 => return Err(format!("HTTP {c}")),
            Err(e) => last = err_text(e),
        }
        std::thread::sleep(Duration::from_millis(400 * (i + 1)));
    }
    Err(last)
}

pub fn get_json(url: &str) -> Res<serde_json::Value> {
    let t = get_text(url)?;
    serde_json::from_str(&t).map_err(|e| format!("JSON: {e}"))
}

pub fn get_json_bearer(url: &str, bearer: &str) -> Res<serde_json::Value> {
    crate::secure::check_url(url, false)?;
    match agent().get(url).set("Authorization", &format!("Bearer {bearer}")).call() {
        Ok(r) => serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string()),
        Err(ureq::Error::Status(c, _)) => Err(format!("HTTP {c}")),
        Err(e) => Err(err_text(e)),
    }
}

pub fn post_json(url: &str, body: &serde_json::Value, bearer: Option<&str>) -> Res<serde_json::Value> {
    crate::secure::check_url(url, false)?;
    let mut rq = agent().post(url).set("Accept", "application/json");
    if let Some(b) = bearer { rq = rq.set("Authorization", &format!("Bearer {b}")); }
    match rq.send_string(&body.to_string()) {
        Ok(r) => serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string()),
        Err(ureq::Error::Status(c, r)) => Err(format!("HTTP {c}: {}", r.into_string().unwrap_or_default().chars().take(300).collect::<String>())),
        Err(e) => Err(err_text(e)),
    }
}

pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Res<serde_json::Value> {
    crate::secure::check_url(url, false)?;
    match agent().post(url).set("Accept", "application/json").send_form(fields) {
        Ok(r) => serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string()),
        Err(ureq::Error::Status(c, r)) => Err(format!("HTTP {c}: {}", r.into_string().unwrap_or_default().chars().take(400).collect::<String>())),
        Err(e) => Err(err_text(e)),
    }
}

pub fn get_bytes(url: &str, limit: usize) -> Res<Vec<u8>> {
    crate::secure::check_url(url, false)?;
    let r = agent().get(url).call().map_err(err_text)?;
    let mut buf = Vec::new();
    r.into_reader().take(limit as u64).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// JSON with a disk cache: a fresh copy is used directly; on network errors the stale copy is used (works offline).
pub fn cached_json(name: &str, ttl_secs: u64, fetch: impl FnOnce() -> Res<serde_json::Value>) -> Res<serde_json::Value> {
    let path = crate::paths::cache_dir().join("json").join(format!("{name}.json"));
    let age = std::fs::metadata(&path).and_then(|m| m.modified()).ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok()).map(|d| d.as_secs());
    let read = || std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    if let Some(a) = age { if a < ttl_secs { if let Some(v) = read() { return Ok(v); } } }
    match fetch() {
        Ok(v) => { let _ = crate::util::write_atomic(&path, v.to_string().as_bytes(), false); Ok(v) }
        Err(e) => read().ok_or(e),
    }
}

/// Downloads a file to `dest`: writes to .part, verifies the hash, then renames. Skipped if it already exists with the right hash. Retries 3 times.
pub fn download(ctx: &Ctx, url: &str, dest: &Path, want: &Hash, mut on_bytes: impl FnMut(u64)) -> Res<()> {
    crate::secure::check_url(url, want.is_none())?;
    if !want.is_none() && file_matches(dest, want) { return Ok(()); }
    if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let part = dest.with_extension(format!("{}part", dest.extension().and_then(|e| e.to_str()).map(|e| format!("{e}.")).unwrap_or_default()));
    let mut last = String::new();
    for attempt in 0..3 {
        ctx.check_cancel()?;
        let r = match agent().get(url).call() {
            Ok(r) => r,
            Err(e) => { last = err_text(e); if last.starts_with("HTTP 4") && last != "HTTP 429" { break; } std::thread::sleep(Duration::from_millis(600 * (attempt + 1))); continue; }
        };
        let mut rd = r.into_reader();
        let mut f = std::fs::File::create(&part).map_err(|e| format!("{}: {e}", part.display()))?;
        let mut hs = Hasher::new(want);
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        let res: Result<(), String> = loop {
            if ctx.cancelled() { break Err("cancelled".into()); }
            match rd.read(&mut buf) {
                Ok(0) => break Ok(()),
                Ok(n) => { hs.update(&buf[..n]); if let Err(e) = f.write_all(&buf[..n]) { break Err(e.to_string()); } total += n as u64; on_bytes(n as u64); }
                Err(e) => break Err(e.to_string()),
            }
        };
        drop(f);
        match res {
            Ok(()) => {
                if !want.is_none() {
                    let got = hs.hex();
                    if got != expected(want) {
                        let _ = std::fs::remove_file(&part);
                        last = format!("Hash mismatch for {}: expected {}…, got {}…", dest.file_name().and_then(|n| n.to_str()).unwrap_or("?"), &expected(want)[..8.min(expected(want).len())], &got[..8.min(got.len())]);
                        continue;
                    }
                } else if total == 0 { last = "Empty file".into(); continue; }
                let _ = std::fs::remove_file(dest);
                std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
                return Ok(());
            }
            Err(e) => { let _ = std::fs::remove_file(&part); if e == "cancelled" { return Err(e); } last = e; }
        }
    }
    Err(format!("{}: {}", url, last))
}

/// Stable hex key for a URL (used for on-disk caches).
pub fn url_hash(url: &str) -> String { hex::encode(Sha1::digest(url.as_bytes())) }

pub fn url_encode(s: &str) -> String {
    let mut o = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char), _ => o.push_str(&format!("%{:02X}", b)) }
    }
    o
}

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() + 0 && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { o.push(v); i += 3; continue; }
                o.push(b'%'); i += 1;
            }
            b'+' => { o.push(b' '); i += 1; }
            c => { o.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn unix_now() -> u64 { now_secs() }
