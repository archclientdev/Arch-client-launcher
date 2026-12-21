use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::config::Instance;
use archcore::modrinth::{self, Hit};
use archcore::{java, loaders, platform, Level};
use eframe::egui::{self, pos2, vec2, Rect, Rounding, Sense, Ui};

#[derive(Default)]
pub struct ModsState { pub ptype: String, pub query: String, pub hits: Vec<Hit>, pub total: u64, pub loading: bool, pub gen: u64, pub error: Option<String>, pub offset: u32, pub opened: bool }

impl ModsState {
    pub fn on_open(&mut self) {
        if self.ptype.is_empty() { self.ptype = "mod".into(); }
        self.opened = true;
    }
    pub fn on_result(&mut self, gen: u64, offset: u32, res: Result<(Vec<Hit>, u64), String>) {
        if gen != self.gen { return; }
        self.loading = false;
        match res { Ok((h, t)) => { if offset == 0 { self.hits = h; } else { self.hits.extend(h); } self.total = t; self.error = None; self.offset = self.hits.len() as u32; } Err(e) => self.error = Some(e) }
    }
}

impl App {
    pub fn mods_search(&mut self, append: bool) {
        if self.mods.ptype.is_empty() { self.mods.ptype = "mod".into(); }
        self.mods.gen += 1; self.mods.loading = true; self.mods.error = None;
        if !append { self.mods.offset = 0; }
        let (gen, offset, q, pt, mc) = (self.mods.gen, if append { self.mods.offset } else { 0 }, self.mods.query.clone(), self.mods.ptype.clone(), self.cfg.mc_version.clone());
        let ld: Vec<&'static str> = loaders::modrinth_loaders(&self.cfg.loader);
        let (tx, e) = (self.tx.clone(), self.egui.clone());
        std::thread::spawn(move || {
            let res = modrinth::search(&q, &pt, &mc, &ld, offset, 20);
            let _ = tx.send(Msg::ModsResult { gen, offset, res }); e.request_repaint();
        });
    }

    fn mod_install(&mut self, h: Hit) {
        if !self.start_job("mod") { return; }
        let ctx = self.make_ctx();
        let (tx, e) = (self.tx.clone(), self.egui.clone());
        let (cfg, gdir, mc_ver, ld) = (self.cfg.clone(), self.game_dir(), self.cfg.mc_version.clone(), loaders::modrinth_loaders(&self.cfg.loader));
        let (slug, title, pt, lang) = (h.slug.clone(), h.title.clone(), self.mods.ptype.clone(), self.lang);
        std::thread::spawn(move || {
            let _ = &cfg;
            if pt == "modpack" {
                let r = (|| -> Result<Instance, String> {
                    let root = archcore::paths::instances_root(&cfg.mc_path());
                    let info = modrinth::install_modpack_project(&ctx, &slug, &mc_ver, &root)?;
                    finish_pack(&ctx, &cfg, &info)
                })();
                let _ = tx.send(Msg::PackDone(r));
            } else {
                let inst = modrinth::Installer { ctx: &ctx, game_dir: gdir, mc: mc_ver.clone(), loaders: ld };
                let r = inst.install(&slug, &pt, true).map(|_| title.clone()).map_err(|e| if e.starts_with("NoBuild") { archcore::i18n::tf(lang, "mods_fail", &[("name", &title), ("ver", &mc_ver)]) } else { e });
                let _ = tx.send(Msg::ModDone(r));
            }
            e.request_repaint();
        });
    }

    fn import_pack(&mut self) {
        let files = platform::pick_files(&self.t("btn_import_pack"));
        let Some(f) = files.into_iter().find(|f| f.to_lowercase().ends_with(".mrpack")) else { return };
        if !self.start_job("pack") { return; }
        let ctx = self.make_ctx();
        let (tx, e, cfg) = (self.tx.clone(), self.egui.clone(), self.cfg.clone());
        std::thread::spawn(move || {
            let r = (|| { let root = archcore::paths::instances_root(&cfg.mc_path()); let info = modrinth::install_mrpack(&ctx, std::path::Path::new(&f), &root)?; finish_pack(&ctx, &cfg, &info) })();
            let _ = tx.send(Msg::PackDone(r)); e.request_repaint();
        });
    }

