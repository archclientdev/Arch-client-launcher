use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::{auth, i18n, java, platform, shortcuts, util, Level};
use eframe::egui::{self, vec2, Ui};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct SettingsState { pub offline_name: String, pub login_url: Option<String>, pub logging_in: bool, pub login_cancel: Arc<AtomicBool> }
impl Default for SettingsState { fn default() -> Self { SettingsState { offline_name: String::new(), login_url: None, logging_in: false, login_cancel: Arc::new(AtomicBool::new(false)) } } }
impl SettingsState { pub fn on_start(&mut self, _c: &archcore::config::Config) {} }

impl App {
    fn start_ms_login(&mut self) {
        let cid = self.cfg.azure_client_id.trim().to_string();
        if cid.is_empty() { let m = self.t("login_need_id"); self.toast(m, Level::Warn); return; }
        self.save_cfg();
        self.settings.logging_in = true; self.settings.login_cancel = Arc::new(AtomicBool::new(false));
        let (tx, e, cancel, lang) = (self.tx.clone(), self.egui.clone(), self.settings.login_cancel.clone(), self.lang);
        std::thread::spawn(move || {
            let r = (|| {
                let s = auth::start_login(&cid)?;
                let _ = tx.send(Msg::LoginUrl(s.url.clone())); e.request_repaint();
                let page = (i18n::t(lang, "login_page_ok"), i18n::t(lang, "login_page_err"), i18n::t(lang, "login_page_hint"));
                let code = auth::wait_for_code(&s, &cancel, 180, page)?;
                auth::complete_login(&cid, &code, &s)
            })();
            let _ = tx.send(Msg::LoginDone(r)); e.request_repaint();
        });
    }

    fn install_java_job(&mut self) {
        if !self.start_job("java") { return; }
        self.java = JavaUi::Installing;
        let ctx = self.make_ctx();
        let (tx, e, p, need, lang) = (self.tx.clone(), self.egui.clone(), self.cfg.java_path.clone(), self.need_java_major(), self.lang);
        std::thread::spawn(move || {
            let r = java::ensure(&ctx, &p, need).map(|j| i18n::tf(lang, "java_ok", &[("v", &j.major.to_string())]));
            let _ = tx.send(Msg::JobDone(r)); e.request_repaint();
        });
    }

