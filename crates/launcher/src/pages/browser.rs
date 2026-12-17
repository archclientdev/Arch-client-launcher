use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::browserdata::{self as bd, BrowserData};
use archcore::{platform, Level};
use eframe::egui::{self, vec2, Ui};

#[derive(Default)]
pub struct BrowserState { pub input: String, pub data: BrowserData }

impl BrowserState {
    pub fn reload(&mut self) { self.data = BrowserData::load(); }
}

pub fn browser_exe() -> Option<std::path::PathBuf> {
    let name = if cfg!(windows) { "arch-browser.exe" } else { "arch-browser" };
    let p = archcore::paths::exe_dir().join(name);
    if p.is_file() { return Some(p); }
    platform::which("arch-browser")
}

impl App {
    pub fn save_browser_settings(&self) {
        bd::BrowserSettings { search: self.cfg.browser_search.clone(), https_only: self.cfg.browser_https_only, block_trackers: self.cfg.browser_block_trackers, clear_on_exit: self.cfg.browser_clear_on_exit, lang: self.lang.code().into() }.save();
    }

    pub fn open_in_browser(&mut self, input: &str, private: bool) {
        self.save_browser_settings();
        let target = match bd::resolve_input(input, &self.cfg.browser_search) { bd::Target::Url(u) | bd::Target::Search(u) => u, bd::Target::Blocked(_) => "arch://newtab".into() };
        match browser_exe() {
            Some(exe) if !platform::is_legacy_windows() || webview2_present() => {
                let mut c = std::process::Command::new(exe);
                c.arg("--url").arg(&target);
                if private { c.arg("--private"); }
                c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                platform::hide_window(&mut c);
                match c.spawn() { Ok(mut ch) => { std::thread::spawn(move || { let _ = ch.wait(); }); let m = self.t("br_started"); self.toast(m, Level::Info); } Err(e) => { self.log(Level::Error, format!("arch-browser: {e}")); platform::open_url(&target); } }
            }
            _ => { if target.starts_with("http") { platform::open_url(&target); } else { platform::open_url(&bd::search_url(&self.cfg.browser_search, "")); } }
        }
    }

    pub fn page_browser(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card(ui, 24.0, |ui| {
                ui.set_width(ui.available_width());
                label(ui, self.t("br_title"), 22.0, TEXT, Weight::Semi);
                muted(ui, self.t("br_sub"));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 130.0).max(160.0);
                    let hint = self.t("br_ph");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.browser.input).hint_text(hint).desired_width(w).margin(vec2(14.0, 11.0)).font(font(14.5, Weight::Regular)));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if button_primary(ui, &self.t("br_open"), Some("globe"), true).clicked() || enter { let i = self.browser.input.clone(); self.open_in_browser(&i, false); }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if button_small(ui, &self.t("br_private"), Some("eye-off"), false, true).clicked() { let i = self.browser.input.clone(); self.open_in_browser(&i, true); }
                });
                if browser_exe().is_none() { label(ui, self.t("br_missing"), 12.5, WARN, Weight::Medium); }
                if platform::is_legacy_windows() { label(ui, self.t("br_legacy"), 12.5, WARN, Weight::Medium); }
            });
            ui.add_space(14.0);
            let w = (ui.available_width() - 14.0) / 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(vec2(w, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| card(ui, 20.0, |ui| {
                    ui.set_width(w - 42.0);
                    section_title(ui, &self.t("br_quick"));
                    for (name, url) in [("Modrinth", "https://modrinth.com"), ("Minecraft Wiki", "https://minecraft.wiki"), ("Planet Minecraft", "https://www.planetminecraft.com"), ("Fabric", "https://fabricmc.net"), ("DuckDuckGo", "https://duckduckgo.com")] {
                        if button_small(ui, name, Some("globe"), false, true).clicked() { self.open_in_browser(url, false); }
                    }
                    ui.add_space(8.0);
                    section_title(ui, &self.t("br_bookmarks"));
                    if self.browser.data.bookmarks.is_empty() { muted(ui, self.t("br_none")); }
                    for e in self.browser.data.bookmarks.clone().iter().take(8) { if link_row(ui, &e.title, &e.url) { self.open_in_browser(&e.url, false); } }
                    ui.add_space(8.0);
                    section_title(ui, &self.t("br_history"));
                    if self.browser.data.history.is_empty() { muted(ui, self.t("br_none")); }
                    for e in self.browser.data.history.clone().iter().rev().take(6) { if link_row(ui, &e.title, &e.url) { self.open_in_browser(&e.url, false); } }
                }));
                ui.allocate_ui_with_layout(vec2(w, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| card(ui, 20.0, |ui| {
                    ui.set_width(w - 42.0);
                    section_title(ui, &self.t("br_privacy"));
                    ui.add_space(4.0);
                    row(ui, &self.t("br_search_engine"), "", |ui| {
                        let items: Vec<(String, String)> = bd::ENGINES.iter().map(|e| (e.0.to_string(), e.1.to_string())).collect();
                        let cur = bd::ENGINES.iter().find(|e| e.0 == self.cfg.browser_search).map(|e| e.1).unwrap_or("DuckDuckGo");
                        if let Some(k) = super::combo(ui, "engine", 160.0, cur, &items, &self.cfg.browser_search.clone()) { self.cfg.browser_search = k; self.save_cfg(); self.save_browser_settings(); }
                    });
                    thin_sep(ui);
                    let mut b = self.cfg.browser_https_only;
                    row(ui, &self.t("br_https_only"), &self.t("br_https_only_d"), |ui| { if toggle(ui, &mut b).changed() { self.cfg.browser_https_only = b; self.save_cfg(); self.save_browser_settings(); } });
                    thin_sep(ui);
                    let mut b = self.cfg.browser_block_trackers;
                    row(ui, &self.t("br_block"), &self.t("br_block_d"), |ui| { if toggle(ui, &mut b).changed() { self.cfg.browser_block_trackers = b; self.save_cfg(); self.save_browser_settings(); } });
                    thin_sep(ui);
                    let mut b = self.cfg.browser_clear_on_exit;
                    row(ui, &self.t("br_clear_exit"), "", |ui| { if toggle(ui, &mut b).changed() { self.cfg.browser_clear_on_exit = b; self.save_cfg(); self.save_browser_settings(); } });
                    ui.add_space(8.0);
                    if button_secondary(ui, &self.t("br_clear_now"), Some("trash-2"), true).clicked() {
                        let _ = std::fs::remove_dir_all(archcore::paths::browser_dir().join("profile"));
                        BrowserData::default().save(); self.browser.reload();
                        let m = self.t("br_cleared"); self.toast(m, Level::Ok);
                    }
                }));
            });
            ui.add_space(10.0);
        });
    }
}

fn link_row(ui: &mut Ui, title: &str, url: &str) -> bool {
    let t = if title.trim().is_empty() { url } else { title };
    let t: String = t.chars().take(44).collect();
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::click());
    let h = hover_t(ui, &r);
    ui.painter().rect_filled(rect, egui::Rounding::same(8.0), white(0.06 * h));
    text_at(ui, egui::pos2(rect.left() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &t, 13.0, lerp(MUTED, TEXT, h), Weight::Regular);
    feedback(ui, &r, "click");
    r.clicked()
}

#[cfg(windows)]
fn webview2_present() -> bool {
    platform::run_capture("reg", &["query", r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", "/v", "pv"]).is_some()
        || platform::run_capture("reg", &["query", r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", "/v", "pv"]).is_some()
}
#[cfg(not(windows))]
fn webview2_present() -> bool { true }
