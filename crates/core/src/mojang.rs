//! Installs Minecraft and builds the launch command from Mojang's version JSON (replaces minecraft-launcher-lib).
use crate::net::{self, Hash};
use crate::util::{Ctx, Res};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

pub fn os_name() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" }
}

pub fn os_arch_names() -> &'static [&'static str] {
    if cfg!(target_arch = "x86") { &["x86", "i386", "i686"] }
    else if cfg!(target_arch = "aarch64") { &["arm64", "aarch64"] }
    else { &["x86_64", "amd64", "x64"] }
}

#[derive(Clone, Default, Debug)]
pub struct Features { pub resolution: Option<(u32, u32)>, pub demo: bool }

impl Features {
    fn get(&self, name: &str) -> bool {
        match name { "has_custom_resolution" => self.resolution.is_some(), "is_demo_user" => self.demo, _ => false }
    }
}

fn rule_matches(rule: &Value, f: &Features) -> bool {
    if let Some(os) = rule.get("os") {
        if let Some(n) = os.get("name").and_then(|v| v.as_str()) { if n != os_name() { return false; } }
        if let Some(a) = os.get("arch").and_then(|v| v.as_str()) { if !os_arch_names().contains(&a) { return false; } }
        if let Some(v) = os.get("version").and_then(|v| v.as_str()) {
            // only "^10\\." (Windows 10/11) appears in Mojang data
            let lbl = crate::platform::windows_label();
            let want10 = v.starts_with("^10");
            if !(cfg!(windows) && want10 && (lbl == "Windows 10" || lbl == "Windows 11")) { return false; }
        }
    }
    if let Some(feat) = rule.get("features").and_then(|v| v.as_object()) {
        for (k, want) in feat { if f.get(k) != want.as_bool().unwrap_or(false) { return false; } }
    }
    true
}

pub fn rules_allow(rules: Option<&Value>, f: &Features) -> bool {
    let Some(arr) = rules.and_then(|r| r.as_array()) else { return true };
    if arr.is_empty() { return true; }
    let mut allowed = false;
    for r in arr {
        if rule_matches(r, f) { allowed = r.get("action").and_then(|a| a.as_str()) == Some("allow"); }
    }
    allowed
}

// ---------------------------------------------------------------- manifest
pub fn fetch_manifest() -> Res<Value> {
    net::cached_json("version_manifest", 3600, || net::get_json(&crate::endpoints::manifest_url()))
}

/// Version list by kind: "release" | "snapshot" (includes releases) | "all".
pub fn list_versions(kind: &str) -> Res<Vec<String>> {
    let m = fetch_manifest()?;
    let arr = m.get("versions").and_then(|v| v.as_array()).ok_or("invalid manifest")?;
    Ok(arr.iter().filter_map(|v| {
        let id = v.get("id")?.as_str()?;
        let t = v.get("type")?.as_str()?;
        let keep = match kind { "release" => t == "release", "snapshot" => t == "release" || t == "snapshot", _ => true };
        keep.then(|| id.to_string())
    }).collect())
}

fn manifest_entry(id: &str) -> Res<Value> {
    let m = fetch_manifest()?;
    m.get("versions").and_then(|v| v.as_array()).and_then(|a| a.iter().find(|v| v.get("id").and_then(|i| i.as_str()) == Some(id)).cloned())
        .ok_or_else(|| format!("VersionNotFound: {id}"))
}

pub fn version_json_path(mc: &Path, id: &str) -> PathBuf { mc.join("versions").join(id).join(format!("{id}.json")) }
pub fn client_jar_path(mc: &Path, id: &str) -> PathBuf { mc.join("versions").join(id).join(format!("{id}.jar")) }

pub fn read_json(p: &Path) -> Res<Value> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

/// Reads a version JSON and merges it with its parent (inheritsFrom), like the official launcher.
pub fn load_version(mc: &Path, id: &str) -> Res<Value> { load_version_depth(mc, id, 0) }

fn load_version_depth(mc: &Path, id: &str, depth: u32) -> Res<Value> {
    if depth > 6 { return Err("inheritsFrom is nested too deeply".into()); }
    let child = read_json(&version_json_path(mc, id))?;
    let Some(parent_id) = child.get("inheritsFrom").and_then(|v| v.as_str()).map(String::from) else { return Ok(child) };
    let parent = load_version_depth(mc, &parent_id, depth + 1)?;
    Ok(merge(parent, child, &parent_id))
}

