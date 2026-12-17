use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::{platform, Level};
use eframe::egui::{self, Ui};

impl App {
    pub fn page_console(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if button_small(ui, &self.t("btn_clear"), Some("trash-2"), false, true).clicked() { self.console.clear(); }
            if button_small(ui, &self.t("btn_copy"), Some("copy"), false, true).clicked() { let s: String = self.console.iter().map(|(_, l)| format!("{l}\n")).collect(); ui.ctx().copy_text(s); let m = self.t("log_copied"); self.toast(m, Level::Ok); }
            if button_small(ui, &self.t("btn_save_log"), Some("save"), false, true).clicked() {
                let p = archcore::paths::error_log_dir().join(format!("console-{}.txt", archcore::util::now_secs()));
                let s: String = self.console.iter().map(|(_, l)| format!("{l}\n")).collect();
                let _ = std::fs::create_dir_all(archcore::paths::error_log_dir());
                if std::fs::write(&p, archcore::secure::redact(&s)).is_ok() { let m = self.tf("log_saved", &[("path", &p.display().to_string())]); self.toast(m, Level::Ok); }
            }
            if button_small(ui, &self.t("btn_open_logs"), Some("folder-open"), false, true).clicked() { let d = archcore::paths::error_log_dir(); let _ = std::fs::create_dir_all(&d); platform::open_path(&d); }
        });
        card(ui, 12.0, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (l, s) in &self.console {
                    let c = match l { Level::Error => ERR, Level::Warn => WARN, Level::Ok => OK, Level::Dim => FAINT, Level::Info => TEXT };
                    ui.add(egui::Label::new(egui::RichText::new(s).font(mono(12.0)).color(c)).wrap(true));
                }
            });
        });
    }
}