    pub fn page_settings(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // ---- chung
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("set_general")); ui.add_space(4.0);
                row(ui, &self.t("set_language"), "", |ui| {
                    let items = vec![("auto".to_string(), self.t("lang_auto")), ("vi".into(), self.t("lang_vi")), ("en".into(), self.t("lang_en"))];
                    let cur = items.iter().find(|i| i.0 == self.cfg.lang).map(|i| i.1.clone()).unwrap_or_default();
                    if let Some(k) = super::combo(ui, "lang", 170.0, &cur, &items, &self.cfg.lang.clone()) { self.cfg.lang = k; self.lang = i18n::resolve(&self.cfg.lang, &self.cfg.lang_detected); self.save_cfg(); self.save_browser_settings(); }
                });
                thin_sep(ui);
                row(ui, &self.t("set_ver_kind"), "", |ui| {
                    let items = vec![("release".to_string(), self.t("kind_release")), ("snapshot".into(), self.t("kind_snapshot")), ("all".into(), self.t("kind_all"))];
                    let cur = items.iter().find(|i| i.0 == self.cfg.ver_kind).map(|i| i.1.clone()).unwrap_or_default();
                    if let Some(k) = super::combo(ui, "kind", 220.0, &cur, &items, &self.cfg.ver_kind.clone()) { self.cfg.ver_kind = k; self.save_cfg(); self.versions.clear(); self.refresh_versions(); }
                });
                thin_sep(ui);
                let mut b = self.cfg.isolate;
                row(ui, &self.t("set_isolate"), &self.t("set_isolate_d"), |ui| { if toggle(ui, &mut b).changed() { self.cfg.isolate = b; self.save_cfg(); } });
                thin_sep(ui);
                let mut b = self.cfg.minimize_on_launch;
                row(ui, &self.t("set_minimize"), "", |ui| { if toggle(ui, &mut b).changed() { self.cfg.minimize_on_launch = b; self.save_cfg(); } });
            });
            ui.add_space(14.0);
            // ---- java + memory
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("set_java")); ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 250.0).max(120.0);
                    let hint = self.t("set_java_path");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.cfg.java_path).hint_text(hint).desired_width(w).margin(vec2(12.0, 9.0)));
                    if r.lost_focus() { self.save_cfg(); self.check_java(); }
                    if button_small(ui, &self.t("btn_browse"), Some("folder-open"), false, true).clicked() {
                        if let Some(f) = platform::pick_files(&self.t("set_java_path")).into_iter().next() { self.cfg.java_path = f; self.save_cfg(); self.check_java(); }
                    }
                    if button_small(ui, &self.t("btn_install_java"), Some("download"), true, self.busy.is_none()).clicked() { self.install_java_job(); }
                });
                ui.add_space(8.0);
                section_title(ui, &self.t("set_memory"));
                let total = self.sys.total_mb.max(2048);
                let max = (((total * 3 / 4) / 256) * 256).clamp(1024, 65536) as u32;
                let mut ram = self.cfg.ram_mb.clamp(512, max);
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 320.0;
                    let r = ui.add(egui::Slider::new(&mut ram, 1024..=max).step_by(256.0).show_value(false));
                    label(ui, format!("{:.1} GB", ram as f32 / 1024.0), 14.0, TEXT, Weight::Semi);
                    if r.changed() { self.cfg.ram_mb = ram; }
                    if r.drag_stopped() { self.save_cfg(); }
                });
                muted(ui, self.tf("ram_hint", &[("n", &(platform::suggest_ram_mb() / 1024).to_string())]));
            });
            ui.add_space(14.0);
            // ---- accounts
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("set_account")); ui.add_space(4.0);
                let accs = self.cfg.accounts.clone();
                for a in &accs {
                    let active = a.id == self.cfg.active_account;
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, egui::Rounding::same(10.0), white(0.06));
                        ico(ui, "user", rect.center(), 18.0, if active { ACCENT_HI } else { MUTED });
                        ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 1.0; label(ui, &a.name, 14.0, TEXT, Weight::Medium); label(ui, if a.is_ms() { self.t("acc_ms") } else { self.t("acc_offline") }, 12.0, if a.expired { WARN } else { MUTED }, Weight::Regular); });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, "trash-2", 15.0, &self.t("acc_remove")).clicked() && self.cfg.accounts.len() > 1 { self.confirm = Some(Confirm::RemoveAccount(a.id.clone())); }
                            if a.is_ms() && a.expired && button_small(ui, &self.t("acc_relogin"), None, true, !self.settings.logging_in).clicked() { self.start_ms_login(); }
                            if active { label(ui, self.t("acc_active"), 12.5, OK, Weight::Medium); }
                            else if button_small(ui, &self.t("acc_use"), None, false, true).clicked() { self.cfg.active_account = a.id.clone(); self.cfg.username = a.name.clone(); self.save_cfg(); }
                        });
                    });
                }
                ui.add_space(6.0); thin_sep(ui); ui.add_space(6.0);
                label(ui, self.t("acc_add_offline"), 13.0, MUTED, Weight::Medium);
                ui.horizontal(|ui| {
                    let hint = self.t("acc_name_ph");
                    ui.add(egui::TextEdit::singleline(&mut self.settings.offline_name).hint_text(hint).desired_width(220.0).margin(vec2(12.0, 9.0)));
                    if button_small(ui, &self.t("btn_add"), Some("plus"), true, true).clicked() {
                        let n = self.settings.offline_name.trim().to_string();
                        if auth::is_valid_username(&n) {
                            let id = archcore::config::new_account_id();
                            self.cfg.accounts.push(archcore::config::Account { id: id.clone(), kind: "offline".into(), name: n.clone(), ..Default::default() });
                            self.cfg.active_account = id; self.cfg.username = n; self.settings.offline_name.clear(); self.save_cfg();
                        } else { let m = self.t("acc_bad_name"); self.toast(m, Level::Warn); }
                    }
                });
                ui.add_space(6.0);
                label(ui, self.t("client_id"), 13.0, MUTED, Weight::Medium);
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.cfg.azure_client_id).hint_text("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx").desired_width(340.0).margin(vec2(12.0, 9.0)).font(mono(13.0)));
                    if r.lost_focus() { self.save_cfg(); }
                    if self.settings.logging_in {
                        label(ui, self.t("login_wait"), 12.5, WARN, Weight::Medium);
                        if button_small(ui, &self.t("btn_cancel"), None, false, true).clicked() { self.settings.login_cancel.store(true, Ordering::Relaxed); }
                    } else if button_small(ui, &self.t("btn_login"), Some("plus"), true, true).clicked() { self.start_ms_login(); }
                });
                if let Some(u) = self.settings.login_url.clone() { if button_small(ui, &self.t("br_open"), Some("globe"), false, true).clicked() { platform::open_url(&u); } }
            });
            ui.add_space(14.0);
            // ---- interface
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("set_interface")); ui.add_space(4.0);
                let mut s = self.cfg.sound;
                row(ui, &self.t("set_sound"), "", |ui| { if toggle(ui, &mut s).changed() { self.cfg.sound = s; sound_set(s, self.cfg.sound_volume); self.save_cfg(); } });
                thin_sep(ui);
                let mut vol = self.cfg.sound_volume;
                row(ui, &self.t("set_volume"), "", |ui| { let r = ui.add(egui::Slider::new(&mut vol, 0..=100).show_value(true)); if r.changed() { self.cfg.sound_volume = vol; sound_set(self.cfg.sound, vol); } if r.drag_stopped() { self.save_cfg(); snd("click"); } });
                thin_sep(ui);
                let mut g = self.cfg.glass_opacity;
                row(ui, &self.t("set_glass"), &if self.translucent { String::new() } else { self.t("set_restart_hint") }, |ui| { let r = ui.add(egui::Slider::new(&mut g, 55..=100).suffix("%")); if r.changed() { self.cfg.glass_opacity = g; } if r.drag_stopped() { self.save_cfg(); } });
                thin_sep(ui);
                let mut b = self.cfg.bg_anim;
                row(ui, &self.t("set_bg_anim"), "", |ui| { if toggle(ui, &mut b).changed() { self.cfg.bg_anim = b; self.save_cfg(); } });
                thin_sep(ui);
                row(ui, &self.t("set_translucent"), &self.t("set_restart_hint"), |ui| {
                    let items = vec![("auto".to_string(), self.t("tr_auto")), ("on".into(), self.t("tr_on")), ("off".into(), self.t("tr_off"))];
                    let cur = items.iter().find(|i| i.0 == self.cfg.translucent).map(|i| i.1.clone()).unwrap_or_default();
                    if let Some(k) = super::combo(ui, "transl", 140.0, &cur, &items, &self.cfg.translucent.clone()) { self.cfg.translucent = k; self.save_cfg(); }
                });
            });
            ui.add_space(14.0);
            // ---- security + shortcuts
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("set_security")); ui.add_space(4.0);
                for k in ["sec_hash", "sec_tokens", "sec_archives", "sec_logs"] {
                    ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover()); ico(ui, "shield-check", r.center(), 17.0, OK); label(ui, self.t(k), 13.0, TEXT, Weight::Regular); });
                }
                ui.add_space(6.0);
                if button_small(ui, &self.t("btn_clear_cache"), Some("trash-2"), false, true).clicked() {
                    let mut n = 0u64;
                    for d in ["downloads", "installers", "sounds"] { let p = archcore::paths::cache_dir().join(d); n += dir_size(&p); let _ = std::fs::remove_dir_all(&p); }
                    let m = self.tf("cache_cleared", &[("size", &util::human_size(n))]); self.toast(m, Level::Ok);
                }
            });
            if !platform::IS_MAC {
                ui.add_space(14.0);
                card(ui, 20.0, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, &self.t("set_shortcut")); ui.add_space(4.0);
                    let present = shortcuts::present();
                    muted(ui, if present { self.t("sc_installed") } else { self.t("sc_missing") });
                    ui.horizontal(|ui| {
                        if button_small(ui, &self.t("btn_sc_install"), Some("plus"), true, true).clicked() { let v = shortcuts::install(); for p in v { self.log(Level::Ok, p); } let m = self.t("saved"); self.toast(m, Level::Ok); }
                        if present && button_small(ui, &self.t("btn_sc_remove"), Some("trash-2"), false, true).clicked() { shortcuts::remove(); }
                    });
                });
            }
            ui.add_space(10.0);
        });
    }
}

fn dir_size(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| { let m = e.metadata(); match m { Ok(m) if m.is_dir() => dir_size(&e.path()), Ok(m) => m.len(), _ => 0 } }).sum()).unwrap_or(0)
}
