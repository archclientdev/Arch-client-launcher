//! Launcher configuration (compatible with the Python version's config.json) + the account list.
use crate::util::Res;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Account {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String, // "offline" | "microsoft"
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    /// Refresh token — always encrypted when written to disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    #[serde(default)]
    pub expired: bool,
}

impl Account {
    pub fn is_ms(&self) -> bool { self.kind == "microsoft" }
}

/// A standalone installation (usually created from a modpack): its own game folder with a fixed version + loader.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Instance {
    #[serde(default)] pub id: String,
    #[serde(default)] pub name: String,
    #[serde(default)] pub mc_version: String,
    #[serde(default)] pub loader: String,
    #[serde(default)] pub loader_version: String,
    #[serde(default)] pub dir: String,
    /// Version id inside versions/ once the loader is installed (empty = not installed yet).
    #[serde(default)] pub version_id: String,
    #[serde(default)] pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub instances: Vec<Instance>,
    pub mc_dir: String,
    pub java_path: String,
    pub ram_mb: u32,
    pub username: String,
    pub azure_client_id: String,
    pub accounts: Vec<Account>,
    pub active_account: String,
    pub shortcut_opt_out: bool,
    pub mc_version: String,
    pub loader: String,
    pub ver_kind: String,
    pub isolate: bool,
    pub lang: String,
    pub lang_detected: String,
    pub java_major: u32,
    pub sound: bool,
    pub sound_volume: u32,
    pub glass_opacity: u32,
    pub bg_anim: bool,
    pub minimize_on_launch: bool,
    pub translucent: String,
    pub win_w: u32,
    pub win_h: u32,
    pub browser_search: String,
    pub browser_https_only: bool,
    pub browser_block_trackers: bool,
    pub browser_clear_on_exit: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mc_dir: crate::paths::default_mc_dir().to_string_lossy().into_owned(),
            java_path: "java".into(), ram_mb: 3072, username: "Player".into(), azure_client_id: String::new(),
            instances: vec![], accounts: vec![], active_account: String::new(), shortcut_opt_out: false,
            mc_version: crate::DEFAULT_MC_VERSION.into(), loader: "fabric".into(), ver_kind: "release".into(), isolate: false,
            lang: "auto".into(), lang_detected: String::new(), java_major: 21,
            sound: true, sound_volume: 60, glass_opacity: 88, bg_anim: true, minimize_on_launch: false,
            translucent: "auto".into(), win_w: 0, win_h: 0,
            browser_search: "duckduckgo".into(), browser_https_only: true, browser_block_trackers: true, browser_clear_on_exit: false,
            extra: BTreeMap::new(),
        }
    }
}

/// (key, default) — same as the Python version's LINUX_TWEAKS / WIN_TWEAKS / MAC_TWEAKS.
pub const TWEAKS: &[(&str, bool)] = &[
    ("linux_gamemode", true), ("linux_mangohud", false), ("linux_glthread", true), ("linux_shader_cache", true),
    ("linux_allocator", true), ("linux_thp", true), ("linux_dgpu", false), ("linux_no_vsync", false),
    ("linux_wm_fix", true), ("linux_system_glfw", false), ("linux_high_priority", false), ("linux_zgc", false),
    ("win_gpu_pref", true), ("win_gamemode", true), ("win_high_priority", true), ("win_power_plan", false),
    ("win_disable_dvr", false), ("win_disable_fso", false), ("win_zgc", false),
    ("mac_high_priority", false), ("mac_zgc", false), ("mac_caffeinate", true),
];

impl Config {
    pub fn tweak(&self, key: &str) -> bool {
        match self.extra.get(key).and_then(|v| v.as_bool()) {
            Some(b) => b,
            None => TWEAKS.iter().find(|(k, _)| *k == key).map(|(_, d)| *d).unwrap_or(false),
        }
    }
    pub fn set_tweak(&mut self, key: &str, on: bool) { self.extra.insert(key.to_string(), Value::Bool(on)); }

    pub fn mc_path(&self) -> PathBuf { PathBuf::from(&self.mc_dir) }

