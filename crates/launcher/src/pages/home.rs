use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::{loaders, platform, Level};
use eframe::egui::{self, pos2, vec2, Align2, Sense, Ui};

impl App {
    pub fn page_home(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let avail = ui.available_width();
            card(ui, 24.0, |ui| {
                ui.set_min_width(avail - 50.0);
                let inner_w = avail - 50.0;
                // Responsive hero: the logo is dropped on narrow windows so the controls on the left never overflow.
                let logo_h = 200.0;
                let logo_w = self.logo.as_ref().map(|(_, s)| logo_h * s[0] / s[1]).unwrap_or(0.0);
                let show_logo = logo_w > 0.0 && inner_w > 740.0;
                let col_w = if show_logo { (inner_w - logo_w - 24.0).clamp(450.0, inner_w * 0.64) } else { inner_w };
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        label(ui, self.tf("hero_title", &[("ver", &self.cfg.mc_version)]), 30.0, TEXT, Weight::Semi);
                        let sub = if self.installed.is_some() { self.tf("hero_installed", &[("loader", self.loader_label())]) } else { self.tf("hero_missing", &[("loader", self.loader_label())]) };
                        label(ui, sub, 13.5, MUTED, Weight::Regular);
                        ui.add_space(8.0);
                        let acc_w = (col_w - 190.0 - 16.0).clamp(180.0, 300.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                super::field_label(ui, &self.t("ver_label"));
                                let items: Vec<(String, String)> = { let mut v = self.versions.clone(); if !v.contains(&self.cfg.mc_version) { v.insert(0, self.cfg.mc_version.clone()); } v.into_iter().map(|s| (s.clone(), s)).collect() };
                                if let Some(v) = super::combo(ui, "ver", 190.0, &self.cfg.mc_version.clone(), &items, &self.cfg.mc_version.clone()) {
                                    self.cfg.mc_version = v; self.save_cfg(); self.refresh_installed(); self.check_java();
                                }
                            });
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                super::field_label(ui, &self.t("acc_label"));
                                let acc_items: Vec<(String, String)> = self.cfg.accounts.iter().map(|a| (a.id.clone(), format!("{} · {}{}", a.name, if a.is_ms() { self.t("acc_ms") } else { self.t("acc_offline") }, if a.expired { "  !" } else { "" }))).collect();
                                let cur_txt = self.cfg.active().map(|a| format!("{} · {}", a.name, if a.is_ms() { self.t("acc_ms") } else { self.t("acc_offline") })).unwrap_or_default();
                                if let Some(id) = super::combo(ui, "acc", acc_w, &cur_txt, &acc_items, &self.cfg.active_account.clone()) {
                                    self.cfg.active_account = id; if let Some(a) = self.cfg.active() { self.cfg.username = a.name.clone(); } self.save_cfg();
                                }
                            });
                        });
                        super::field_label(ui, &self.t("loader_label"));
                        let its: Vec<(&str, &str, &str)> = loaders::LOADERS.iter().map(|l| (l.0, l.1, l.2)).collect();
                        if let Some(l) = segmented(ui, "loader", &its, &self.cfg.loader.clone()) {
                            self.cfg.loader = l; self.save_cfg(); self.versions.clear(); self.refresh_versions(); self.refresh_installed(); self.check_java();
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let play_lbl = if self.games.is_empty() { self.t("btn_play") } else { self.t("btn_play_another") };
                            if button_primary(ui, &play_lbl, Some("play"), self.busy.is_none()).clicked() { self.play(); }
                            if self.installed.is_none() {
                                let l = if self.cfg.loader == "vanilla" { self.t("btn_install_vanilla") } else { self.tf("btn_install_loader", &[("loader", self.loader_label())]) };
                                if button_secondary(ui, &l, Some("download"), self.busy.is_none()).clicked() { self.do_install(false); }
                            }
                        });
                    });
                    if let (true, Some((tex, _))) = (show_logo, &self.logo) {
                        let rem = (inner_w - col_w - logo_w - ui.spacing().item_spacing.x).max(0.0);
                        ui.add_space(rem);
                        ui.add(egui::Image::new((tex.id(), vec2(logo_w, logo_h))));
                    }
                });
            });
            ui.add_space(14.0);
            let gap = 14.0;
            let w = (ui.available_width() - gap * 2.0) / 3.0;
            let top_down = egui::Layout::top_down(egui::Align::Min);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 162.0), Sense::hover());
            let cw = (row.width() - gap * 2.0) / 3.0;
            let rects: Vec<egui::Rect> = (0..3).map(|i| egui::Rect::from_min_size(pos2(row.left() + i as f32 * (cw + gap), row.top()), vec2(cw, 162.0))).collect();
            self.card_java(ui, rects[0]);
            self.card_ram(ui, rects[1]);
            self.card_system(ui, rects[2]);
            ui.add_space(10.0);
        });
    }

    fn card_head(&self, ui: &mut Ui, icon: &str, title: &str) -> egui::Rect {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        ico(ui, icon, pos2(rect.left() + 10.0, rect.center().y), 18.0, MUTED);
        text_at(ui, pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, title, 14.0, TEXT, Weight::Medium);
        rect
    }

    fn card_java(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let w = rect.width();
        fixed_card(ui, rect, |ui| {
            ui.set_width(w - 36.0);
            let head = self.card_head(ui, "coffee", &self.t("card_java"));
            let r = egui::Rect::from_min_size(pos2(head.right() - 32.0, head.top() - 4.0), vec2(32.0, 32.0));
            let tip = self.t("btn_refresh");
            if ui.allocate_ui_at_rect(r, |ui| icon_button(ui, "refresh-cw", 15.0, &tip)).inner.clicked() { self.check_java(); }
            let need = self.need_java_major().to_string();
            let (txt, col) = match &self.java {
                JavaUi::Unchecked => (self.t("java_unchecked"), MUTED), JavaUi::Checking => (self.t("java_checking"), MUTED),
                JavaUi::Ok(v) => (self.tf("java_ok", &[("v", &v.to_string())]), OK), JavaUi::Installing => (self.t("java_installing"), WARN),
                JavaUi::Fail => (self.t("java_fail"), ERR), JavaUi::Missing(_) => (self.tf("java_missing", &[("need", &need)]), WARN),
                JavaUi::Old(v, n) => (self.tf("java_old", &[("v", &v.to_string()), ("need", &n.to_string())]), WARN),
            };
            ui.add_space(6.0);
            label(ui, txt, 14.0, col, Weight::Medium);
            ui.add_space(2.0);
            muted(ui, format!("{} {}", platform::arch_label(), self.cfg.java_path.trim()).trim().to_string());
        });
    }

    fn card_ram(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let w = rect.width();
        fixed_card(ui, rect, |ui| {
            ui.set_width(w - 36.0);
            self.card_head(ui, "memory-stick", &self.t("card_ram"));
            let total = self.sys.total_mb.max(2048);
            let max = (((total * 3 / 4) / 256) * 256).clamp(1024, 65536) as u32;
            let mut ram = self.cfg.ram_mb.clamp(512, max);
            ui.add_space(4.0);
            label(ui, format!("{:.1} GB", ram as f32 / 1024.0), 20.0, TEXT, Weight::Semi);
            let r = slider_u32(ui, &mut ram, 1024, max, 256, w - 38.0);
            if r.changed() { self.cfg.ram_mb = ram; }
            if r.drag_stopped() || (r.changed() && !r.dragged()) { self.save_cfg(); }
            if self.sys.total_mb > 0 { muted(ui, self.tf("ram_of", &[("used", &format!("{:.1}", self.sys.avail_mb as f32 / 1024.0)), ("total", &format!("{:.0}", self.sys.total_mb as f32 / 1024.0))])); }
        });
    }

    fn card_system(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let w = rect.width();
        fixed_card(ui, rect, |ui| {
            ui.set_width(w - 36.0);
            self.card_head(ui, "cpu", &self.t("card_system"));
            ui.add_space(6.0);
            let s = self.sys.clone();
            label(ui, if s.gpu.is_empty() { "…".to_string() } else { format!("{} · {}", s.gpu, s.session) }, 13.0, TEXT, Weight::Medium);
            let mut l2 = if s.cores == 1 { self.t("sys_core_one") } else { self.tf("sys_cores", &[("cores", &s.cores.to_string())]) };
            if !s.governor.is_empty() { l2 += &format!(" · {}", s.governor); }
            muted(ui, l2);
            muted(ui, format!("{} · {}", s.os, s.arch));
        });
    }

    pub fn log_info(&mut self, m: &str) { self.log(Level::Info, m.to_string()); }
}
