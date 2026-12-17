//! Installs Fabric / Quilt / Forge / NeoForge for a Minecraft version.
use crate::net::{self, Hash};
use crate::util::{Ctx, Res};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// (id, display name, icon name)
pub const LOADERS: &[(&str, &str, &str)] = &[
    ("vanilla", "Vanilla", "loader-vanilla"), ("fabric", "Fabric", "loader-fabric"), ("quilt", "Quilt", "loader-quilt"),
    ("forge", "Forge", "loader-forge"), ("neoforge", "NeoForge", "loader-neoforge"),
];

pub fn label(id: &str) -> &'static str { LOADERS.iter().find(|l| l.0 == id).map(|l| l.1).unwrap_or("Vanilla") }
pub fn icon(id: &str) -> &'static str { LOADERS.iter().find(|l| l.0 == id).map(|l| l.2).unwrap_or("loader-vanilla") }

/// Loaders Modrinth is queried with for each loader (Quilt runs Fabric mods).
pub fn modrinth_loaders(id: &str) -> Vec<&'static str> {
    match id { "fabric" => vec!["fabric"], "quilt" => vec!["quilt", "fabric"], "forge" => vec!["forge"], "neoforge" => vec!["neoforge"], _ => vec![] }
}

fn game_set(url: String, cache: &str) -> Res<BTreeSet<String>> {
    let v = net::cached_json(cache, 6 * 3600, || net::get_json(&url))?;
    Ok(v.as_array().map(|a| a.iter().filter_map(|x| x.get("version").and_then(|s| s.as_str()).map(String::from)).collect()).unwrap_or_default())
}

fn forge_promos() -> Res<Value> {
    net::cached_json("forge_promos", 6 * 3600, || net::get_json(&format!("{}/net/minecraftforge/forge/promotions_slim.json", crate::endpoints::forge_files_url())))
}

fn neoforge_versions() -> Res<Vec<String>> {
    let v = net::cached_json("neoforge_versions", 6 * 3600, || net::get_json(&format!("{}/api/maven/versions/releases/net/neoforged/neoforge", crate::endpoints::neoforge_maven_url())))?;
    Ok(v.get("versions").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())
}

/// "1.21.1" → "21.1." ; "1.21" → "21.0." ; "26.1.2" → "26.1."
fn neoforge_prefix(mc: &str) -> String {
    let parts: Vec<&str> = mc.split('.').collect();
    let (a, b) = if parts.first() == Some(&"1") { (parts.get(1).copied().unwrap_or("0"), parts.get(2).copied().unwrap_or("0")) } else { (parts.first().copied().unwrap_or("0"), parts.get(1).copied().unwrap_or("0")) };
    format!("{a}.{b}.")
}

fn pick_neoforge(mc: &str) -> Res<String> {
    let pre = neoforge_prefix(mc);
    let all = neoforge_versions()?;
    let key = |v: &str| -> Vec<u64> { v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect() };
    let mut m: Vec<&String> = all.iter().filter(|v| v.starts_with(&pre)).collect();
    if m.is_empty() { return Err(format!("UnsupportedVersion: NeoForge {mc}")); }
    let stable: Vec<&String> = m.iter().copied().filter(|v| !v.contains("beta") && !v.contains("alpha")).collect();
    if !stable.is_empty() { m = stable; }
    m.sort_by(|a, b| key(a).cmp(&key(b)));
    Ok(m.last().unwrap().to_string())
}

/// Some(true/false) when it is known whether the loader supports this version; None when it cannot be looked up (offline).
pub fn supports(loader: &str, mc: &str) -> Option<bool> {
    match loader {
        "vanilla" => Some(true),
        "fabric" => game_set(format!("{}/v2/versions/game", crate::endpoints::fabric_meta_url()), "fabric_game").ok().map(|s| s.contains(mc)),
        "quilt" => game_set(format!("{}/v3/versions/game", crate::endpoints::quilt_meta_url()), "quilt_game").ok().map(|s| s.contains(mc)),
        "forge" => forge_promos().ok().map(|p| p.get("promos").and_then(|x| x.as_object()).map_or(false, |o| o.contains_key(&format!("{mc}-latest")) || o.contains_key(&format!("{mc}-recommended")))),
        "neoforge" => neoforge_versions().ok().map(|a| { let pre = neoforge_prefix(mc); mc != "1.20.1" && a.iter().any(|v| v.starts_with(&pre)) }),
        _ => Some(false),
    }
}

