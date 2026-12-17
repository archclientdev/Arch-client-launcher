//! Menu/Desktop shortcuts per OS: Linux (.desktop), Windows (.lnk); macOS needs none because it ships an .app bundle.
use crate::paths;
use crate::platform::{self, IS_LINUX, IS_WINDOWS};
use std::path::PathBuf;

const ICON_PNG: &[u8] = include_bytes!("../../../assets/img/icon-256.png");

fn exe() -> String { std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "arch-client".into()) }

fn xdg_data() -> PathBuf { std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| paths::home().join(".local/share")) }

fn desktop_dir() -> Option<PathBuf> {
    if IS_LINUX {
        if let Some(d) = platform::run_capture("xdg-user-dir", &["DESKTOP"]) { let p = PathBuf::from(d.trim()); if p.is_dir() { return Some(p); } }
        let p = paths::home().join("Desktop"); return p.is_dir().then_some(p);
    }
    if IS_WINDOWS {
        let p = std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Desktop"))?; return p.is_dir().then_some(p);
    }
    None
}

fn quote(v: &str) -> String { format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`")) }

pub fn locations() -> Vec<PathBuf> {
    if IS_LINUX {
        let mut v = vec![xdg_data().join("applications/arch-client.desktop")];
        if let Some(d) = desktop_dir() { v.push(d.join("Arch Client.desktop")); }
        v
    } else if IS_WINDOWS {
        let mut v = vec![];
        if let Some(a) = std::env::var_os("APPDATA") { v.push(PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Arch Client.lnk")); }
        if let Some(d) = desktop_dir() { v.push(d.join("Arch Client.lnk")); }
        v
    } else { vec![] }
}

pub fn present() -> bool { let l = locations(); !l.is_empty() && l.iter().all(|p| p.exists()) }

pub fn install() -> Vec<String> {
    let mut done = vec![];
    if IS_LINUX {
        let icon = xdg_data().join("icons/hicolor/256x256/apps/arch-client.png");
        if let Some(p) = icon.parent() { let _ = std::fs::create_dir_all(p); }
        let _ = std::fs::write(&icon, ICON_PNG);
        let entry = format!("[Desktop Entry]\nType=Application\nName=Arch Client\nComment=Minecraft launcher\nExec={} %U\nIcon={}\nTerminal=false\nCategories=Game;\nStartupWMClass=arch-client\n", quote(&exe()), icon.display());
        for p in locations() {
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            if std::fs::write(&p, &entry).is_ok() {
                #[cfg(unix)]
                { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)); }
                let _ = platform::run_capture("gio", &["set", &p.to_string_lossy(), "metadata::trusted", "true"]);
                done.push(p.to_string_lossy().into_owned());
            }
        }
        let _ = platform::run_capture("update-desktop-database", &[&xdg_data().join("applications").to_string_lossy()]);
    } else if IS_WINDOWS {
        for p in locations() {
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            let ps = format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Description='Arch Client'; $s.Save()",
                p.to_string_lossy().replace('\'', "''"), exe().replace('\'', "''"), paths::exe_dir().to_string_lossy().replace('\'', "''"), exe().replace('\'', "''"));
            if platform::run_capture("powershell", &["-NoProfile", "-Command", &ps]).is_some() && p.exists() { done.push(p.to_string_lossy().into_owned()); }
        }
    }
    done
}

pub fn remove() -> Vec<String> {
    let mut gone = vec![];
    for p in locations() { if std::fs::remove_file(&p).is_ok() { gone.push(p.to_string_lossy().into_owned()); } }
    gone
}

/// A shortcut exists but points to an old path (the user moved the install folder).
pub fn stale() -> bool {
    if !IS_LINUX { return false; }
    let me = exe();
    locations().iter().filter_map(|p| std::fs::read_to_string(p).ok()).any(|t| !t.contains(&me))
}