    pub fn active(&self) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == self.active_account).or_else(|| self.accounts.first())
    }
    pub fn account(&self, id: &str) -> Option<&Account> { self.accounts.iter().find(|a| a.id == id) }
    pub fn account_mut(&mut self, id: &str) -> Option<&mut Account> { self.accounts.iter_mut().find(|a| a.id == id) }

    /// Cleans the account list and migrates the legacy ms_refresh/ms_client settings into it.
    pub fn migrate_accounts(&mut self) {
        self.accounts.retain(|a| (a.kind == "offline" || a.kind == "microsoft") && !a.name.is_empty());
        for a in self.accounts.iter_mut() { if a.id.is_empty() { a.id = new_account_id(); } }
        if self.accounts.is_empty() {
            let old_r = self.extra.get("ms_refresh").and_then(|v| v.as_str()).map(String::from);
            let old_c = self.extra.get("ms_client").and_then(|v| v.as_str()).map(String::from);
            match (old_r, old_c) {
                (Some(r), Some(c)) => self.accounts.push(Account { id: new_account_id(), kind: "microsoft".into(), name: self.username.clone(), uuid: None, refresh: Some(r), client: Some(c), expired: false }),
                _ => self.accounts.push(Account { id: new_account_id(), kind: "offline".into(), name: crate::auth::valid_username(&self.username), ..Default::default() }),
            }
        }
        self.extra.remove("ms_refresh");
        self.extra.remove("ms_client");
        if !self.accounts.iter().any(|a| a.id == self.active_account) { self.active_account = self.accounts[0].id.clone(); }
        if let Some(a) = self.active() { self.username = a.name.clone(); }
    }

    pub fn load() -> Config {
        let path = crate::paths::config_file();
        let mut cfg = Config::default();
        if let Ok(txt) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<Config>(&txt) {
                Ok(mut c) => {
                    for a in c.accounts.iter_mut() {
                        if let Some(r) = a.refresh.take() {
                            match crate::secure::decrypt(&r) { Some(p) => a.refresh = Some(p), None => a.expired = true }
                        }
                    }
                    cfg = c;
                }
                Err(_) => { let _ = std::fs::copy(&path, path.with_extension("json.bad")); }
            }
        }
        cfg.ram_mb = cfg.ram_mb.clamp(512, 65536);
        cfg.migrate_accounts();
        cfg
    }

    pub fn save(&self) -> Res<()> {
        let mut c = self.clone();
        for a in c.accounts.iter_mut() { if let Some(r) = a.refresh.take() { a.refresh = Some(crate::secure::encrypt(&r)); } }
        let json = serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?;
        crate::util::write_atomic(&crate::paths::config_file(), json.as_bytes(), true)
    }
}

pub fn new_account_id() -> String {
    let mut b = [0u8; 4];
    let _ = getrandom::getrandom(&mut b);
    hex::encode(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn python_config_loads_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("arch-cfg-{}", crate::util::now_secs()));
        std::env::set_var("ARCH_CONFIG_DIR", &dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"mc_dir":"/x/.minecraft","ram_mb":4096,"username":"eat_thelol","accounts":[{"id":"a1b2c3d4","type":"offline","name":"eat_thelol"},{"id":"ffee0011","type":"microsoft","name":"Ms","uuid":"u","refresh":"RT123","client":"cid"}],"active_account":"a1b2c3d4","linux_gamemode":false,"win_w":900}"#).unwrap();
        let mut c = Config::load();
        assert_eq!(c.ram_mb, 4096);
        assert!(!c.tweak("linux_gamemode") && c.tweak("linux_glthread"));
        assert_eq!(c.accounts.len(), 2);
        assert_eq!(c.accounts[1].refresh.as_deref(), Some("RT123"));
        c.save().unwrap();
        let raw = std::fs::read_to_string(dir.join("config.json")).unwrap();
        assert!(!raw.contains("RT123"), "the refresh token must be encrypted on disk");
        let c2 = Config::load();
        assert_eq!(c2.accounts[1].refresh.as_deref(), Some("RT123"));
        assert_eq!(c2.win_w, 900);
    }
    #[test]
    fn empty_config_gets_offline_account() {
        let dir = std::env::temp_dir().join(format!("arch-cfg2-{}", crate::util::now_secs()));
        std::env::set_var("ARCH_CONFIG_DIR", &dir);
        let c = Config::load();
        assert_eq!(c.accounts.len(), 1);
        assert_eq!(c.accounts[0].kind, "offline");
        assert_eq!(c.active_account, c.accounts[0].id);
    }
}