/// Selectable versions for a loader (newest first), filtered by release/snapshot/all.
pub fn list_versions(loader: &str, kind: &str) -> Res<Vec<String>> {
    let all = crate::mojang::list_versions(kind)?;
    if loader == "vanilla" { return Ok(all); }
    let keep: Option<Box<dyn Fn(&str) -> bool>> = match loader {
        "fabric" => game_set(format!("{}/v2/versions/game", crate::endpoints::fabric_meta_url()), "fabric_game").ok().map(|s| Box::new(move |v: &str| s.contains(v)) as Box<dyn Fn(&str) -> bool>),
        "quilt" => game_set(format!("{}/v3/versions/game", crate::endpoints::quilt_meta_url()), "quilt_game").ok().map(|s| Box::new(move |v: &str| s.contains(v)) as Box<dyn Fn(&str) -> bool>),
        "forge" => forge_promos().ok().map(|p| {
            let keys: BTreeSet<String> = p.get("promos").and_then(|x| x.as_object()).map(|o| o.keys().filter_map(|k| k.rsplit_once('-').map(|(m, _)| m.to_string())).collect()).unwrap_or_default();
            Box::new(move |v: &str| keys.contains(v)) as Box<dyn Fn(&str) -> bool>
        }),
        "neoforge" => neoforge_versions().ok().map(|vs| {
            let pres: BTreeSet<String> = vs.iter().filter_map(|v| { let p: Vec<&str> = v.split('.').collect(); (p.len() >= 2).then(|| format!("{}.{}.", p[0], p[1])) }).collect();
            Box::new(move |v: &str| v != "1.20.1" && pres.contains(&neoforge_prefix(v))) as Box<dyn Fn(&str) -> bool>
        }),
        _ => None,
    };
    Ok(match keep { Some(k) => all.into_iter().filter(|v| k(v)).collect(), None => all })
}

/// Finds the installed version id (versions/<id>/<id>.json) matching loader + Minecraft version.
pub fn find_installed(mc_dir: &Path, loader: &str, mc: &str) -> Option<String> {
    let has = |id: &str| crate::mojang::version_json_path(mc_dir, id).is_file();
    if loader == "vanilla" { return has(mc).then(|| mc.to_string()); }
    let mut best: Option<(std::time::SystemTime, String)> = None;
    for e in std::fs::read_dir(mc_dir.join("versions")).ok()?.flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        if !has(&id) { continue; }
        let l = id.to_lowercase();
        let ok = match loader {
            "fabric" => l.starts_with("fabric-loader-") && l.ends_with(&format!("-{mc}")),
            "quilt" => l.starts_with("quilt-loader-") && l.ends_with(&format!("-{mc}")),
            "neoforge" => l.contains("neoforge") && inherits(mc_dir, &id).as_deref() == Some(mc),
            "forge" => l.contains("forge") && !l.contains("neoforge") && (inherits(mc_dir, &id).as_deref() == Some(mc) || l.starts_with(&format!("{mc}-forge"))),
            _ => false,
        };
        if ok {
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map_or(true, |(bt, _)| t > *bt) { best = Some((t, id)); }
        }
    }
    best.map(|b| b.1)
}

fn inherits(mc_dir: &Path, id: &str) -> Option<String> {
    crate::mojang::read_json(&crate::mojang::version_json_path(mc_dir, id)).ok()?.get("inheritsFrom")?.as_str().map(String::from)
}

/// Installs a loader and returns the version id to launch. `java` is needed by modern Forge/NeoForge installers.
pub fn install(ctx: &Ctx, mc_dir: &Path, loader: &str, mc: &str, java: Option<&Path>) -> Res<String> {
    install_with(ctx, mc_dir, loader, mc, None, java)
}

/// Like `install` but pins the loader version (used by modpacks, e.g. fabric-loader 0.15.7).
pub fn install_with(ctx: &Ctx, mc_dir: &Path, loader: &str, mc: &str, loader_version: Option<&str>, java: Option<&Path>) -> Res<String> {
    std::fs::create_dir_all(mc_dir).map_err(|e| e.to_string())?;
    ensure_launcher_profiles(mc_dir);
    if supports(loader, mc) == Some(false) { return Err(format!("UnsupportedVersion: {} {mc}", label(loader))); }
    crate::mojang::install_vanilla(ctx, mc_dir, mc)?;
    match loader {
        "vanilla" => Ok(mc.to_string()),
        "fabric" => install_meta(ctx, mc_dir, mc, &crate::endpoints::fabric_meta_url(), "v2", loader_version),
        "quilt" => install_meta(ctx, mc_dir, mc, &crate::endpoints::quilt_meta_url(), "v3", loader_version),
        "forge" => install_forge(ctx, mc_dir, mc, loader_version, java),
        "neoforge" => install_neoforge(ctx, mc_dir, mc, loader_version, java),
        o => Err(format!("Unsupported loader: {o}")),
    }
}

