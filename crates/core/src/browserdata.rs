//! Data shared by the launcher and arch-browser: settings, bookmarks, history and the address-bar logic.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct BrowserSettings { pub search: String, pub https_only: bool, pub block_trackers: bool, pub clear_on_exit: bool, pub lang: String }
impl Default for BrowserSettings { fn default() -> Self { BrowserSettings { search: "duckduckgo".into(), https_only: true, block_trackers: true, clear_on_exit: false, lang: "en".into() } } }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Entry { pub title: String, pub url: String, #[serde(default)] pub ts: u64 }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BrowserData { pub bookmarks: Vec<Entry>, pub history: Vec<Entry> }

pub const ENGINES: &[(&str, &str, &str)] = &[
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q=%s"), ("google", "Google", "https://www.google.com/search?q=%s"),
    ("bing", "Bing", "https://www.bing.com/search?q=%s"), ("brave", "Brave Search", "https://search.brave.com/search?q=%s"),
    ("startpage", "Startpage", "https://www.startpage.com/do/search?q=%s"), ("ecosia", "Ecosia", "https://www.ecosia.org/search?q=%s"),
];

fn settings_path() -> PathBuf { crate::paths::browser_dir().join("settings.json") }
fn data_path() -> PathBuf { crate::paths::browser_dir().join("data.json") }

impl BrowserSettings {
    pub fn load() -> Self { std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    pub fn save(&self) { let _ = crate::util::write_atomic(&settings_path(), serde_json::to_string_pretty(self).unwrap_or_default().as_bytes(), true); }
}
impl BrowserData {
    pub fn load() -> Self { std::fs::read_to_string(data_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    pub fn save(&self) { let _ = crate::util::write_atomic(&data_path(), serde_json::to_string(self).unwrap_or_default().as_bytes(), true); }
}

pub fn search_url(engine: &str, query: &str) -> String {
    let tpl = ENGINES.iter().find(|e| e.0 == engine).map(|e| e.2).unwrap_or(ENGINES[0].2);
    tpl.replace("%s", &crate::net::url_encode(query))
}

#[derive(Debug, PartialEq)]
pub enum Target { Url(String), Search(String), Blocked(String) }

/// Turns address-bar input into a URL or a search query. Typed javascript:/data:/file: URLs are blocked.
pub fn resolve_input(input: &str, engine: &str) -> Target {
    let s = input.trim();
    if s.is_empty() { return Target::Url("arch://newtab".into()); }
    let lower = s.to_lowercase();
    for bad in ["javascript:", "data:", "file:", "vbscript:", "blob:", "about:srcdoc"] { if lower.starts_with(bad) { return Target::Blocked(s.to_string()); } }
    if lower.starts_with("arch://") { return Target::Url(s.to_string()); }
    if lower.starts_with("http://") || lower.starts_with("https://") { return match url::Url::parse(s) { Ok(u) if u.host_str().is_some() => Target::Url(u.to_string()), _ => Target::Search(search_url(engine, s)) }; }
    let host_part = s.split(['/', '?', '#']).next().unwrap_or("");
    let no_space = !s.contains(char::is_whitespace);
    let hostish = no_space && (host_part.contains('.') || host_part.starts_with("localhost") || host_part.parse::<std::net::Ipv4Addr>().is_ok()) && !host_part.starts_with('.') && !host_part.ends_with('.');
    if hostish { if let Ok(u) = url::Url::parse(&format!("https://{s}")) { if u.host_str().is_some() { return Target::Url(u.to_string()); } } }
    Target::Search(search_url(engine, s))
}

/// Domain blocklist (common trackers/ads) — subdomains match too.
pub const BLOCKLIST: &[&str] = &[
    "doubleclick.net", "googlesyndication.com", "googleadservices.com", "google-analytics.com", "googletagmanager.com", "googletagservices.com", "adservice.google.com",
    "facebook.net", "connect.facebook.net", "graph.facebook.com", "pixel.facebook.com", "analytics.twitter.com", "ads-twitter.com", "static.ads-twitter.com", "ads.linkedin.com", "px.ads.linkedin.com",
    "adnxs.com", "adsrvr.org", "criteo.com", "criteo.net", "taboola.com", "outbrain.com", "scorecardresearch.com", "quantserve.com", "hotjar.com", "mixpanel.com", "segment.io", "segment.com",
    "amplitude.com", "fullstory.com", "mouseflow.com", "crazyegg.com", "optimizely.com", "newrelic.com", "nr-data.net", "bugsnag.com", "branch.io", "appsflyer.com", "adjust.com",
    "pubmatic.com", "rubiconproject.com", "openx.net", "casalemedia.com", "indexww.com", "smartadserver.com", "advertising.com", "yieldmo.com", "moatads.com", "adform.net", "bidswitch.net",
    "amazon-adsystem.com", "media.net", "zedo.com", "revcontent.com", "mgid.com", "popads.net", "propellerads.com", "exoclick.com", "juicyads.com", "trafficjunky.net", "adcolony.com",
    "unity3d.com/ads", "ads.yahoo.com", "analytics.yahoo.com", "bat.bing.com", "clarity.ms", "tiktok.com/analytics", "analytics.tiktok.com", "ads.tiktok.com", "snap.licdn.com", "sentry.io",
];

pub fn is_blocked_host(host: &str) -> bool {
    let h = host.to_lowercase();
    BLOCKLIST.iter().filter(|d| !d.contains('/')).any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn omnibox() {
        assert_eq!(resolve_input("example.com/a b", "duckduckgo"), Target::Search("https://duckduckgo.com/?q=example.com%2Fa%20b".into()));
        assert_eq!(resolve_input("example.com/a", "duckduckgo"), Target::Url("https://example.com/a".into()));
        assert_eq!(resolve_input("http://x.org", "google"), Target::Url("http://x.org/".into()));
        assert_eq!(resolve_input("minecraft mods", "google"), Target::Search("https://www.google.com/search?q=minecraft%20mods".into()));
        assert!(matches!(resolve_input("javascript:alert(1)", "google"), Target::Blocked(_)));
        assert!(matches!(resolve_input("file:///etc/passwd", "google"), Target::Blocked(_)));
        assert_eq!(resolve_input("localhost:8080", "google"), Target::Url("https://localhost:8080/".into()));
        assert_eq!(resolve_input("", "x"), Target::Url("arch://newtab".into()));
        assert!(matches!(resolve_input("a.b c", "bing"), Target::Search(_)));
    }
    #[test]
    fn blocklist() { assert!(is_blocked_host("www.doubleclick.net") && is_blocked_host("doubleclick.net") && !is_blocked_host("notdoubleclick.net") && !is_blocked_host("modrinth.com")); }
}
