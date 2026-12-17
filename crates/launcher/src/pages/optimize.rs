use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::config::TWEAKS;
use archcore::{modrinth, optimize, platform, Level};
use eframe::egui::{self, Ui};
use std::collections::HashMap;

#[derive(Default)]
pub struct OptState { pub picked: HashMap<String, bool>, pub write_options: bool }

impl OptState {
    pub fn on_start(&mut self, _cfg: &archcore::config::Config) { self.write_options = true; }
}

fn tweak_keys() -> Vec<&'static str> {
    let pre = if platform::IS_WINDOWS { "win_" } else if platform::IS_MAC { "mac_" } else { "linux_" };
    TWEAKS.iter().map(|t| t.0).filter(|k| k.starts_with(pre)).collect()
}

fn needed_cmd(key: &str) -> Option<&'static str> {
    match key { "linux_gamemode" => Some("gamemoderun"), "linux_mangohud" => Some("mangohud"), _ => None }
}

impl App {
    fn apply_optimization(&mut self, slugs: Vec<String>) {
        if !self.start_job("optimize") { return; }
        let ctx = self.make_ctx();
        let (tx, e, gdir, mc, ld, wo, lang) = (self.tx.clone(), self.egui.clone(), self.game_dir(), self.cfg.mc_version.clone(), archcore::loaders::modrinth_loaders(&self.cfg.loader), self.optimize.write_options, self.lang);
        std::thread::spawn(move || {
            let inst = modrinth::Installer { ctx: &ctx, game_dir: gdir.clone(), mc: mc.clone(), loaders: ld };
            let mut ok = 0;
            for s in &slugs {
                if ctx.cancelled() { break; }
                match inst.install(s, "mod", true) { Ok(_) => ok += 1, Err(er) => ctx.warn(format!("{s}: {er}")) }
            }
            if wo { if let Err(er) = optimize::write_optimized_options(&gdir) { ctx.warn(er); } }
            let _ = tx.send(Msg::JobDone(Ok(format!("{} ({ok}/{})", archcore::i18n::t(lang, "opt_done"), slugs.len()))));
            e.request_repaint();
        });
    }