fn ensure_launcher_profiles(mc_dir: &Path) {
    let p = mc_dir.join("launcher_profiles.json");
    if !p.is_file() { let _ = std::fs::write(&p, r#"{"profiles":{},"settings":{},"version":3}"#); }
}

fn install_meta(ctx: &Ctx, mc_dir: &Path, mc: &str, base: &str, api: &str, want: Option<&str>) -> Res<String> {
    let name = if api == "v2" { "Fabric" } else { "Quilt" };
    let list = net::get_json(&format!("{base}/{api}/versions/loader/{mc}")).map_err(|e| if e.contains("404") { format!("UnsupportedVersion: {name} {mc}") } else { e })?;
    let arr = list.as_array().ok_or("invalid loader list")?;
    let pick = arr.iter().find(|x| x.get("loader").and_then(|l| l.get("stable")).and_then(|s| s.as_bool()).unwrap_or(true)).or_else(|| arr.first()).ok_or_else(|| format!("UnsupportedVersion: {name} {mc}"))?;
    let lv = want.or_else(|| pick.get("loader").and_then(|l| l.get("version")).and_then(|v| v.as_str())).ok_or("missing loader version")?;
    ctx.info(format!("{name} loader {lv} cho Minecraft {mc}"));
    let prof = net::get_text(&format!("{base}/{api}/versions/loader/{mc}/{lv}/profile/json"))?;
    let v: Value = serde_json::from_str(&prof).map_err(|e| e.to_string())?;
    let id = v.get("id").and_then(|i| i.as_str()).ok_or("profile has no id")?.to_string();
    let sid = crate::secure::safe_file_name(&id).ok_or("invalid profile id")?;
    let p = crate::mojang::version_json_path(mc_dir, &sid);
    crate::util::write_atomic(&p, prof.as_bytes(), false)?;
    crate::mojang::install_files(ctx, mc_dir, &sid, &crate::mojang::Features::default())?;
    Ok(sid)
}

fn sidecar_sha1(url: &str) -> Hash {
    match net::get_text(&format!("{url}.sha1")) { Ok(t) => Hash::sha1(t.split_whitespace().next().unwrap_or("")), Err(_) => Hash::None }
}

fn install_forge(ctx: &Ctx, mc_dir: &Path, mc: &str, want: Option<&str>, java: Option<&Path>) -> Res<String> {
    let ver = match want {
        Some(v) => v.to_string(),
        None => {
            let promos = forge_promos()?;
            let p = promos.get("promos").and_then(|x| x.as_object()).ok_or("invalid promotions data")?;
            p.get(&format!("{mc}-recommended")).or_else(|| p.get(&format!("{mc}-latest"))).and_then(|v| v.as_str()).ok_or_else(|| format!("UnsupportedVersion: Forge {mc}"))?.to_string()
        }
    };
    let base = crate::endpoints::forge_maven_url();
    let mut last = String::new();
    for full in [format!("{mc}-{ver}"), format!("{mc}-{ver}-{mc}")] {
        let url = format!("{base}/net/minecraftforge/forge/{full}/forge-{full}-installer.jar");
        let jar = crate::paths::cache_dir().join("installers").join(format!("forge-{full}-installer.jar"));
        match net::download(ctx, &url, &jar, &sidecar_sha1(&url), |_| {}) { Ok(()) => return run_installer(ctx, mc_dir, &jar, java, "forge"), Err(e) => last = e }
    }
    Err(last)
}

fn install_neoforge(ctx: &Ctx, mc_dir: &Path, mc: &str, want: Option<&str>, java: Option<&Path>) -> Res<String> {
    let ver = match want { Some(v) => v.to_string(), None => pick_neoforge(mc)? };
    let url = format!("{}/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar", crate::endpoints::neoforge_maven_url());
    let jar = crate::paths::cache_dir().join("installers").join(format!("neoforge-{ver}-installer.jar"));
    net::download(ctx, &url, &jar, &sidecar_sha1(&url), |_| {})?;
    run_installer(ctx, mc_dir, &jar, java, "neoforge")
}

fn versions_dirs(mc_dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(mc_dir.join("versions")).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Forge ≤1.12 ships its version JSON + universal jar inside the installer: install directly, no Java needed.
fn install_legacy_forge(ctx: &Ctx, mc_dir: &Path, installer: &Path) -> Res<Option<String>> {
    let f = std::fs::File::open(installer).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let prof: Value = match z.by_name("install_profile.json") { Ok(mut e) => { let mut s = String::new(); std::io::Read::read_to_string(&mut e, &mut s).map_err(|e| e.to_string())?; serde_json::from_str(&s).map_err(|e| e.to_string())? } Err(_) => return Ok(None) };
    let Some(vi) = prof.get("versionInfo") else { return Ok(None) };
    let id = vi.get("id").and_then(|i| i.as_str()).ok_or("versionInfo has no id")?;
    let sid = crate::secure::safe_file_name(id).ok_or("invalid id")?;
    crate::util::write_atomic(&crate::mojang::version_json_path(mc_dir, &sid), vi.to_string().as_bytes(), false)?;
    let inst = prof.get("install").ok_or("missing install section")?;
    let (path, file) = (inst.get("path").and_then(|p| p.as_str()).unwrap_or(""), inst.get("filePath").and_then(|p| p.as_str()).unwrap_or(""));
    if let (Some(rel), false) = (crate::mojang::maven_rel(path), file.is_empty()) {
        let dest = crate::secure::safe_join(&mc_dir.join("libraries"), &rel).ok_or("unsafe library path")?;
        if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mut src = z.by_name(file).map_err(|e| format!("{file}: {e}"))?;
        let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
        std::io::copy(&mut src, &mut out).map_err(|e| e.to_string())?;
    }
    ctx.info("Legacy Forge installed directly");
    crate::mojang::install_files(ctx, mc_dir, &sid, &crate::mojang::Features::default())?;
    Ok(Some(sid))
}

fn run_installer(ctx: &Ctx, mc_dir: &Path, installer: &Path, java: Option<&Path>, loader: &str) -> Res<String> {
    if let Some(id) = install_legacy_forge(ctx, mc_dir, installer)? { return Ok(id); }
    let java = java.ok_or("Java is required to run the installer")?;
    let before = versions_dirs(mc_dir);
    ctx.info(format!("Running the {} installer (this can take a few minutes)…", label(loader)));
    let mut c = Command::new(java);
    c.arg("-jar").arg(installer).arg("--installClient").arg(mc_dir).current_dir(mc_dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::platform::hide_window(&mut c);
    let mut child = c.spawn().map_err(|e| format!("could not start Java: {e}"))?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    for s in [out.map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), err.map(|o| Box::new(o) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let tx = tx.clone();
        std::thread::spawn(move || { for l in std::io::BufRead::lines(std::io::BufReader::new(s)).flatten() { let _ = tx.send(l); } });
    }
    drop(tx);
    let started = std::time::Instant::now();
    let mut tail: Vec<String> = vec![];
    loop {
        while let Ok(l) = rx.try_recv() { ctx.dim(format!("  {l}")); tail.push(l); if tail.len() > 12 { tail.remove(0); } }
        if ctx.cancelled() { let _ = child.kill(); return Err("cancelled".into()); }
        match child.try_wait() {
            Ok(Some(st)) => {
                while let Ok(l) = rx.try_recv() { ctx.dim(format!("  {l}")); tail.push(l); if tail.len() > 12 { tail.remove(0); } }
                if !st.success() { return Err(format!("Installer exited with code {:?}: {}", st.code(), tail.join(" | "))); }
                break;
            }
            Ok(None) => {}
            Err(e) => return Err(e.to_string()),
        }
        if started.elapsed().as_secs() > 1200 { let _ = child.kill(); return Err("Installer ran for too long".into()); }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let after = versions_dirs(mc_dir);
    let new: Vec<&String> = after.difference(&before).collect();
    let id = new.iter().find(|n| n.to_lowercase().contains(loader)).map(|s| s.to_string())
        .or_else(|| find_installed(mc_dir, loader, &mc_of(mc_dir, &new)))
        .ok_or("Could not find the new version in the versions folder")?;
    crate::mojang::install_files(ctx, mc_dir, &id, &crate::mojang::Features::default())?;
    Ok(id)
}

fn mc_of(mc_dir: &Path, new: &[&String]) -> String {
    new.iter().find_map(|n| inherits(mc_dir, n)).unwrap_or_default()
}

pub fn java_for_installed(mc_dir: &Path, id: &str) -> Option<u32> {
    crate::mojang::load_version(mc_dir, id).ok().and_then(|v| crate::mojang::required_java_major(&v))
}

pub fn _unused(_: PathBuf) {}