fn merge(mut parent: Value, child: Value, parent_id: &str) -> Value {
    let root_jar = parent.get("jar").and_then(|v| v.as_str()).unwrap_or(parent.get("id").and_then(|v| v.as_str()).unwrap_or(parent_id)).to_string();
    let (Some(p), Some(c)) = (parent.as_object_mut(), child.as_object()) else { return child };
    for (k, v) in c {
        match (k.as_str(), v) {
            ("libraries", Value::Array(cl)) => {
                let mut libs = cl.clone();
                let names: HashSet<String> = cl.iter().filter_map(|l| lib_key(l)).collect();
                if let Some(Value::Array(pl)) = p.get("libraries") { libs.extend(pl.iter().filter(|l| lib_key(l).map_or(true, |k| !names.contains(&k))).cloned()); }
                p.insert(k.clone(), Value::Array(libs));
            }
            ("arguments", Value::Object(ca)) => {
                let mut merged = p.get("arguments").and_then(|a| a.as_object()).cloned().unwrap_or_default();
                for (ak, av) in ca {
                    let mut arr = merged.get(ak).and_then(|x| x.as_array()).cloned().unwrap_or_default();
                    if let Some(extra) = av.as_array() { arr.extend(extra.iter().cloned()); }
                    merged.insert(ak.clone(), Value::Array(arr));
                }
                p.insert(k.clone(), Value::Object(merged));
            }
            ("inheritsFrom", _) => {}
            _ => { p.insert(k.clone(), v.clone()); }
        }
    }
    p.insert("jar".into(), Value::String(c.get("jar").and_then(|j| j.as_str()).map(String::from).unwrap_or(root_jar)));
    parent
}

/// group:artifact[:classifier] — version is dropped so that the child's library replaces the parent's.
fn lib_key(l: &Value) -> Option<String> {
    let n = l.get("name")?.as_str()?;
    let p: Vec<&str> = n.split(':').collect();
    if p.len() < 3 { return None; }
    Some(if p.len() >= 4 { format!("{}:{}:{}", p[0], p[1], p[3]) } else { format!("{}:{}", p[0], p[1]) })
}

pub fn required_java_major(ver: &Value) -> Option<u32> {
    let m = ver.get("javaVersion")?.get("majorVersion")?.as_u64()? as u32;
    // Mojang asks for Java 16 for Minecraft 1.17.x, but Adoptium has no Java 16 builds any more: 17 is a drop-in replacement.
    Some(if m == 16 { 17 } else { m })
}

// ---------------------------------------------------------------- libraries
#[derive(Clone, Debug)]
pub struct LibFile {
    pub rel: String,
    pub url: String,
    pub hash: Hash,
    pub size: u64,
    pub native: bool,
    pub exclude: Vec<String>,
}

/// "group:artifact:version[:classifier][@ext]" → relative Maven path.
pub fn maven_rel(name: &str) -> Option<String> {
    let (coord, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let p: Vec<&str> = coord.split(':').collect();
    if p.len() < 3 { return None; }
    let cls = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!("{}/{}/{}/{}-{}{}.{}", p[0].replace('.', "/"), p[1], p[2], p[1], p[2], cls, ext))
}

fn native_classifier(l: &Value) -> Option<String> {
    let n = l.get("natives")?.get(os_name())?.as_str()?;
    let bits = if cfg!(target_pointer_width = "64") { "64" } else { "32" };
    Some(n.replace("${arch}", bits))
}

pub fn collect_libs(ver: &Value, f: &Features) -> Vec<LibFile> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    let Some(libs) = ver.get("libraries").and_then(|l| l.as_array()) else { return out };
    for l in libs {
        if !rules_allow(l.get("rules"), f) { continue; }
        let name = l.get("name").and_then(|n| n.as_str()).unwrap_or("");
        let dl = l.get("downloads");
        let exclude: Vec<String> = l.get("extract").and_then(|e| e.get("exclude")).and_then(|e| e.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let mut push = |lf: LibFile| { if seen.insert((lf.rel.clone(), lf.native)) { out.push(lf); } };
        if let Some(cls) = native_classifier(l) {
            if let Some(a) = dl.and_then(|d| d.get("classifiers")).and_then(|c| c.get(&cls)) {
                if let Some(lf) = lib_from_artifact(a, true, exclude.clone()) { push(lf); }
            } else if let Some(rel) = maven_rel(&format!("{name}:{cls}")) {
                let base = l.get("url").and_then(|u| u.as_str()).map(|u| u.trim_end_matches('/').to_string()).unwrap_or_else(crate::endpoints::libraries_url);
                push(LibFile { url: format!("{base}/{rel}"), rel, hash: Hash::None, size: 0, native: true, exclude: exclude.clone() });
            }
            // a library with "natives" may also have a main artifact (rare); it still goes on the classpath
            if let Some(a) = dl.and_then(|d| d.get("artifact")) { if let Some(lf) = lib_from_artifact(a, false, vec![]) { push(lf); } }
            continue;
        }
        if let Some(a) = dl.and_then(|d| d.get("artifact")) {
            if let Some(lf) = lib_from_artifact(a, false, vec![]) { push(lf); }
        } else if let Some(rel) = maven_rel(name) {
            let base = l.get("url").and_then(|u| u.as_str()).map(|u| u.trim_end_matches('/').to_string()).unwrap_or_else(crate::endpoints::libraries_url);
            let sha1 = l.get("sha1").and_then(|s| s.as_str()).unwrap_or("");
            let size = l.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            push(LibFile { url: format!("{base}/{rel}"), rel, hash: Hash::sha1(sha1), size, native: false, exclude: vec![] });
        }
    }
    out
}