    pub fn page_optimize(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, &self.t("opt_mods_title"));
                muted(ui, self.t("opt_mods_sub"));
                ui.add_space(6.0);
                let mods = optimize::mods_for(&self.cfg.loader);
                if mods.is_empty() { label(ui, self.t("opt_vanilla"), 13.0, WARN, Weight::Medium); }
                for m in &mods {
                    let mut on = *self.optimize.picked.entry(m.to_string()).or_insert(true);
                    ui.horizontal(|ui| {
                        if toggle(ui, &mut on).changed() { self.optimize.picked.insert(m.to_string(), on); }
                        ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 1.0; label(ui, *m, 14.0, TEXT, Weight::Medium); muted(ui, self.t(&format!("mod_{m}"))); });
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| { toggle(ui, &mut self.optimize.write_options); label(ui, self.t("opt_options_txt"), 13.5, TEXT, Weight::Regular); });
                ui.add_space(6.0);
                let sel: Vec<String> = mods.iter().filter(|m| *self.optimize.picked.get(&m.to_string()).unwrap_or(&true)).map(|m| m.to_string()).collect();
                if button_primary(ui, &self.t("opt_apply"), Some("zap"), self.busy.is_none() && (!sel.is_empty() || self.optimize.write_options)).clicked() { self.apply_optimization(sel); }
            });
            ui.add_space(14.0);
            card(ui, 20.0, |ui| {
                ui.set_width(ui.available_width());
                let title = if platform::IS_WINDOWS { "sys_title_windows" } else if platform::IS_MAC { "sys_title_mac" } else { "sys_title_linux" };
                ui.horizontal(|ui| {
                    ui.vertical(|ui| { section_title(ui, &self.t(title)); muted(ui, self.t("sys_sub")); });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if platform::IS_LINUX && button_small(ui, &self.t("btn_install_tools"), Some("download"), false, self.busy.is_none()).clicked() { self.install_linux_tools(); }
                        if button_small(ui, &self.t("btn_rescan"), Some("scan-search"), false, true).clicked() { self.sys = SysInfo::default(); self.check_java(); self.egui.request_repaint(); self.respawn_sys(); }
                    });
                });
                if platform::is_legacy_windows() { label(ui, self.t("legacy_win_note"), 12.5, WARN, Weight::Medium); }
                ui.add_space(6.0);
                for key in tweak_keys() {
                    let mut on = self.cfg.tweak(key);
                    let missing = needed_cmd(key).filter(|c| platform::which(c).is_none());
                    ui.horizontal(|ui| {
                        if toggle(ui, &mut on).changed() { self.cfg.set_tweak(key, on); self.save_cfg(); }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            label(ui, self.t(&format!("tw_{key}")), 14.0, TEXT, Weight::Medium);
                            match missing { Some(c) => { label(ui, self.tf("missing_cmd", &[("cmd", c)]), 12.0, WARN, Weight::Regular); } None => { muted(ui, self.t(&format!("tw_{key}_d"))); } }
                        });
                    });
                }
            });
            ui.add_space(10.0);
        });
    }

    fn respawn_sys(&mut self) {
        let (tx, e) = (self.tx.clone(), self.egui.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::SysInfo(SysInfo { gpu: platform::gpu_label(), session: platform::session_type(), cores: platform::cpu_cores(), governor: platform::cpu_governor().unwrap_or_default(), os: platform::os_label(), arch: platform::arch_label().into(), total_mb: platform::total_ram_mb(), avail_mb: platform::available_ram_mb() }));
            e.request_repaint();
        });
    }

    /// Installs gamemode + MangoHud with the distro's package manager (needs pkexec to ask for the password via the system dialog).
    fn install_linux_tools(&mut self) {
        let pm: Option<(&str, Vec<&str>, Vec<&str>)> = if platform::which("pacman").is_some() { Some(("pacman", vec!["-S", "--needed", "--noconfirm"], vec!["gamemode", "mangohud"])) }
            else if platform::which("apt-get").is_some() { Some(("apt-get", vec!["install", "-y"], vec!["gamemode", "mangohud"])) }
            else if platform::which("dnf").is_some() { Some(("dnf", vec!["install", "-y"], vec!["gamemode", "mangohud"])) }
            else if platform::which("zypper").is_some() { Some(("zypper", vec!["--non-interactive", "install"], vec!["gamemode", "mangohud"])) }
            else if platform::which("xbps-install").is_some() { Some(("xbps-install", vec!["-y"], vec!["gamemode", "MangoHud"])) }
            else if platform::which("apk").is_some() { Some(("apk", vec!["add"], vec!["gamemode", "mangohud"])) } else { None };
        let Some((cmd, mut args, pk)) = pm else { self.log(Level::Warn, "Package manager not recognized"); return };
        if platform::which("pkexec").is_none() { self.log(Level::Warn, format!("pkexec is required. Run manually: sudo {cmd} {} {}", args.join(" "), pk.join(" "))); return; }
        if !self.start_job("tools") { return; }
        let ctx = self.make_ctx();
        let (tx, e) = (self.tx.clone(), self.egui.clone());
        args.extend(pk);
        let argv: Vec<String> = std::iter::once(cmd.to_string()).chain(args.iter().map(|s| s.to_string())).collect();
        std::thread::spawn(move || {
            ctx.info(format!("pkexec {}", argv.join(" ")));
            let out = std::process::Command::new("pkexec").args(&argv).output();
            let r = match out { Ok(o) => { for l in String::from_utf8_lossy(&o.stdout).lines().chain(String::from_utf8_lossy(&o.stderr).lines()).take(40) { ctx.dim(l); } if o.status.success() { Ok(String::new()) } else { Err(format!("{cmd} exited with code {:?}", o.status.code())) } } Err(er) => Err(er.to_string()) };
            let _ = tx.send(Msg::JobDone(r)); e.request_repaint();
        });
    }
}