    pub fn page_mods(&mut self, ui: &mut Ui) {
        if self.mods.ptype.is_empty() { self.mods.ptype = "mod".into(); if self.mods.hits.is_empty() { self.mods_search(false); } }
        let items: Vec<(&str, String)> = ["mod", "resourcepack", "shader", "modpack"].iter().map(|k| (*k, self.t(&format!("type_{k}")))).collect();
        if let Some(t) = tabs(ui, "modtype", &items, &self.mods.ptype.clone()) { self.mods.ptype = t; self.mods.hits.clear(); self.mods_search(false); }
        // search row: the button width is measured first so the text field takes exactly the remaining space
        let btn_label = self.t("btn_search");
        let btn_w = button_small_width(ui, &btn_label, true);
        let field_w = (ui.available_width() - btn_w - ui.spacing().item_spacing.x).max(120.0);
        let hint = self.t("search_ph");
        let mut go = false;
        ui.horizontal(|ui| {
            let r = text_field(ui, &mut self.mods.query, &hint, field_w, false);
            go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button_small(ui, &btn_label, Some("search"), true, true).clicked() { go = true; }
        });
        if go { self.mods_search(false); }
        if self.cfg.loader == "vanilla" && self.mods.ptype == "mod" { label(ui, self.t("mods_vanilla"), 12.5, WARN, Weight::Medium); }
        let status = if self.mods.loading { self.t("mods_searching") } else if let Some(e) = &self.mods.error { self.tf("mods_error", &[("err", &friendly_error(self.lang, e))]) } else if self.mods.hits.is_empty() { self.tf("mods_empty", &[("ver", &self.cfg.mc_version)]) } else { self.tf("mods_found", &[("n", &self.mods.total.to_string()), ("ver", &self.cfg.mc_version)]) };
        muted(ui, status);
        let placeholder = match self.mods.ptype.as_str() { "resourcepack" => "layers", "shader" => "zap", "modpack" => "boxes", _ => "puzzle" };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.mods.ptype == "modpack" { self.installed_packs(ui); }
            let hits = self.mods.hits.clone();
            let mut act: Option<Hit> = None;
            let busy = self.busy.is_some();
            let (dl_label, web_tip) = (if self.mods.ptype == "modpack" { self.t("btn_install") } else { self.t("btn_download") }, self.t("btn_open_page"));
            for (i, h) in hits.iter().enumerate() {
                let thumb = self.thumb(h.image());
                let meta = format!("{} · {}", h.author, self.tf("downloads_n", &[("n", &fmt_num(h.downloads))]));
                let btns = [RowBtn { label: "", icon: "square-arrow-out-up-right", accent: false, enabled: true, tip: &web_tip }, RowBtn { label: &dl_label, icon: "download", accent: true, enabled: !busy, tip: "" }];
                match list_row(ui, i, thumb, placeholder, &h.title, &meta, &h.description, &btns) {
                    Some(0) => platform::open_url(&format!("https://modrinth.com/{}/{}", h.ptype, h.slug)),
                    Some(1) => act = Some(h.clone()),
                    _ => {}
                }
            }
            if let Some(h) = act { self.mod_install(h); }
            if !self.mods.loading && (self.mods.hits.len() as u64) < self.mods.total && !self.mods.hits.is_empty() && button_secondary(ui, &self.t("btn_load_more"), None, true).clicked() { self.mods_search(true); }
            ui.add_space(8.0);
        });
    }

    fn installed_packs(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            section_title(ui, &self.t("pack_installed"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if button_small(ui, &self.t("btn_import_pack"), Some("file-plus"), false, self.busy.is_none()).clicked() { self.import_pack(); } });
        });
        if self.cfg.instances.is_empty() { muted(ui, self.t("pack_none")); }
        let list = self.cfg.instances.clone();
        let busy = self.busy.is_some();
        let (play, open, del) = (self.t("btn_play"), self.t("btn_open_dir"), self.t("btn_delete"));
        for (n, i) in list.iter().enumerate() {
            let meta = self.tf("pack_loader", &[("loader", loaders::label(&i.loader)), ("ver", &i.mc_version)]);
            let btns = [RowBtn { label: "", icon: "trash-2", accent: false, enabled: true, tip: &del }, RowBtn { label: "", icon: "folder-open", accent: false, enabled: true, tip: &open }, RowBtn { label: &play, icon: "play", accent: true, enabled: !busy, tip: "" }];
            match list_row(ui, 1000 + n, ThumbView::Missing, "boxes", &i.name, &meta, "", &btns) {
                Some(0) => self.confirm = Some(Confirm::DeleteInstance(i.id.clone())),
                Some(1) => platform::open_path(std::path::Path::new(&i.dir)),
                Some(2) => self.play_instance(i.clone()),
                _ => {}
            }
        }
        ui.add_space(10.0);
    }

    pub fn _unused_mods(&self) { let _ = (java::required_major("1"), Level::Info); }
}


fn fmt_num(n: u64) -> String { if n >= 1_000_000 { format!("{:.1}M", n as f64 / 1e6) } else if n >= 1000 { format!("{:.1}K", n as f64 / 1e3) } else { n.to_string() } }

/// After a modpack is extracted: install the exact loader version and create the Instance.
fn finish_pack(ctx: &archcore::Ctx, cfg: &archcore::config::Config, info: &modrinth::PackInfo) -> Result<Instance, String> {
    let mut inst = modrinth::instance_from_pack(info);
    let mc = cfg.mc_path();
    let jv = if info.loader == "forge" || info.loader == "neoforge" { Some(java::ensure(ctx, &cfg.java_path, java::required_major(&info.mc_version))?) } else { None };
    let lv = if info.loader_version.is_empty() { None } else { Some(info.loader_version.as_str()) };
    inst.version_id = loaders::install_with(ctx, &mc, &info.loader, &info.mc_version, lv, jv.as_ref().map(|j| j.exe.as_path()))?;
    Ok(inst)
}
