//! Performance mods per loader and the optimized options.txt (ported from the Python version).
use crate::util::Res;
use std::path::{Path, PathBuf};

pub const FABRIC_MODS: &[&str] = &["sodium", "lithium", "starlight", "ferrite-core", "krypton", "lazydfu", "iris", "modernfix", "entityculling", "immediatelyfast"];
pub const FORGE_MODS: &[&str] = &["embeddium", "ferrite-core", "modernfix", "entityculling", "immediatelyfast", "badoptimizations", "sodium-options-api"];

pub fn mods_for(loader: &str) -> Vec<&'static str> {
    match loader { "forge" | "neoforge" => FORGE_MODS.to_vec(), "fabric" | "quilt" => FABRIC_MODS.to_vec(), _ => vec![] }
}

pub const OPTIONS: &[(&str, &str)] = &[
    ("maxFps", "260"), ("renderDistance", "8"), ("simulationDistance", "6"), ("particles", "1"), ("ao", "1"), ("graphicsMode", "0"),
    ("clouds", "0"), ("biomeBlendRadius", "0"), ("entityShadows", "false"), ("vsync", "false"), ("guiScale", "2"), ("mipmapLevels", "0"),
    ("fboEnable", "true"), ("enableVsync", "false"),
];

/// Writes/overrides the tuning keys in options.txt and keeps every other setting (existing key order is preserved).
pub fn write_optimized_options(game_dir: &Path) -> Res<PathBuf> {
    let path = game_dir.join("options.txt");
    let mut lines: Vec<(String, String)> = vec![];
    if let Ok(t) = std::fs::read_to_string(&path) {
        for l in t.lines() { if let Some((k, v)) = l.split_once(':') { lines.push((k.to_string(), v.to_string())); } }
    }
    for (k, v) in OPTIONS {
        match lines.iter_mut().find(|(ek, _)| ek == k) { Some(e) => e.1 = v.to_string(), None => lines.push((k.to_string(), v.to_string())) }
    }
    let body: String = lines.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    crate::util::write_atomic(&path, body.as_bytes(), false)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn options_merge_keeps_other_keys() {
        let d = std::env::temp_dir().join(format!("arch-opt-{}", crate::util::now_secs()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("options.txt"), "lang:vi_vn\nmaxFps:60\nfov:0.5\n").unwrap();
        write_optimized_options(&d).unwrap();
        let t = std::fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(t.contains("lang:vi_vn\n") && t.contains("fov:0.5\n") && t.contains("maxFps:260\n") && !t.contains("maxFps:60"));
        assert!(t.starts_with("lang:vi_vn\nmaxFps:260\n"));
    }
    #[test]
    fn mod_sets() { assert!(mods_for("vanilla").is_empty() && mods_for("forge").contains(&"embeddium") && mods_for("quilt").contains(&"sodium")); }
}
