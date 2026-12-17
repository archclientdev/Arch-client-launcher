//! Finds installed Java, detects version and bitness, downloads portable Temurin (no root needed).
use crate::platform::{self, IS_LINUX, IS_MAC, IS_WINDOWS};
use crate::util::{Ctx, Res};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct JavaInfo { pub exe: PathBuf, pub major: u32, pub bits: u32 }

/// Minimum Java per Minecraft version (an estimate; for installed versions the javaVersion in the JSON is used).
/// <=1.16: 8 · 1.17–1.20.4: 17 · 1.20.5–1.x: 21 · 26.x and later: 25.
pub fn required_major(mc: &str) -> u32 {
    let v = mc.trim();
    // snapshot such as 24w14a
    let b = v.as_bytes();
    if b.len() >= 6 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2] == b'w' && b[3].is_ascii_digit() && b[4].is_ascii_digit() && b[5].is_ascii_alphabetic() {
        let (yy, ww): (u32, u32) = (v[0..2].parse().unwrap_or(0), v[3..5].parse().unwrap_or(0));
        return if (yy, ww) >= (25, 45) { 25 } else if (yy, ww) >= (24, 14) { 21 } else if (yy, ww) >= (21, 19) { 17 } else { 8 };
    }
    let nums: Vec<u32> = v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).take(3).filter_map(|s| s.parse().ok()).collect();
    if nums.is_empty() { return 21; }
    if nums[0] >= 26 { return 25; }
    if nums[0] != 1 { return 21; }
    let (minor, patch) = (nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
    if (minor, patch) >= (20, 5) { 21 } else if minor >= 17 { 17 } else { 8 }
}

/// MC <=1.16 (and old Forge) only runs well on Java 8; newer versions need >= the requirement.
pub fn acceptable(have: u32, need: u32) -> bool { if need <= 8 { have == 8 } else { have >= need } }

fn exe_name() -> &'static str { if IS_WINDOWS { "java.exe" } else { "java" } }

/// Reads "version" from the output of `java -version` / properties.
pub fn parse_major(version: &str) -> Option<u32> {
    let v = version.trim().trim_matches('"');
    let first: u32 = v.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    if first == 1 { v.split(|c: char| !c.is_ascii_digit()).nth(1)?.parse().ok() } else { Some(first) }
}

pub fn probe(exe: &Path) -> Option<JavaInfo> {
    let mut c = Command::new(exe);
    c.args(["-XshowSettings:properties", "-version"]).stdin(std::process::Stdio::null());
    platform::hide_window(&mut c);
    let out = c.output().ok()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    let prop = |k: &str| text.lines().find_map(|l| { let l = l.trim(); l.strip_prefix(k).and_then(|r| r.trim_start().strip_prefix('=')).map(|r| r.trim().to_string()) });
    let major = prop("java.version").and_then(|v| parse_major(&v)).or_else(|| {
        text.lines().find_map(|l| l.split("version \"").nth(1).and_then(|r| r.split('"').next()).and_then(parse_major))
    })?;
    let bits = prop("sun.arch.data.model").and_then(|b| b.parse().ok()).unwrap_or(64);
    Some(JavaInfo { exe: exe.to_path_buf(), major, bits })
}

fn find_java_in(dir: &Path, depth: u32) -> Option<PathBuf> {
    let direct = dir.join("bin").join(exe_name());
    if direct.is_file() { return Some(direct); }
    let mac = dir.join("Contents").join("Home").join("bin").join(exe_name());
    if mac.is_file() { return Some(mac); }
    if depth == 0 { return None; }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.into_iter().find_map(|s| find_java_in(&s, depth - 1))
}

pub fn bundled(major: u32) -> Option<PathBuf> { find_java_in(&crate::paths::java_dir().join(major.to_string()), 3) }

/// Java candidates in priority order: the copy installed by the launcher, the configured path, JAVA_HOME, PATH, system directories.
pub fn candidates(configured: &str, need: u32) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    if let Some(b) = bundled(need) { v.push(b); }
    let cfg = configured.trim();
    if !cfg.is_empty() && cfg != "java" { v.push(PathBuf::from(cfg)); }
    if std::env::var_os("ARCH_NO_SYSTEM_JAVA").is_some() { return v; } // used by tests: only the launcher's own Java
    if let Some(h) = std::env::var_os("JAVA_HOME") { let p = PathBuf::from(h).join("bin").join(exe_name()); if p.is_file() { v.push(p); } }
    if let Some(p) = platform::which("java") { v.push(p); }
    let mut roots: Vec<PathBuf> = vec![];
    if IS_LINUX { roots.extend(["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt/java", "/opt"].map(PathBuf::from)); roots.push(crate::paths::home().join(".sdkman/candidates/java")); }
    if IS_MAC { roots.extend(["/Library/Java/JavaVirtualMachines", "/opt/homebrew/opt", "/usr/local/opt"].map(PathBuf::from)); }
    if IS_WINDOWS {
        for k in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(p) = std::env::var_os(k) { let p = PathBuf::from(p); for d in ["Java", "Eclipse Adoptium", "Microsoft", "Zulu", "BellSoft", "AdoptOpenJDK"] { roots.push(p.join(d)); } }
        }
    }
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(&r) {
            let mut ds: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            ds.sort();
            for d in ds { if let Some(j) = find_java_in(&d, 1) { v.push(j); } }
        }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