fn lib_from_artifact(a: &Value, native: bool, exclude: Vec<String>) -> Option<LibFile> {
    let url = a.get("url")?.as_str()?.to_string();
    if url.is_empty() { return None; } // Forge: an artifact without a URL is produced by the installer
    let rel = a.get("path").and_then(|p| p.as_str()).map(String::from).or_else(|| url.split("/libraries/").nth(1).map(String::from))?;
    Some(LibFile { rel, url, hash: Hash::sha1(a.get("sha1").and_then(|s| s.as_str()).unwrap_or("")), size: a.get("size").and_then(|s| s.as_u64()).unwrap_or(0), native, exclude })
}

// ---------------------------------------------------------------- parallel helper
pub fn run_parallel<T: Sync>(ctx: &Ctx, items: &[T], threads: usize, f: impl Fn(&T) -> Res<()> + Sync) -> Res<()> {
    let idx = AtomicUsize::new(0);
    let err: Mutex<Option<String>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..threads.clamp(1, items.len().max(1)) {
            s.spawn(|| loop {
                if ctx.cancelled() || err.lock().map(|e| e.is_some()).unwrap_or(true) { break; }
                let i = idx.fetch_add(1, Ordering::SeqCst);
                if i >= items.len() { break; }
                if let Err(e) = f(&items[i]) { if let Ok(mut g) = err.lock() { g.get_or_insert(e); } }
            });
        }
    });
    if ctx.cancelled() { return Err("cancelled".into()); }
    match err.into_inner() { Ok(Some(e)) => Err(e), _ => Ok(()) }
}

fn fetch_file(ctx: &Ctx, url: &str, dest: &Path, hash: &Hash, done: &AtomicU64, total: u64) -> Res<()> {
    if dest.is_file() && (hash.is_none() || net::file_matches(dest, hash)) && std::fs::metadata(dest).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(());
    }
    net::download(ctx, url, dest, hash, |n| { let d = done.fetch_add(n, Ordering::Relaxed) + n; ctx.progress(d, total); })
}

// ---------------------------------------------------------------- install
/// Installs vanilla version `id` (downloading its version JSON from the manifest if missing) with libraries, assets and the client jar.
pub fn install_vanilla(ctx: &Ctx, mc: &Path, id: &str) -> Res<Value> {
    let jp = version_json_path(mc, id);
    let entry_hash = manifest_entry(id).ok();
    if !jp.is_file() || entry_hash.as_ref().and_then(|e| e.get("sha1")).and_then(|s| s.as_str()).map_or(false, |h| !net::file_matches(&jp, &Hash::sha1(h))) {
        let e = entry_hash.ok_or_else(|| format!("VersionNotFound: {id}"))?;
        let url = e.get("url").and_then(|u| u.as_str()).ok_or("manifest entry has no url")?;
        ctx.info(format!("Downloading version metadata for {id}"));
        net::download(ctx, url, &jp, &Hash::sha1(e.get("sha1").and_then(|s| s.as_str()).unwrap_or("")), |_| {})?;
    }
    install_files(ctx, mc, id, &Features::default())?;
    load_version(mc, id)
}

