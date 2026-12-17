//! Safe zip / tar.gz extraction (blocks zip-slip, symlinks escaping the folder and decompression bombs).
use crate::secure::safe_join;
use crate::util::Res;
use std::io::{Read, Write};
use std::path::Path;

const MAX_ENTRY: u64 = 2 * 1024 * 1024 * 1024; // 2 GB per file
const MAX_TOTAL: u64 = 6 * 1024 * 1024 * 1024; // 6 GB per archive

pub fn extract_zip(archive: &Path, dest: &Path, strip_prefix: Option<&str>) -> Res<u64> {
    let f = std::fs::File::open(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("zip: {e}"))?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let raw = e.name().to_string();
        let name = match strip_prefix { Some(p) => match raw.strip_prefix(p) { Some(r) => r.to_string(), None => continue }, None => raw };
        if name.is_empty() { continue; }
        let Some(out) = safe_join(dest, name.trim_end_matches('/')) else { return Err(format!("Dangerous path in archive: {name}")) };
        if e.is_dir() || name.ends_with('/') { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; continue; }
        if e.size() > MAX_ENTRY { return Err(format!("File too large in archive: {name}")); }
        if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mut w = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let n = copy_limited(&mut e, &mut w, MAX_ENTRY)?;
        total += n;
        if total > MAX_TOTAL { return Err("Extracted archive exceeds the size limit".into()); }
        #[cfg(unix)]
        if let Some(mode) = e.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o755 | 0o600));
        }
    }
    Ok(total)
}

fn copy_limited(r: &mut impl Read, w: &mut impl Write, limit: u64) -> Res<u64> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut n = 0u64;
    loop {
        let k = r.read(&mut buf).map_err(|e| e.to_string())?;
        if k == 0 { break; }
        n += k as u64;
        if n > limit { return Err("Extracted file exceeds the limit".into()); }
        w.write_all(&buf[..k]).map_err(|e| e.to_string())?;
    }
    Ok(n)
}

/// Extracts tar.gz; links are skipped unless they are harmless relative symlinks, so nothing can escape the destination folder.
pub fn extract_tar_gz(archive: &Path, dest: &Path) -> Res<u64> {
    let f = std::fs::File::open(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut total = 0u64;
    for ent in ar.entries().map_err(|e| e.to_string())? {
        let mut ent = ent.map_err(|e| e.to_string())?;
        let ty = ent.header().entry_type();
        let path = ent.path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let Some(out) = safe_join(dest, path.trim_end_matches('/')) else { if path == "./" || path == "." { continue; } return Err(format!("Dangerous path in archive: {path}")) };
        if ty.is_dir() { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; continue; }
        if ty.is_symlink() || ty.is_hard_link() {
            // JDKs contain a few legitimate symlinks within the same folder; only relative targets inside the archive are allowed.
            if let Ok(Some(link)) = ent.link_name() {
                let l = link.to_string_lossy().into_owned();
                if !l.starts_with('/') && !l.contains("..") {
                    #[cfg(unix)]
                    {
                        if let Some(p) = out.parent() { let _ = std::fs::create_dir_all(p); }
                        let _ = std::os::unix::fs::symlink(&l, &out);
                    }
                }
            }
            continue;
        }
        if !ty.is_file() { continue; }
        if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mode = ent.header().mode().unwrap_or(0o644);
        let mut w = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        total += copy_limited(&mut ent, &mut w, MAX_ENTRY)?;
        if total > MAX_TOTAL { return Err("Extracted archive exceeds the size limit".into()); }
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o755 | 0o600)); }
        #[cfg(not(unix))]
        let _ = mode;
    }
    Ok(total)
}

pub fn extract_any(archive: &Path, dest: &Path) -> Res<u64> {
    let n = archive.to_string_lossy().to_lowercase();
    if n.ends_with(".zip") { extract_zip(archive, dest, None) } else { extract_tar_gz(archive, dest) }
}