pub fn find_any(configured: &str, need: u32) -> Option<JavaInfo> {
    for c in candidates(configured, need) {
        if let Some(i) = probe(&c) { if acceptable(i.major, need) { return Some(i); } }
    }
    None
}

/// On Windows use javaw.exe so no console window opens when the game runs.
pub fn game_exe(java: &Path) -> PathBuf {
    if IS_WINDOWS { let w = java.with_file_name("javaw.exe"); if w.is_file() { return w; } }
    java.to_path_buf()
}

// ---------------------------------------------------------------- Temurin download
fn adoptium_os() -> &'static str {
    if IS_WINDOWS { "windows" } else if IS_MAC { "mac" } else if platform::is_musl() { "alpine-linux" } else { "linux" }
}

pub struct Package { pub link: String, pub checksum: String, pub name: String, pub size: u64 }

pub fn adoptium_package(major: u32) -> Res<Package> {
    for image in ["jre", "jdk"] {
        let url = format!("{}/v3/assets/latest/{}/hotspot?architecture={}&image_type={}&os={}&vendor=eclipse",
            crate::endpoints::adoptium_url(), major, platform::adoptium_arch(), image, adoptium_os());
        let v = match crate::net::get_json(&url) { Ok(v) => v, Err(e) => { if image == "jdk" { return Err(e); } continue; } };
        if let Some(p) = v.as_array().and_then(|a| a.first()).and_then(|a| a.get("binary")).and_then(|b| b.get("package")) {
            let s = |k: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            if !s("link").is_empty() { return Ok(Package { link: s("link"), checksum: s("checksum"), name: s("name"), size: p.get("size").and_then(|x| x.as_u64()).unwrap_or(0) }); }
        }
    }
    Err(format!("No Java {major} build for {} {}", platform::os_label(), platform::arch_label()))
}

/// Downloads and extracts Java `major` into the launcher directory and returns the probed Java.
pub fn install_portable(ctx: &Ctx, major: u32) -> Res<JavaInfo> {
    let pkg = adoptium_package(major)?;
    let root = crate::paths::java_dir().join(major.to_string());
    let tmp = crate::paths::cache_dir().join("downloads").join(crate::secure::safe_file_name(&pkg.name).ok_or("invalid Java package name")?);
    ctx.info(format!("Downloading Java {major} ({})", crate::util::human_size(pkg.size)));
    let total = pkg.size.max(1);
    let done = std::sync::atomic::AtomicU64::new(0);
    crate::net::download(ctx, &pkg.link, &tmp, &crate::net::Hash::sha256(&pkg.checksum), |n| {
        let d = done.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n; ctx.progress(d, total);
    })?;
    ctx.info("Extracting Java…");
    let staging = root.with_extension("new");
    let _ = std::fs::remove_dir_all(&staging);
    crate::archive::extract_any(&tmp, &staging)?;
    let _ = std::fs::remove_file(&tmp);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::rename(&staging, &root).map_err(|e| e.to_string())?;
    let exe = find_java_in(&root, 3).ok_or("java not found after extraction")?;
    let info = probe(&exe).ok_or("The freshly installed Java does not run")?;
    ctx.ok(format!("Java {} is ready", info.major));
    Ok(info)
}

/// Finds a suitable Java, downloading one if none is found.
pub fn ensure(ctx: &Ctx, configured: &str, need: u32) -> Res<JavaInfo> {
    if let Some(j) = find_any(configured, need) { return Ok(j); }
    install_portable(ctx, need)
}

pub fn json_major(v: &Value) -> Option<u32> { crate::mojang::required_java_major(v) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_versions() {
        assert_eq!(required_major("1.8.9"), 8);
        assert_eq!(required_major("1.16.5"), 8);
        assert_eq!(required_major("1.17.1"), 17);
        assert_eq!(required_major("1.20.4"), 17);
        assert_eq!(required_major("1.20.5"), 21);
        assert_eq!(required_major("1.21.11"), 21);
        assert_eq!(required_major("26.1"), 25);
        assert_eq!(required_major("24w14a"), 21);
        assert_eq!(required_major("20w10a"), 8);
    }
    #[test]
    fn parse_versions() {
        assert_eq!(parse_major("1.8.0_392"), Some(8));
        assert_eq!(parse_major("21.0.2"), Some(21));
        assert_eq!(parse_major("17"), Some(17));
        assert!(acceptable(21, 17) && !acceptable(17, 21) && acceptable(8, 8) && !acceptable(17, 8));
    }
}