/// Downloads every file version `id` needs (its JSON may inherit from a parent): client jar, libraries, assets, log config.
pub fn install_files(ctx: &Ctx, mc: &Path, id: &str, f: &Features) -> Res<()> {
    let ver = load_version(mc, id)?;
    // 1) client jar
    let jar_id = ver.get("jar").and_then(|j| j.as_str()).unwrap_or(id).to_string();
    if let Some(cl) = ver.get("downloads").and_then(|d| d.get("client")) {
        let url = cl.get("url").and_then(|u| u.as_str()).ok_or("client download has no url")?;
        let dest = client_jar_path(mc, &jar_id);
        let done = AtomicU64::new(0);
        fetch_file(ctx, url, &dest, &Hash::sha1(cl.get("sha1").and_then(|s| s.as_str()).unwrap_or("")), &done, cl.get("size").and_then(|s| s.as_u64()).unwrap_or(0))?;
    }
    // An inheriting version uses its parent's jar: copy it to <id>.jar so the classpath and -DignoreList names match.
    if jar_id != id {
        let (src, dst) = (client_jar_path(mc, &jar_id), client_jar_path(mc, id));
        if src.is_file() && !dst.is_file() { if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); } let _ = std::fs::copy(&src, &dst); }
    }
    ctx.check_cancel()?;
    // 2) libraries
    let libs = collect_libs(&ver, f);
    let total: u64 = libs.iter().map(|l| l.size).sum::<u64>().max(1);
    let done = AtomicU64::new(0);
    let lib_root = mc.join("libraries");
    ctx.info(format!("Libraries: {} files", libs.len()));
    run_parallel(ctx, &libs, 8, |l| {
        let dest = crate::secure::safe_join(&lib_root, &l.rel).ok_or_else(|| format!("Unsafe library path: {}", l.rel))?;
        fetch_file(ctx, &l.url, &dest, &l.hash, &done, total)
    })?;
    // 3) logging config (the Log4Shell fix for 1.7–1.18 lives here)
    if let Some(lc) = ver.get("logging").and_then(|l| l.get("client")).and_then(|c| c.get("file")) {
        if let (Some(lid), Some(url)) = (lc.get("id").and_then(|v| v.as_str()), lc.get("url").and_then(|v| v.as_str())) {
            let name = crate::secure::safe_file_name(lid).ok_or("invalid log config id")?;
            fetch_file(ctx, url, &mc.join("assets").join("log_configs").join(name), &Hash::sha1(lc.get("sha1").and_then(|s| s.as_str()).unwrap_or("")), &AtomicU64::new(0), 0)?;
        }
    }
    // 4) assets
    install_assets(ctx, mc, &ver)
}

pub fn assets_index_id(ver: &Value) -> String {
    ver.get("assetIndex").and_then(|a| a.get("id")).and_then(|v| v.as_str()).or_else(|| ver.get("assets").and_then(|v| v.as_str())).unwrap_or("legacy").to_string()
}

fn install_assets(ctx: &Ctx, mc: &Path, ver: &Value) -> Res<()> {
    let Some(ai) = ver.get("assetIndex") else { return Ok(()) };
    let id = assets_index_id(ver);
    let sid = crate::secure::safe_file_name(&id).ok_or("invalid assets id")?;
    let idx_path = mc.join("assets").join("indexes").join(format!("{sid}.json"));
    let url = ai.get("url").and_then(|u| u.as_str()).ok_or("assetIndex has no url")?;
    net::download(ctx, url, &idx_path, &Hash::sha1(ai.get("sha1").and_then(|s| s.as_str()).unwrap_or("")), |_| {})?;
    let idx = read_json(&idx_path)?;
    let objs = idx.get("objects").and_then(|o| o.as_object()).ok_or("invalid assets index")?;
    struct Obj { name: String, hash: String, size: u64 }
    let mut seen = HashSet::new();
    let list: Vec<Obj> = objs.iter().filter_map(|(n, o)| {
        let h = o.get("hash")?.as_str()?.to_string();
        if h.len() != 40 || !h.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
        Some(Obj { name: n.clone(), hash: h, size: o.get("size").and_then(|s| s.as_u64()).unwrap_or(0) })
    }).collect();
    let need: Vec<&Obj> = list.iter().filter(|o| seen.insert(o.hash.clone())).collect();
    let total: u64 = need.iter().map(|o| o.size).sum::<u64>().max(1);
    let done = AtomicU64::new(0);
    let base = crate::endpoints::resources_url();
    ctx.info(format!("Assets: {} files", need.len()));
    run_parallel(ctx, &need, 12, |o| {
        let dest = mc.join("assets").join("objects").join(&o.hash[..2]).join(&o.hash);
        if dest.is_file() && std::fs::metadata(&dest).map(|m| m.len() == o.size).unwrap_or(false) { done.fetch_add(o.size, Ordering::Relaxed); return Ok(()); }
        fetch_file(ctx, &format!("{base}/{}/{}", &o.hash[..2], o.hash), &dest, &Hash::sha1(&o.hash), &done, total)
    })?;
    // legacy assets: virtual / map_to_resources
    let is_virtual = idx.get("virtual").and_then(|v| v.as_bool()).unwrap_or(false);
    let to_res = idx.get("map_to_resources").and_then(|v| v.as_bool()).unwrap_or(false);
    if is_virtual || to_res {
        for o in &list {
            let src = mc.join("assets").join("objects").join(&o.hash[..2]).join(&o.hash);
            for (flag, root) in [(is_virtual, mc.join("assets").join("virtual").join(&sid)), (to_res, mc.join("resources"))] {
                if !flag { continue; }
                if let Some(dst) = crate::secure::safe_join(&root, &o.name) {
                    if !dst.is_file() { if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); } let _ = std::fs::copy(&src, &dst); }
                }
            }
        }
    }
    Ok(())
}

