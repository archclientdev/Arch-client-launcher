use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use archcore::config::Config;
use archcore::{platform, util, Level};
use eframe::egui::{self, Ui};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct FileItem { pub name: String, pub size: u64, pub is_dir: bool }

pub struct FilesState { pub cat: String, pub items: Vec<FileItem>, pub selected: HashSet<String>, pub dir: PathBuf }
impl Default for FilesState { fn default() -> Self { FilesState { cat: "mods".into(), items: vec![], selected: HashSet::new(), dir: PathBuf::new() } } }

const CATS: &[(&str, &[&str])] = &[("mods", &[".jar"]), ("resourcepacks", &[".zip", "/"]), ("shaderpacks", &[".zip", "/"]), ("schematics", &[".litematic", ".schem", ".nbt", ".schematic"])];

impl FilesState {
    pub fn reload(&mut self, _cfg: &Config, game_dir: &Path) {
        self.dir = game_dir.join(&self.cat);
        let exts = CATS.iter().find(|c| c.0 == self.cat).map(|c| c.1).unwrap_or(&[".jar"]);
        self.items = archcore::modrinth::scan_folder(&self.dir, exts).into_iter().map(|(name, size, _)| { let is_dir = self.dir.join(&name).is_dir(); FileItem { name, size, is_dir } }).collect();
        self.selected.retain(|s| self.items.iter().any(|i| &i.name == s));
    }
}

impl App {
    pub fn page_files(&mut self, ui: &mut Ui) {
        let tabs_items: Vec<(&str, String)> = CATS.iter().map(|c| (c.0, self.t(&format!("cat_{}", c.0)))).collect();
        if let Some(c) = tabs(ui, "filecat", &tabs_items, &self.files.cat.clone()) { self.files.cat = c; self.reload_files(); }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            muted(ui, format!("{}: {}", self.t("files_dir"), self.files.dir.display()));
        });
        ui.horizontal_wrapped(|ui| {
            if button_small(ui, &self.t("btn_open_dir"), Some("folder-open"), false, true).clicked() { let _ = std::fs::create_dir_all(&self.files.dir); platform::open_path(&self.files.dir); }
            if button_small(ui, &self.t("btn_refresh"), Some("refresh-cw"), false, true).clicked() { self.reload_files(); }
            if button_small(ui, &self.t("btn_add_file"), Some("file-plus"), false, true).clicked() { self.add_files(); }
            if button_small(ui, &self.t("btn_change_dir"), Some("hard-drive"), false, true).clicked() {
                if let Some(d) = platform::pick_folder(&self.t("btn_change_dir")) { self.cfg.mc_dir = d; self.save_cfg(); self.refresh_installed(); self.reload_files(); }
            }
            let n = self.files.selected.len();
            if button_small(ui, &format!("{} ({n})", self.t("btn_delete")), Some("trash-2"), false, n > 0).clicked() {
                let v: Vec<PathBuf> = self.files.selected.iter().map(|s| self.files.dir.join(s)).collect();
                self.confirm = Some(Confirm::DeleteFiles(v));
            }
        });
        muted(ui, self.tf("files_count", &[("n", &self.files.items.len().to_string())]));
        ui.add_space(4.0);
        card(ui, 6.0, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if self.files.items.is_empty() { ui.add_space(24.0); ui.vertical_centered(|ui| muted(ui, self.t("files_empty"))); return; }
                let mut toggle: Option<usize> = None;
                let mut sel_changes: Vec<(String, bool)> = vec![];
                let rows: Vec<(String, u64, bool)> = self.files.items.iter().map(|i| (i.name.clone(), i.size, i.is_dir)).collect();
                let is_mods = self.files.cat == "mods";
                let (l_en, l_dis) = (self.t("btn_enable"), self.t("btn_disable"));
                for (i, (name, size, is_dir)) in rows.iter().enumerate() {
                    let disabled = name.to_lowercase().ends_with(".disabled");
                    ui.horizontal(|ui| {
                        let mut sel = self.files.selected.contains(name);
                        if ui.checkbox(&mut sel, "").changed() { sel_changes.push((name.clone(), sel)); }
                        label(ui, name, 13.5, if disabled { FAINT } else { TEXT }, Weight::Regular);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_mods && !*is_dir {
                                let l = if disabled { &l_en } else { &l_dis };
                                if button_small(ui, l, None, false, true).clicked() { toggle = Some(i); }
                            }
                            if !*is_dir { muted(ui, util::human_size(*size)); }
                        });
                    });
                }
                for (n, on) in sel_changes { if on { self.files.selected.insert(n); } else { self.files.selected.remove(&n); } }
                if let Some(i) = toggle {
                    let n = self.files.items[i].name.clone();
                    let new = if let Some(s) = n.strip_suffix(".disabled") { s.to_string() } else { format!("{n}.disabled") };
                    let _ = std::fs::rename(self.files.dir.join(&n), self.files.dir.join(&new));
                    self.reload_files();
                }
            });
        });
    }

    fn add_files(&mut self) {
        let picked = platform::pick_files(&self.t("btn_add_file"));
        let _ = std::fs::create_dir_all(&self.files.dir);
        let mut n = 0;
        for p in picked {
            let src = PathBuf::from(&p);
            let Some(name) = src.file_name().and_then(|n| n.to_str()).and_then(archcore::secure::safe_file_name) else { continue };
            if std::fs::copy(&src, self.files.dir.join(name)).is_ok() { n += 1; }
        }
        if n > 0 { let m = self.tf("added_n", &[("n", &n.to_string())]); self.toast(m, Level::Ok); }
        self.reload_files();
    }
}
