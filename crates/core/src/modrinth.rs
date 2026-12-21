//! Modrinth: search, install mods/resource packs/shaders with dependencies (SHA-512 verified) and install .mrpack modpacks.
use crate::config::Instance;
use crate::net::{self, Hash};
use crate::util::{Ctx, Res};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Hit { pub slug: String, pub project_id: String, pub title: String, pub description: String, pub author: String, pub downloads: u64, pub icon_url: String, pub ptype: String }

impl Hit {
    /// The image to show in lists: the project icon, or the featured gallery picture when the project has no icon
    /// (common for shaders and resource packs).
    pub fn image(&self) -> &str { &self.icon_url }
}

/// (Modrinth project type, target folder)
pub fn folder_for(ptype: &str) -> &'static str {
    match ptype { "resourcepack" => "resourcepacks", "shader" => "shaderpacks", "datapack" => "datapacks", _ => "mods" }
}

fn get(path: &str) -> Res<Value> { net::get_json(&format!("{}{}", crate::endpoints::modrinth_url(), path)) }

pub fn search(query: &str, ptype: &str, mc: &str, loaders: &[&str], offset: u32, limit: u32) -> Res<(Vec<Hit>, u64)> {
    let mut facets: Vec<Value> = vec![json!([format!("project_type:{ptype}")])];
    if !mc.is_empty() { facets.push(json!([format!("versions:{mc}")])); }
    if (ptype == "mod" || ptype == "modpack") && !loaders.is_empty() { facets.push(Value::Array(vec![Value::Array(loaders.iter().map(|l| Value::String(format!("categories:{l}"))).collect())])[0].clone()); }
    let q = format!("/search?query={}&facets={}&limit={limit}&offset={offset}&index={}", net::url_encode(query), net::url_encode(&Value::Array(facets).to_string()), if query.is_empty() { "downloads" } else { "relevance" });
    let v = get(&q)?;
    let hits = v.get("hits").and_then(|h| h.as_array()).map(|a| a.iter().map(|h| {
        let s = |k: &str| h.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        Hit { slug: s("slug"), project_id: s("project_id"), title: s("title"), description: s("description"), author: s("author"), icon_url: if s("icon_url").is_empty() { s("featured_gallery") } else { s("icon_url") }, ptype: s("project_type"), downloads: h.get("downloads").and_then(|d| d.as_u64()).unwrap_or(0) }
    }).collect()).unwrap_or_default();
    Ok((hits, v.get("total_hits").and_then(|t| t.as_u64()).unwrap_or(0)))
}

pub fn project_versions(project: &str, mc: Option<&str>, loaders: &[&str]) -> Res<Vec<Value>> {
    let mut q = format!("/project/{}/version", net::url_encode(project));
    let mut sep = '?';
    if let Some(m) = mc.filter(|m| !m.is_empty()) { q += &format!("{sep}game_versions={}", net::url_encode(&json!([m]).to_string())); sep = '&'; }
    if !loaders.is_empty() { q += &format!("{sep}loaders={}", net::url_encode(&json!(loaders).to_string())); }
    Ok(get(&q)?.as_array().cloned().unwrap_or_default())
}

fn pick_version(vs: &[Value]) -> Option<&Value> {
    let ok = |v: &&Value| v.get("files").and_then(|f| f.as_array()).map_or(false, |f| !f.is_empty());
    vs.iter().filter(ok).find(|v| v.get("version_type").and_then(|t| t.as_str()) == Some("release")).or_else(|| vs.iter().find(ok))
}

fn primary_file(v: &Value) -> Option<&Value> {
    let files = v.get("files")?.as_array()?;
    files.iter().find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false)).or_else(|| files.first())
}

fn file_hash(f: &Value) -> Hash {
    let h = f.get("hashes");
    let g = |k: &str| h.and_then(|h| h.get(k)).and_then(|x| x.as_str()).unwrap_or("");
    if !g("sha512").is_empty() { Hash::sha512(g("sha512")) } else { Hash::sha1(g("sha1")) }
}

pub struct Installer<'a> { pub ctx: &'a Ctx, pub game_dir: PathBuf, pub mc: String, pub loaders: Vec<&'static str> }