/// Extracts natives (old versions ≤1.18) into a per-version directory and returns its path.
pub fn extract_natives(mc: &Path, ver: &Value, id: &str, f: &Features) -> Res<PathBuf> {
    let dir = mc.join("versions").join(id).join("natives");
    let libs: Vec<LibFile> = collect_libs(ver, f).into_iter().filter(|l| l.native).collect();
    if libs.is_empty() { return Ok(dir); }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for l in libs {
        let Some(jar) = crate::secure::safe_join(&mc.join("libraries"), &l.rel) else { continue };
        let file = std::fs::File::open(&jar).map_err(|e| format!("{}: {e}", jar.display()))?;
        let mut z = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", jar.display()))?;
        for i in 0..z.len() {
            let mut e = z.by_index(i).map_err(|e| e.to_string())?;
            let name = e.name().to_string();
            if e.is_dir() || l.exclude.iter().any(|x| name.starts_with(x.as_str())) { continue; }
            let Some(out) = crate::secure::safe_join(&dir, &name) else { continue };
            if let Some(p) = out.parent() { let _ = std::fs::create_dir_all(p); }
            let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut e, &mut w).map_err(|e| e.to_string())?;
        }
    }
    Ok(dir)
}

// ---------------------------------------------------------------- launch command
pub struct LaunchParams<'a> {
    pub mc_dir: &'a Path,
    pub game_dir: &'a Path,
    pub version_id: &'a str,
    pub username: &'a str,
    pub uuid: &'a str,
    pub access_token: &'a str,
    pub user_type: &'a str,
    pub xuid: &'a str,
    pub client_id: &'a str,
    pub jvm_extra: Vec<String>,
    pub features: Features,
    pub launcher_name: &'a str,
    pub launcher_version: &'a str,
}

pub struct LaunchCmd { pub args: Vec<String>, pub main_class: String, pub natives: PathBuf }

fn sub(s: &str, vars: &[(&str, String)]) -> String {
    let mut o = s.to_string();
    for (k, v) in vars { o = o.replace(&format!("${{{k}}}"), v); }
    o
}

fn flatten_args(v: Option<&Value>, f: &Features, vars: &[(&str, String)], out: &mut Vec<String>) {
    let Some(arr) = v.and_then(|a| a.as_array()) else { return };
    for a in arr {
        match a {
            Value::String(s) => out.push(sub(s, vars)),
            Value::Object(o) => {
                if !rules_allow(o.get("rules"), f) { continue; }
                match o.get("value") {
                    Some(Value::String(s)) => out.push(sub(s, vars)),
                    Some(Value::Array(xs)) => for x in xs { if let Some(s) = x.as_str() { out.push(sub(s, vars)); } },
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Builds every argument after `java` (JVM args, -cp, main class, game args).
pub fn build_launch(p: &LaunchParams) -> Res<LaunchCmd> {
    let ver = load_version(p.mc_dir, p.version_id)?;
    let f = &p.features;
    let libs = collect_libs(&ver, f);
    let lib_root = p.mc_dir.join("libraries");
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cp: Vec<String> = vec![];
    let mut seen = HashSet::new();
    for l in libs.iter().filter(|l| !l.native) {
        let path = crate::secure::safe_join(&lib_root, &l.rel).ok_or_else(|| format!("Unsafe library path: {}", l.rel))?;
        if path.is_file() && seen.insert(path.clone()) { cp.push(path.to_string_lossy().into_owned()); }
    }
    let jar_id = ver.get("jar").and_then(|j| j.as_str()).unwrap_or(p.version_id);
    let own = client_jar_path(p.mc_dir, p.version_id);
    let jar = if own.is_file() { own } else { client_jar_path(p.mc_dir, jar_id) };
    if jar.is_file() { cp.push(jar.to_string_lossy().into_owned()); }
    let classpath = cp.join(sep);
    let natives = extract_natives(p.mc_dir, &ver, p.version_id, f)?;
    let idx_id = assets_index_id(&ver);
    let assets_root = p.mc_dir.join("assets");
    let game_assets = assets_root.join("virtual").join(&idx_id);
    let log_cfg = ver.get("logging").and_then(|l| l.get("client")).and_then(|c| {
        let id = c.get("file")?.get("id")?.as_str()?;
        let arg = c.get("argument")?.as_str()?;
        let path = assets_root.join("log_configs").join(crate::secure::safe_file_name(id)?);
        path.is_file().then(|| arg.replace("${path}", &path.to_string_lossy()))
    });
    let (rw, rh) = p.features.resolution.map(|(w, h)| (w.to_string(), h.to_string())).unwrap_or_default();
    let vars: Vec<(&str, String)> = vec![
        ("auth_player_name", p.username.into()), ("version_name", p.version_id.into()),
        ("game_directory", p.game_dir.to_string_lossy().into()), ("assets_root", assets_root.to_string_lossy().into()),
        ("assets_index_name", idx_id.clone()), ("auth_uuid", p.uuid.into()), ("auth_access_token", p.access_token.into()),
        ("auth_session", format!("token:{}:{}", p.access_token, p.uuid)), ("clientid", p.client_id.into()), ("auth_xuid", p.xuid.into()),
        ("user_type", p.user_type.into()), ("version_type", ver.get("type").and_then(|t| t.as_str()).unwrap_or("release").into()),
        ("user_properties", "{}".into()), ("game_assets", game_assets.to_string_lossy().into()),
        ("resolution_width", rw), ("resolution_height", rh),
        ("natives_directory", natives.to_string_lossy().into()), ("launcher_name", p.launcher_name.into()),
        ("launcher_version", p.launcher_version.into()), ("classpath", classpath.clone()), ("classpath_separator", sep.into()),
        ("library_directory", lib_root.to_string_lossy().into()), ("primary_jar", jar.to_string_lossy().into()),
        ("primary_jar_name", jar.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
    ];
    let mut jvm: Vec<String> = vec![];
    let mut game: Vec<String> = vec![];
    let main = ver.get("mainClass").and_then(|m| m.as_str()).ok_or("version JSON has no mainClass")?.to_string();
    if let Some(a) = ver.get("arguments") {
        flatten_args(a.get("jvm"), f, &vars, &mut jvm);
        flatten_args(a.get("game"), f, &vars, &mut game);
    } else {
        // legacy format
        jvm.extend([format!("-Djava.library.path={}", natives.display()), format!("-Dminecraft.launcher.brand={}", p.launcher_name),
                    format!("-Dminecraft.launcher.version={}", p.launcher_version), "-cp".into(), classpath.clone()]);
        if let Some(s) = ver.get("minecraftArguments").and_then(|s| s.as_str()) {
            game.extend(s.split_whitespace().map(|a| sub(a, &vars)));
        }
    }
    if !jvm.iter().any(|a| a == "-cp" || a == "-classpath") { jvm.extend(["-cp".into(), classpath.clone()]); }
    if !jvm.iter().any(|a| a.starts_with("-Djava.library.path=")) && ver.get("arguments").is_some() { jvm.insert(0, format!("-Djava.library.path={}", natives.display())); }
    if let Some(l) = log_cfg { jvm.push(l); }
    if let Some((w, h)) = p.features.resolution { if !game.iter().any(|a| a == "--width") { game.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]); } }
    let mut args = p.jvm_extra.clone();
    args.extend(jvm);
    args.push(main.clone());
    args.extend(game);
    Ok(LaunchCmd { args, main_class: main, natives })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn java_16_maps_to_17() {
        // Minecraft 1.17.x asks for Java 16, which Adoptium no longer ships
        assert_eq!(required_java_major(&json!({"javaVersion": {"majorVersion": 16}})), Some(17));
        assert_eq!(required_java_major(&json!({"javaVersion": {"majorVersion": 21}})), Some(21));
        assert_eq!(required_java_major(&json!({})), None);
    }
}