impl<'a> Installer<'a> {
    fn db_path(&self) -> PathBuf { self.game_dir.join(".arch-installed.json") }
    fn load_db(&self) -> BTreeMap<String, Value> { std::fs::read_to_string(self.db_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    fn save_db(&self, db: &BTreeMap<String, Value>) { let _ = crate::util::write_atomic(&self.db_path(), serde_json::to_string_pretty(db).unwrap_or_default().as_bytes(), false); }

    /// Installs project `slug` (with required dependencies if `deps`) and returns the downloaded file names.
    pub fn install(&self, slug: &str, ptype: &str, deps: bool) -> Res<Vec<String>> {
        let mut done = vec![];
        let mut seen = HashSet::new();
        self.install_inner(slug, ptype, deps, 0, &mut seen, &mut done, None)?;
        Ok(done)
    }

    #[allow(clippy::too_many_arguments)]
    fn install_inner(&self, project: &str, ptype: &str, deps: bool, depth: u32, seen: &mut HashSet<String>, done: &mut Vec<String>, version: Option<Value>) -> Res<()> {
        if depth > 5 || !seen.insert(project.to_string()) { return Ok(()); }
        let ldr: Vec<&str> = if ptype == "mod" || ptype == "modpack" { self.loaders.clone() } else { vec![] };
        let ver = match version {
            Some(v) => v,
            None => { let vs = project_versions(project, Some(&self.mc), &ldr)?; pick_version(&vs).cloned().ok_or_else(|| format!("NoBuild: {project}"))? }
        };
        let pid = ver.get("project_id").and_then(|p| p.as_str()).unwrap_or(project).to_string();
        let mut db = self.load_db();
        let f = primary_file(&ver).ok_or("version has no files")?;
        let name = crate::secure::safe_file_name(f.get("filename").and_then(|n| n.as_str()).unwrap_or("")).ok_or("invalid file name")?;
        let folder = self.game_dir.join(folder_for(ptype));
        let dest = folder.join(&name);
        if let Some(old) = db.get(&pid).and_then(|o| o.get("file")).and_then(|x| x.as_str()) {
            if old != name { let _ = std::fs::remove_file(folder.join(old)); } // replace the older file of the same project
        }
        let url = f.get("url").and_then(|u| u.as_str()).ok_or("file has no url")?;
        self.ctx.info(format!("Downloading {name}"));
        net::download(self.ctx, url, &dest, &file_hash(f), |_| {})?;
        db.insert(pid.clone(), json!({"slug": project, "file": name, "version_id": ver.get("id"), "type": ptype}));
        self.save_db(&db);
        done.push(name);
        if deps {
            for d in ver.get("dependencies").and_then(|d| d.as_array()).cloned().unwrap_or_default() {
                if d.get("dependency_type").and_then(|t| t.as_str()) != Some("required") { continue; }
                let (dp, dv) = (d.get("project_id").and_then(|x| x.as_str()), d.get("version_id").and_then(|x| x.as_str()));
                let Some(dp) = dp.map(String::from).or_else(|| dv.and_then(|v| get(&format!("/version/{v}")).ok().and_then(|x| x.get("project_id").and_then(|p| p.as_str()).map(String::from)))) else { continue };
                let exact = dv.and_then(|v| get(&format!("/version/{v}")).ok());
                if let Err(e) = self.install_inner(&dp, "mod", true, depth + 1, seen, done, exact) { self.ctx.warn(format!("Dependency {dp}: {e}")); }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- modpack (.mrpack)
#[derive(Clone, Debug)]
pub struct PackInfo { pub name: String, pub dir: PathBuf, pub mc_version: String, pub loader: String, pub loader_version: String }

const PACK_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com", "objects.githubusercontent.com"];

fn pack_host_ok(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    let h = u.host_str().unwrap_or("");
    (u.scheme() == "https" && PACK_HOSTS.contains(&h)) || (u.scheme() == "http" && (h == "127.0.0.1" || h == "localhost"))
}

/// Installs a modpack from a .mrpack file into a new instance folder; the loader is not installed yet (call `loaders::install_with` afterwards).
pub fn install_mrpack(ctx: &Ctx, mrpack: &Path, instances_root: &Path) -> Res<PackInfo> {
    let f = std::fs::File::open(mrpack).map_err(|e| format!("{}: {e}", mrpack.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("mrpack: {e}"))?;
    let idx: Value = {
        let mut e = z.by_name("modrinth.index.json").map_err(|_| "Not a .mrpack file (modrinth.index.json is missing)")?;
        if e.size() > 20 * 1024 * 1024 { return Err("modrinth.index.json is too large".into()); }
        let mut s = String::new(); std::io::Read::read_to_string(&mut e, &mut s).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| format!("index: {e}"))?
    };
    if idx.get("game").and_then(|g| g.as_str()) != Some("minecraft") { return Err("The pack is not for Minecraft".into()); }
    let deps = idx.get("dependencies").and_then(|d| d.as_object()).ok_or("index has no dependencies")?;
    let mc = deps.get("minecraft").and_then(|m| m.as_str()).ok_or("pack has no Minecraft version")?.to_string();
    let (loader, lv) = ["fabric-loader", "quilt-loader", "neoforge", "forge"].iter().find_map(|k| deps.get(*k).and_then(|v| v.as_str()).map(|v| (match *k { "fabric-loader" => "fabric", "quilt-loader" => "quilt", o => o }.to_string(), v.to_string()))).unwrap_or(("vanilla".into(), String::new()));
    let name = idx.get("name").and_then(|n| n.as_str()).unwrap_or("Modpack").to_string();
    let base: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect::<String>().trim().to_string();
    let base = if base.is_empty() { "modpack".to_string() } else { base };
    let mut dir = instances_root.join(&base);
    let mut n = 2;
    while dir.exists() { dir = instances_root.join(format!("{base} ({n})")); n += 1; }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let files: Vec<Value> = idx.get("files").and_then(|f| f.as_array()).cloned().unwrap_or_default();
    struct Job { path: PathBuf, url: String, hash: Hash, size: u64 }
    let mut jobs = vec![];
    for fl in &files {
        if fl.get("env").and_then(|e| e.get("client")).and_then(|c| c.as_str()) == Some("unsupported") { continue; }
        let rel = fl.get("path").and_then(|p| p.as_str()).ok_or("file entry has no path")?;
        let path = crate::secure::safe_join(&dir, rel).ok_or_else(|| format!("Dangerous path in pack: {rel}"))?;
        let url = fl.get("downloads").and_then(|d| d.as_array()).and_then(|a| a.iter().filter_map(|u| u.as_str()).find(|u| pack_host_ok(u))).ok_or_else(|| format!("No allowed download source for {rel}"))?.to_string();
        let h = fl.get("hashes");
        let g = |k: &str| h.and_then(|h| h.get(k)).and_then(|x| x.as_str()).unwrap_or("");
        let hash = if !g("sha512").is_empty() { Hash::sha512(g("sha512")) } else if !g("sha1").is_empty() { Hash::sha1(g("sha1")) } else { return Err(format!("File {rel} has no hash")) };
        jobs.push(Job { path, url, hash, size: fl.get("fileSize").and_then(|s| s.as_u64()).unwrap_or(0) });
    }
    ctx.info(format!("Modpack {name}: {} files", jobs.len()));
    let total: u64 = jobs.iter().map(|j| j.size).sum::<u64>().max(1);
    let done = std::sync::atomic::AtomicU64::new(0);
    crate::mojang::run_parallel(ctx, &jobs, 6, |j| {
        net::download(ctx, &j.url, &j.path, &j.hash, |n| { let d = done.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n; ctx.progress(d, total); })
    })?;
    drop(z);
    for prefix in ["overrides/", "client-overrides/"] { crate::archive::extract_zip(mrpack, &dir, Some(prefix))?; }
    Ok(PackInfo { name, dir, mc_version: mc, loader, loader_version: lv })
}

/// Downloads the .mrpack of a Modrinth modpack version and installs it.
pub fn install_modpack_project(ctx: &Ctx, slug: &str, mc: &str, instances_root: &Path) -> Res<PackInfo> {
    let vs = project_versions(slug, if mc.is_empty() { None } else { Some(mc) }, &[])?;
    let v = pick_version(&vs).ok_or_else(|| format!("NoBuild: {slug}"))?;
    let f = primary_file(v).ok_or("modpack has no file")?;
    let url = f.get("url").and_then(|u| u.as_str()).ok_or("missing url")?;
    let tmp = crate::paths::cache_dir().join("downloads").join(crate::secure::safe_file_name(f.get("filename").and_then(|n| n.as_str()).unwrap_or("pack.mrpack")).ok_or("invalid file name")?);
    net::download(ctx, url, &tmp, &file_hash(f), |_| {})?;
    let r = install_mrpack(ctx, &tmp, instances_root);
    let _ = std::fs::remove_file(&tmp);
    r
}

pub fn instance_from_pack(p: &PackInfo) -> Instance {
    Instance { id: crate::config::new_account_id(), name: p.name.clone(), mc_version: p.mc_version.clone(), loader: p.loader.clone(), loader_version: p.loader_version.clone(), dir: p.dir.to_string_lossy().into_owned(), version_id: String::new(), source: "modrinth".into() }
}

/// Scans mods/resourcepacks/... folders to list their contents (used by the Files page).
pub fn scan_folder(dir: &Path, exts: &[&str]) -> Vec<(String, u64, std::time::SystemTime)> {
    let mut v: Vec<_> = std::fs::read_dir(dir).map(|rd| rd.flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        let md = e.metadata().ok()?;
        let ok = if md.is_dir() { exts.contains(&"/") } else { let l = n.to_lowercase(); exts.iter().any(|x| l.ends_with(x) || (l.ends_with(".disabled") && l[..l.len() - 9].ends_with(x))) };
        ok.then(|| (n, md.len(), md.modified().unwrap_or(std::time::UNIX_EPOCH)))
    }).collect()).unwrap_or_default();
    v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    v
}
