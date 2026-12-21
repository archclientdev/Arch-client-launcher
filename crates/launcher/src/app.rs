//! Application state, the UI loop, background jobs (install/launch) and the window frame.
use crate::anim;
use crate::theme::*;
use crate::widgets::*;
use archcore::config::{Config, Instance};
use archcore::i18n::{self, Lang};
use archcore::{auth, java, launch, loaders, mojang, platform, Ctx, Level};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Rounding, Sense, Stroke, TextureHandle};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Home, Files, Mods, Optimize, Browser, Console, Settings }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Ready, Busy, Error }

#[derive(Clone, PartialEq)]
pub enum JavaUi { Unchecked, Checking, Ok(u32), Missing(u32), Old(u32, u32), Installing, Fail }

#[derive(Clone, Default)]
pub struct SysInfo { pub gpu: String, pub session: String, pub cores: usize, pub governor: String, pub os: String, pub arch: String, pub total_mb: u64, pub avail_mb: u64 }

/// State of a thumbnail request. Times are egui seconds.
pub enum ThumbState { Loading, Ready(TextureHandle, f64), Failed(f64) }

pub struct Toast { pub text: String, pub level: Level, pub born: f64 }

pub struct Game { pub child: std::process::Child, pub name: String, pub acc: String, pub log: PathBuf, pub pos: u64, pub restore: Option<String>, pub started: Instant }

pub enum Msg {
    Log(Level, String), Progress(u64, u64), Toast(String, Level), Sound(&'static str),
    Versions(Result<Vec<String>, String>, String), Java(JavaUi), SysInfo(SysInfo), Ram(u64, u64),
    JobDone(Result<String, String>), GameStarted(Box<launch::Started>, String, String),
    AccountUpdate { id: String, name: String, uuid: String, refresh: String }, AccountExpired(String),
    Installed(Option<String>), Thumb(String, Option<egui::ColorImage>),
    ModsResult { gen: u64, offset: u32, res: Result<(Vec<archcore::modrinth::Hit>, u64), String> },
    LoginUrl(String), LoginDone(Result<auth::McSession, String>),
    PackDone(Result<Instance, String>), ModDone(Result<String, String>),
}

pub struct App {
    pub cfg: Config, pub lang: Lang, pub page: Page, pub prev_page: Page, pub page_t: f64,
    pub tx: Sender<Msg>, pub rx: Receiver<Msg>, pub egui: egui::Context,
    pub versions: Vec<String>, pub versions_key: String, pub versions_loading: bool,
    pub installed: Option<String>, pub java: JavaUi, pub sys: SysInfo,
    pub busy: Option<String>, pub progress: Option<(u64, u64)>, pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>, pub status: Kind,
    pub games: Vec<Game>, pub console: VecDeque<(Level, String)>, pub toasts: Vec<Toast>,
    pub logo: Option<(TextureHandle, [f32; 2])>, pub thumbs: HashMap<String, ThumbState>, pub thumb_tx: Sender<String>, pub page_dir: i32,
    pub sound: archcore::sound::Sound, pub translucent: bool, pub pack_dir_hint: Option<PathBuf>,
    pub files: crate::pages::files::FilesState, pub mods: crate::pages::mods::ModsState, pub optimize: crate::pages::optimize::OptState,
    pub browser: crate::pages::browser::BrowserState, pub settings: crate::pages::settings::SettingsState, pub confirm: Option<Confirm>,
    pub last_ram_warn: Instant,
}

pub enum Confirm { DeleteFiles(Vec<PathBuf>), RemoveAccount(String), DeleteInstance(String) }

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, translucent: bool) -> App {
        setup_ctx(&cc.egui_ctx);
        let mut cfg = Config::load();
        let detected = if cfg.lang_detected.is_empty() { i18n::detect().code().to_string() } else { cfg.lang_detected.clone() };
        if cfg.lang_detected != detected { cfg.lang_detected = detected.clone(); let _ = cfg.save(); }
        let lang = i18n::resolve(&cfg.lang, &detected);
        let sound = archcore::sound::Sound::new(cfg.sound, cfg.sound_volume);
        init_sound(sound.clone());
        let (tx, rx) = channel();
        let thumb_tx = crate::thumbs::start(tx.clone(), cc.egui_ctx.clone());
        let logo = crate::icons::load_png(&cc.egui_ctx, "logo", include_bytes!("../../../assets/img/logo.png"));
        let mut app = App {
            cfg, lang, page: Page::Home, prev_page: Page::Home, page_t: -10.0, tx, rx, egui: cc.egui_ctx.clone(),
            versions: vec![], versions_key: String::new(), versions_loading: false, installed: None, java: JavaUi::Unchecked, sys: SysInfo::default(),
            busy: None, progress: None, cancel: None, status: Kind::Ready, games: vec![], console: VecDeque::new(), toasts: vec![],
            logo, thumbs: HashMap::new(), thumb_tx, page_dir: 0, sound, translucent, pack_dir_hint: None,
            files: Default::default(), mods: Default::default(), optimize: Default::default(), browser: Default::default(), settings: Default::default(),
            confirm: None, last_ram_warn: Instant::now() - Duration::from_secs(60),
        };
        app.log(Level::Info, format!("Arch Client {} · {} · {}", archcore::paths::APP_VERSION, platform::os_label(), platform::arch_label()));
        app.refresh_versions();
        app.refresh_installed();
        app.spawn_sysinfo();
        app.check_java();
        app.optimize.on_start(&app.cfg);
        app.settings.on_start(&app.cfg);
        app.browser.reload();
        app
    }

    pub fn t(&self, key: &str) -> String { i18n::t(self.lang, key).to_string() }
    pub fn tf(&self, key: &str, a: &[(&str, &str)]) -> String { i18n::tf(self.lang, key, a) }
    pub fn log(&mut self, l: Level, m: impl Into<String>) {
        self.console.push_back((l, m.into()));
        while self.console.len() > 4000 { self.console.pop_front(); }
    }
    pub fn toast(&mut self, text: impl Into<String>, level: Level) {
        let t = self.egui.input(|i| i.time);
        self.toasts.push(Toast { text: text.into(), level, born: t });
        if self.toasts.len() > 4 { self.toasts.remove(0); }
        snd(match level { Level::Error => "error", Level::Ok => "success", Level::Warn => "notify", _ => "notify" });
    }
    pub fn save_cfg(&mut self) { if let Err(e) = self.cfg.save() { self.log(Level::Error, format!("Could not save the configuration: {e}")); } }
    pub fn loader_label(&self) -> &'static str { loaders::label(&self.cfg.loader) }
    pub fn mc_path(&self) -> PathBuf { self.cfg.mc_path() }

    /// Game directory in effect for the selected loader/version.
    pub fn game_dir(&self) -> PathBuf {
        if self.cfg.isolate { self.mc_path().join("instances").join(format!("{}-{}", self.cfg.loader, self.cfg.mc_version)) } else { self.mc_path() }
    }

    pub fn make_ctx(&mut self) -> Ctx {
        let (t1, t2) = (self.tx.clone(), self.tx.clone());
        let (e1, e2) = (self.egui.clone(), self.egui.clone());
        let ctx = Ctx::new(move |l, m| { let _ = t1.send(Msg::Log(l, m.to_string())); e1.request_repaint(); }, move |d, t| { let _ = t2.send(Msg::Progress(d, t)); e2.request_repaint(); });
        self.cancel = Some(ctx.cancel.clone());
        ctx
    }

    pub fn refresh_installed(&mut self) {
        let (mc, l, v) = (self.mc_path(), self.cfg.loader.clone(), self.cfg.mc_version.clone());
        self.installed = loaders::find_installed(&mc, &l, &v);
    }

    pub fn need_java_major(&self) -> u32 {
        match &self.installed { Some(id) => loaders::java_for_installed(&self.mc_path(), id).unwrap_or_else(|| java::required_major(&self.cfg.mc_version)), None => java::required_major(&self.cfg.mc_version) }
    }

    pub fn refresh_versions(&mut self) {
        let key = format!("{}|{}", self.cfg.loader, self.cfg.ver_kind);
        if self.versions_loading { return; }
        self.versions_loading = true;
        let (tx, e, l, k) = (self.tx.clone(), self.egui.clone(), self.cfg.loader.clone(), self.cfg.ver_kind.clone());
        std::thread::spawn(move || { let r = loaders::list_versions(&l, &k); let _ = tx.send(Msg::Versions(r, key)); e.request_repaint(); });
    }

    pub fn check_java(&mut self) {
        self.java = JavaUi::Checking;
        let need = self.need_java_major();
        let (tx, e, p) = (self.tx.clone(), self.egui.clone(), self.cfg.java_path.clone());
        std::thread::spawn(move || {
            let r = match java::find_any(&p, need) {
                Some(j) => JavaUi::Ok(j.major),
                None => match java::candidates(&p, need).into_iter().find_map(|c| java::probe(&c)) { Some(j) => JavaUi::Old(j.major, need), None => JavaUi::Missing(need) },
            };
            let _ = tx.send(Msg::Java(r)); e.request_repaint();
        });
    }

    fn spawn_sysinfo(&mut self) {
        let (tx, e) = (self.tx.clone(), self.egui.clone());
        std::thread::spawn(move || {
            let (total, avail) = (platform::total_ram_mb(), platform::available_ram_mb());
            let _ = tx.send(Msg::SysInfo(SysInfo { gpu: platform::gpu_label(), session: platform::session_type(), cores: platform::cpu_cores(), governor: platform::cpu_governor().unwrap_or_default(), os: platform::os_label(), arch: platform::arch_label().into(), total_mb: total, avail_mb: avail }));
            e.request_repaint();
            loop { std::thread::sleep(Duration::from_secs(6)); if tx.send(Msg::Ram(platform::total_ram_mb(), platform::available_ram_mb())).is_err() { break; } e.request_repaint(); }
        });
    }

    pub fn set_page(&mut self, p: Page) {
        if p != self.page { self.page_dir = if page_index(p) >= page_index(self.page) { 1 } else { -1 }; self.prev_page = self.page; self.page = p; self.page_t = self.egui.input(|i| i.time); anim::reset_enter(&self.egui); }
        if p == Page::Files { self.reload_files(); }
        if p == Page::Mods { self.mods.on_open(); if self.mods.hits.is_empty() && !self.mods.loading { self.mods_search(false); } }
        if p == Page::Browser { self.browser.reload(); }
    }

    pub fn open_url(&mut self, url: &str) { platform::open_url(url); }

    // ------------------------------------------------------------ background jobs
    pub fn start_job(&mut self, name: &str) -> bool {
        if self.busy.is_some() { let m = self.t("busy_wait"); self.toast(m, Level::Warn); return false; }
        self.busy = Some(name.to_string()); self.status = Kind::Busy; self.progress = None; true
    }

    pub fn do_install(&mut self, then_play: bool) {
        if !self.start_job("install") { return; }
        let ctx = self.make_ctx();
        let (cfg, tx, e, acc) = (self.cfg.clone(), self.tx.clone(), self.egui.clone(), self.cfg.active().map(|a| a.id.clone()).unwrap_or_default());
        let lang = self.lang;
        let inst: Option<Instance> = None;
        std::thread::spawn(move || {
            let r = job_launch(&ctx, &tx, &cfg, &acc, inst, then_play, lang);
            let _ = tx.send(Msg::JobDone(r)); e.request_repaint();
        });
    }

    pub fn play_instance(&mut self, inst: Instance) {
        if !self.start_job("launch") { return; }
        let ctx = self.make_ctx();
        let (cfg, tx, e, acc) = (self.cfg.clone(), self.tx.clone(), self.egui.clone(), self.cfg.active().map(|a| a.id.clone()).unwrap_or_default());
        let lang = self.lang;
        std::thread::spawn(move || {
            let r = job_launch(&ctx, &tx, &cfg, &acc, Some(inst), true, lang);
            let _ = tx.send(Msg::JobDone(r)); e.request_repaint();
        });
    }

    pub fn play(&mut self) {
        // Warn when the same account is already running or RAM is low (like the Python version)
        if let Some(a) = self.cfg.active() {
            if self.games.iter().any(|g| g.acc == a.id) { let m = self.tf("acc_dup", &[("name", &a.name)]); self.toast(m, Level::Warn); }
        }
        let avail = platform::available_ram_mb();
        let need = self.cfg.ram_mb as u64;
        if !self.games.is_empty() && avail > 0 && avail < need && self.last_ram_warn.elapsed().as_secs() > 20 {
            self.last_ram_warn = Instant::now();
            let m = self.tf("low_ram_multi", &[("avail", &avail.to_string()), ("need", &need.to_string())]); self.toast(m, Level::Warn);
        }
        self.do_install(true);
    }

    pub fn handle_msgs(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(l, s) => self.log(l, s),
                Msg::Progress(d, t) => self.progress = Some((d, t)),
                Msg::Toast(s, l) => self.toast(s, l),
                Msg::Sound(n) => snd(n),
                Msg::Versions(r, key) => {
                    self.versions_loading = false;
                    match r { Ok(v) => { self.versions = v; self.versions_key = key.clone();
                        if key == format!("{}|{}", self.cfg.loader, self.cfg.ver_kind) && !self.versions.is_empty() && !self.versions.contains(&self.cfg.mc_version) && self.cfg.loader != "vanilla" {
                            let first = self.versions[0].clone(); self.cfg.mc_version = first.clone(); self.save_cfg(); self.refresh_installed(); self.check_java();
                            let m = self.tf("ver_changed", &[("ver", &first)]); self.toast(m, Level::Info);
                        } } Err(e) => { if self.versions.is_empty() { self.versions = FALLBACK_VERSIONS.iter().map(|s| s.to_string()).collect(); } self.log(Level::Warn, format!("Version list: {e}")); } }
                    if key != format!("{}|{}", self.cfg.loader, self.cfg.ver_kind) { self.refresh_versions(); }
                }
                Msg::Java(j) => self.java = j,
                Msg::SysInfo(s) => self.sys = s,
                Msg::Ram(t, a) => { self.sys.total_mb = t; self.sys.avail_mb = a; }
                Msg::Installed(v) => self.installed = v,
                Msg::JobDone(r) => {
                    self.busy = None; self.progress = None; self.cancel = None;
                    self.refresh_installed(); self.check_java();
                    match r {
                        Ok(s) => { self.status = Kind::Ready; if !s.is_empty() { self.toast(s, Level::Ok); } }
                        Err(e) if e == "cancelled" => { self.status = Kind::Ready; }
                        Err(e) => { self.status = Kind::Error; let path = archcore::util::write_error_log("Job failed", &e); self.log(Level::Error, e.clone()); if let Some(p) = path { self.log(Level::Dim, format!("Written: {}", p.display())); } let msg = friendly_error(self.lang, &e); self.toast(msg, Level::Error); }
                    }
                }
                Msg::GameStarted(st, name, acc) => {
                    let st = *st;
                    self.log(Level::Ok, format!("Game started: {name}"));
                    self.log(Level::Dim, st.command_preview.clone());
                    self.games.push(Game { child: st.child, name, acc, log: st.log_path, pos: 0, restore: st.power_restore, started: Instant::now() });
                    snd("launch");
                    if self.cfg.minimize_on_launch { self.egui.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                }
                Msg::AccountUpdate { id, name, uuid, refresh } => {
                    if let Some(a) = self.cfg.account_mut(&id) { a.name = name; a.uuid = Some(uuid); if !refresh.is_empty() { a.refresh = Some(refresh); } a.expired = false; }
                    self.save_cfg();
                }
                Msg::AccountExpired(id) => { let mut nm = String::new(); if let Some(a) = self.cfg.account_mut(&id) { a.expired = true; nm = a.name.clone(); } if !nm.is_empty() { let m = self.tf("acc_expired", &[("name", &nm)]); self.save_cfg(); self.toast(m, Level::Warn); } }
                Msg::Thumb(url, img) => {
                    let now = self.egui.input(|i| i.time);
                    let st = match img { Some(i) => ThumbState::Ready(self.egui.load_texture(format!("thumb-{url}"), i, egui::TextureOptions::LINEAR), now), None => ThumbState::Failed(now) };
                    self.thumbs.insert(url, st);
                }
                Msg::ModsResult { gen, offset, res } => self.mods.on_result(gen, offset, res),
                Msg::LoginUrl(u) => { self.settings.login_url = Some(u.clone()); platform::open_url(&u); }
                Msg::LoginDone(r) => self.on_login_done(r),
                Msg::PackDone(r) => self.on_pack_done(r),
                Msg::ModDone(r) => self.on_mod_done(r),
            }
        }
    }

    fn poll_games(&mut self) {
        let mut ended: Vec<(usize, Option<i32>)> = vec![];
        let mut lines: Vec<String> = vec![];
        for (i, g) in self.games.iter_mut().enumerate() {
            for l in launch::read_new_log(&g.log, &mut g.pos).into_iter().take(400) { lines.push(format!("[{}] {l}", g.name)); }
            if let Ok(Some(st)) = g.child.try_wait() {
                for l in launch::read_new_log(&g.log, &mut g.pos).into_iter().take(400) { lines.push(format!("[{}] {l}", g.name)); }
                ended.push((i, st.code()));
            }
        }
        for l in lines { let lvl = if l.contains("ERROR") || l.contains("Exception") { Level::Error } else if l.contains("WARN") { Level::Warn } else { Level::Dim }; self.log(lvl, l); }
        for (i, code) in ended.into_iter().rev() {
            let g = self.games.remove(i);
            if let Some(r) = &g.restore { launch::restore_power_plan(r); }
            if code == Some(0) { let m = self.t("game_closed"); self.toast(m, Level::Info); }
            else {
                let c = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
                let m = self.tf("game_crash", &[("code", &c)]);
                let tail: Vec<String> = self.console.iter().rev().take(60).map(|(_, s)| s.clone()).collect::<Vec<_>>().into_iter().rev().collect();
                let p = archcore::util::write_error_log(&format!("Game exited with code {c}"), &tail.join("\n"));
                if let Some(p) = p { self.log(Level::Dim, format!("Written: {}", p.display())); }
                self.toast(m, Level::Error);
            }
            if self.cfg.minimize_on_launch && self.games.is_empty() { self.egui.send_viewport_cmd(egui::ViewportCommand::Minimized(false)); }
        }
        if !self.games.is_empty() { self.egui.request_repaint_after(Duration::from_millis(400)); }
    }

    /// Returns what to draw for a thumbnail and queues the download the first time it is seen.
    /// Failed downloads are retried after 45 seconds so a flaky connection does not leave permanent gaps.
    pub fn thumb(&mut self, url: &str) -> ThumbView {
        if url.is_empty() { return ThumbView::Missing; }
        let now = self.egui.input(|i| i.time);
        match self.thumbs.get(url) {
            Some(ThumbState::Ready(t, since)) => return ThumbView::Ready(t.id(), anim::out_cubic((((now - since) / 0.3) as f32).clamp(0.0, 1.0))),
            Some(ThumbState::Loading) => return ThumbView::Loading,
            Some(ThumbState::Failed(t)) if now - t < 45.0 => return ThumbView::Missing,
            _ => {}
        }
        self.thumbs.insert(url.to_string(), ThumbState::Loading);
        let _ = self.thumb_tx.send(url.to_string());
        ThumbView::Loading
    }

    fn on_login_done(&mut self, r: Result<auth::McSession, String>) {
        self.settings.login_url = None; self.settings.logging_in = false;
        match r {
            Ok(s) => {
                let cid = self.cfg.azure_client_id.trim().to_string();
                if let Some(a) = self.cfg.accounts.iter_mut().find(|a| a.is_ms() && a.uuid.as_deref() == Some(&s.uuid)) { a.name = s.name.clone(); a.refresh = Some(s.refresh_token.clone()); a.client = Some(cid); a.expired = false; let id = a.id.clone(); self.cfg.active_account = id; }
                else { let id = archcore::config::new_account_id(); self.cfg.accounts.push(archcore::config::Account { id: id.clone(), kind: "microsoft".into(), name: s.name.clone(), uuid: Some(s.uuid.clone()), refresh: Some(s.refresh_token.clone()), client: Some(cid), expired: false }); self.cfg.active_account = id; }
                self.cfg.username = s.name.clone(); self.save_cfg();
                let m = self.tf("login_ok", &[("name", &s.name)]); self.toast(m, Level::Ok);
            }
            Err(e) => { let m = friendly_error(self.lang, &e); self.log(Level::Error, e); self.toast(m, Level::Error); }
        }
    }

    fn on_pack_done(&mut self, r: Result<Instance, String>) {
        self.busy = None; self.progress = None; self.status = Kind::Ready;
        match r {
            Ok(i) => { let m = self.tf("pack_done", &[("name", &i.name)]); self.cfg.instances.push(i); self.save_cfg(); self.toast(m, Level::Ok); }
            Err(e) if e == "cancelled" => {}
            Err(e) => { self.status = Kind::Error; let m = friendly_error(self.lang, &e); self.log(Level::Error, e); self.toast(m, Level::Error); }
        }
    }

    fn on_mod_done(&mut self, r: Result<String, String>) {
        self.busy = None; self.progress = None; self.status = Kind::Ready;
        match r {
            Ok(s) => { let m = self.tf("mods_done", &[("name", &s)]); self.toast(m, Level::Ok); self.reload_files(); }
            Err(e) => { self.status = Kind::Error; let m = friendly_error(self.lang, &e); self.log(Level::Error, e); self.toast(m, Level::Error); }
        }
    }
}

fn page_index(p: Page) -> i32 { match p { Page::Home => 0, Page::Files => 1, Page::Mods => 2, Page::Optimize => 3, Page::Browser => 4, Page::Console => 5, Page::Settings => 6 } }

pub const FALLBACK_VERSIONS: &[&str] = &["1.21.11", "1.21.10", "1.21.8", "1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.19.2", "1.18.2", "1.17.1", "1.16.5", "1.12.2", "1.8.9"];

pub fn setup_ctx(ctx: &egui::Context) { crate::theme::setup(ctx); }

/// Turns technical errors into friendly text per language; unknown errors are kept verbatim so users can report them.
pub fn friendly_error(lang: Lang, e: &str) -> String {
    let t = |k: &str| i18n::t(lang, k).to_string();
    if e.starts_with("AccountNotOwnMinecraft") { return t("login_no_game"); }
    if e.starts_with("AzureAppNotPermitted") { return t("login_app_denied"); }
    if e.starts_with("NoXboxAccount") { return t("login_no_xbox"); }
    if e.starts_with("ChildAccount") { return t("login_child"); }
    if e.starts_with("LoginTimeout") { return t("login_timeout"); }
    if e.starts_with("NeedClientId") { return t("login_need_id"); }
    if let Some(r) = e.strip_prefix("UnsupportedVersion: ") { let (l, v) = r.rsplit_once(' ').unwrap_or((r, "")); return i18n::tf(lang, "loader_unsupported", &[("loader", l), ("ver", v)]); }
    if e.contains("NoBuild") { return i18n::tf(lang, "mods_fail", &[("name", e.rsplit(": ").next().unwrap_or("")), ("ver", "")]); }
    if archcore::net::is_network_error(e) { return t("mods_offline"); }
    let short: String = e.chars().take(140).collect();
    i18n::tf(lang, "login_failed", &[("err", &short)])
}

/// Whole flow: account → install version/loader (if missing) → Java → launch.
fn job_launch(ctx: &Ctx, tx: &Sender<Msg>, cfg: &Config, acc_id: &str, inst: Option<Instance>, play: bool, lang: Lang) -> Result<String, String> {
    let mc = cfg.mc_path();
    let acc = cfg.account(acc_id).or_else(|| cfg.active()).cloned().ok_or("No account available")?;
    let (loader, ver) = match &inst { Some(i) => (i.loader.clone(), i.mc_version.clone()), None => (cfg.loader.clone(), cfg.mc_version.clone()) };
    // 1) version + loader
    let mut vid = match &inst { Some(i) if !i.version_id.is_empty() && mojang::version_json_path(&mc, &i.version_id).is_file() => Some(i.version_id.clone()), _ => loaders::find_installed(&mc, &loader, &ver) };
    if vid.is_none() || !archcore::mojang::client_jar_path(&mc, vid.as_deref().unwrap()).is_file() {
        ctx.info(format!("Installing {} {ver}", loaders::label(&loader)));
        let jv = if loader == "forge" || loader == "neoforge" { Some(java::ensure(ctx, &cfg.java_path, java::required_major(&ver))?) } else { None };
        let lv = inst.as_ref().map(|i| i.loader_version.clone()).filter(|v| !v.is_empty());
        vid = Some(loaders::install_with(ctx, &mc, &loader, &ver, lv.as_deref(), jv.as_ref().map(|j| j.exe.as_path()))?);
        let _ = tx.send(Msg::Installed(vid.clone()));
    } else {
        // make sure libraries/assets are complete (they may have been deleted by hand)
        mojang::install_files(ctx, &mc, vid.as_deref().unwrap(), &mojang::Features::default())?;
    }
    let vid = vid.unwrap();
    if !play { return Ok(i18n::tf(lang, "loader_ok", &[("loader", loaders::label(&loader))])); }
    // 2) Java
    let need = loaders::java_for_installed(&mc, &vid).unwrap_or_else(|| java::required_major(&ver));
    let jv = java::ensure(ctx, &cfg.java_path, need)?;
    // 3) token
    let (name, uuid, token, ms) = if acc.is_ms() {
        let cid = acc.client.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| cfg.azure_client_id.clone());
        let rt = acc.refresh.clone().filter(|_| !acc.expired).ok_or("InvalidRefreshToken")?;
        match auth::refresh(&cid, &rt) {
            Ok(s) => { let _ = tx.send(Msg::AccountUpdate { id: acc.id.clone(), name: s.name.clone(), uuid: s.uuid.clone(), refresh: s.refresh_token.clone() }); (s.name, dashed(&s.uuid), s.access_token, true) }
            Err(e) if e == "InvalidRefreshToken" => { let _ = tx.send(Msg::AccountExpired(acc.id.clone())); return Err("cancelled".into()); }
            Err(e) => return Err(i18n::tf(lang, "acc_refresh_fail", &[("name", &acc.name), ("err", &e)])),
        }
    } else { (acc.name.clone(), auth::offline_uuid(&acc.name), "0".to_string(), false) };
    // 4) game folder + launch
    let gdir = match &inst { Some(i) => PathBuf::from(&i.dir), None => if cfg.isolate { mc.join("instances").join(format!("{loader}-{ver}")) } else { mc.clone() } };
    let ga = launch::GameAuth { name: name.clone(), uuid, token, microsoft: ms };
    let started = launch::start(ctx, cfg, &vid, &gdir, &jv, &ga, cfg.ram_mb, mojang::Features::default())?;
    let _ = tx.send(Msg::GameStarted(Box::new(started), name, acc.id.clone()));
    Ok(String::new())
}

fn dashed(u: &str) -> String {
    if u.len() == 32 && !u.contains('-') { format!("{}-{}-{}-{}-{}", &u[0..8], &u[8..12], &u[12..16], &u[16..20], &u[20..32]) } else { u.to_string() }
}

// ------------------------------------------------------------------ UI loop
impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { [0.0, 0.0, 0.0, 0.0] }

    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.handle_msgs();
        self.poll_games();
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| now - t.born < 4.6);
        if !self.toasts.is_empty() { ctx.request_repaint_after(Duration::from_millis(33)); }

        let full = ctx.screen_rect();
        let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        let rounding = if self.translucent && !maximized { 16.0 } else { 0.0 };
        paint_window_bg(ctx, full, rounding, self.cfg.glass_opacity, self.translucent, self.cfg.bg_anim);

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let sidebar_w = 76.0;
            let side = Rect::from_min_size(full.min, vec2(sidebar_w, full.height()));
            let head = Rect::from_min_max(pos2(full.left() + sidebar_w, full.top()), pos2(full.right(), full.top() + 78.0));
            let body = Rect::from_min_max(pos2(full.left() + sidebar_w, head.bottom()), full.max).shrink2(vec2(26.0, 0.0));
            ui.allocate_ui_at_rect(side, |ui| self.sidebar(ui));
            ui.allocate_ui_at_rect(head, |ui| self.header(ui, maximized));
            self.page_area(ctx, body);
        });

        self.paint_toasts(ctx);
        self.dialogs(ctx);
        if !maximized { window_resize_edges(ctx, full); }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_cfg();
        for g in &self.games { if let Some(r) = &g.restore { launch::restore_power_plan(r); } }
    }
}

fn paint_window_bg(ctx: &egui::Context, rect: Rect, rounding: f32, opacity: u32, translucent: bool, anim: bool) {
    let a = if translucent { (opacity.clamp(55, 100) as f32 / 100.0 * 255.0) as u8 } else { 255 };
    let af = a as f32 / 255.0;
    let top = with_alpha(BG_TOP, af);
    let bot = with_alpha(BG_BOTTOM, af);
    let painter = ctx.layer_painter(egui::LayerId::background());
    // Rounded rectangle with a vertical gradient: a triangle fan from the centre, vertex colour by y coordinate.
    let mut pts: Vec<egui::Pos2> = vec![];
    if rounding > 0.0 {
        let r = rounding;
        for (cx, cy, a0) in [(rect.right() - r, rect.top() + r, -90.0f32), (rect.right() - r, rect.bottom() - r, 0.0), (rect.left() + r, rect.bottom() - r, 90.0), (rect.left() + r, rect.top() + r, 180.0)] {
            for k in 0..=8 { let ang = (a0 + k as f32 * 90.0 / 8.0).to_radians(); pts.push(pos2(cx + r * ang.cos(), cy + r * ang.sin())); }
        }
    } else { pts = vec![rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()]; }
    let mut mesh = egui::Mesh::default();
    let c = rect.center();
    let col_at = |y: f32| lerp(top, bot, ((y - rect.top()) / rect.height()).clamp(0.0, 1.0));
    mesh.colored_vertex(c, col_at(c.y));
    for p in &pts { mesh.colored_vertex(*p, col_at(p.y)); }
    for i in 0..pts.len() { mesh.add_triangle(0, 1 + i as u32, 1 + ((i + 1) % pts.len()) as u32); }
    painter.add(egui::Shape::mesh(mesh));
    // a very faint blue glow in the top-right corner that drifts slowly when the animated background is on
    let t = if anim { ctx.input(|i| i.time) as f32 } else { 0.0 };
    let glow_c = pos2(rect.right() - 120.0 + (t * 0.25).sin() * 30.0, rect.top() + 80.0 + (t * 0.2).cos() * 20.0);
    for (i, rad) in [260.0f32, 190.0, 120.0].iter().enumerate() { painter.circle_filled(glow_c, *rad, with_alpha(ACCENT, 0.012 + 0.006 * i as f32)); }
    painter.rect_stroke(rect.shrink(0.5), Rounding::same(rounding), Stroke::new(1.0, white(0.09)));
    if anim { ctx.request_repaint_after(Duration::from_millis(66)); }
}

fn window_resize_edges(ctx: &egui::Context, full: Rect) {
    use egui::viewport::ResizeDirection as D;
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let m = 6.0;
    let (l, r, t, b) = (p.x < full.left() + m, p.x > full.right() - m, p.y < full.top() + m, p.y > full.bottom() - m);
    let dir = match (l, r, t, b) { (true, _, true, _) => Some(D::NorthWest), (_, true, true, _) => Some(D::NorthEast), (true, _, _, true) => Some(D::SouthWest), (_, true, _, true) => Some(D::SouthEast), (true, ..) => Some(D::West), (_, true, ..) => Some(D::East), (_, _, true, _) => Some(D::North), (_, _, _, true) => Some(D::South), _ => None };
    if let Some(d) = dir {
        ctx.set_cursor_icon(match d { D::North | D::South => egui::CursorIcon::ResizeVertical, D::East | D::West => egui::CursorIcon::ResizeHorizontal, D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe, _ => egui::CursorIcon::ResizeNeSw });
        if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d)); }
    }
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let mut y = rect.top() + 18.0;
        if let Some((tex, size)) = &self.logo {
            let h = 36.0; let w = h * size[0] / size[1];
            ui.painter().image(tex.id(), Rect::from_min_size(pos2(rect.center().x - w / 2.0, y), vec2(w, h)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        y += 64.0;
        let items = [(Page::Home, "house", "nav_home"), (Page::Files, "folder", "nav_files"), (Page::Mods, "puzzle", "nav_mods"), (Page::Optimize, "zap", "nav_optimize"), (Page::Browser, "globe", "nav_browser"), (Page::Console, "terminal", "nav_console")];
        for (p, ic, key) in items {
            let r = Rect::from_min_size(pos2(rect.center().x - 24.0, y), vec2(48.0, 48.0));
            let tip = self.t(key);
            if ui.allocate_ui_at_rect(r, |ui| nav_button(ui, ic, self.page == p, &tip)).inner.clicked() { self.set_page(p); }
            y += 56.0;
        }
        let mut y = rect.bottom() - 18.0 - 48.0;
        let tip = self.t("nav_website");
        let r = Rect::from_min_size(pos2(rect.center().x - 24.0, y), vec2(48.0, 48.0));
        if ui.allocate_ui_at_rect(r, |ui| nav_button(ui, "square-arrow-out-up-right", false, &tip)).inner.clicked() { platform::open_url("https://github.com/archclientdev"); }
        y -= 56.0;
        let tip = self.t("nav_settings");
        let r = Rect::from_min_size(pos2(rect.center().x - 24.0, y), vec2(48.0, 48.0));
        if ui.allocate_ui_at_rect(r, |ui| nav_button(ui, "settings", self.page == Page::Settings, &tip)).inner.clicked() { self.set_page(Page::Settings); }
    }

    fn header(&mut self, ui: &mut egui::Ui, maximized: bool) {
        let rect = ui.max_rect();
        let drag = ui.interact(Rect::from_min_max(rect.min, pos2(rect.right() - 150.0, rect.bottom())), egui::Id::new("drag"), Sense::click_and_drag());
        if drag.drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
        if drag.double_clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)); }
        let (title, sub) = match self.page {
            Page::Home => (self.t("nav_home"), self.tf("sub_home", &[("ver", &self.cfg.mc_version), ("loader", self.loader_label())])),
            Page::Files => (self.t("nav_files"), self.t("sub_files")), Page::Mods => (self.t("nav_mods"), self.t("sub_mods")),
            Page::Optimize => (self.t("nav_optimize"), self.t("sub_optimize")), Page::Browser => (self.t("nav_browser"), self.t("sub_browser")),
            Page::Console => (self.t("nav_console"), self.t("sub_console")), Page::Settings => (self.t("nav_settings"), self.t("sub_settings")),
        };
        text_at(ui, pos2(rect.left() + 26.0, rect.top() + 28.0), Align2::LEFT_CENTER, &title, 22.0, TEXT, Weight::Semi);
        text_at(ui, pos2(rect.left() + 26.0, rect.top() + 52.0), Align2::LEFT_CENTER, &sub, 12.5, MUTED, Weight::Regular);
        // window controls
        let cy = rect.top() + 36.0;
        let mut x = rect.right() - 18.0 - 32.0;
        if ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 16.0), vec2(32.0, 32.0)), |ui| close_button(ui)).inner.clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); }
        x -= 36.0;
        let tip = self.t("maximize");
        if ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 16.0), vec2(32.0, 32.0)), |ui| icon_button(ui, "square", 13.0, &tip)).inner.clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)); }
        x -= 36.0;
        let tip = self.t("minimize");
        if ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 16.0), vec2(32.0, 32.0)), |ui| icon_button(ui, "minus", 15.0, &tip)).inner.clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
        // status + play button
        x -= 14.0;
        let playing = !self.games.is_empty();
        if playing {
            let lbl = if self.games.len() > 1 { self.tf("st_playing_n", &[("n", &self.games.len().to_string())]) } else { self.t("st_playing") };
            let w = text_width(ui, &lbl, 13.0, Weight::Medium) + 46.0;
            x -= w;
            ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 17.0), vec2(w, 34.0)), |ui| pill(ui, ACCENT, &lbl, true));
            x -= 12.0;
            let play_lbl = self.t("btn_play_another");
            let bw = text_width(ui, &play_lbl, 14.0, Weight::Semi) + 62.0;
            x -= bw;
            if ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 20.0), vec2(bw, 40.0)), |ui| button_small_primary(ui, &play_lbl)).inner.clicked() { self.play(); }
        } else {
            let (c, k) = match self.status { Kind::Ready => (OK, "st_ready"), Kind::Busy => (WARN, "st_busy"), Kind::Error => (ERR, "st_error") };
            let lbl = self.t(k);
            let w = text_width(ui, &lbl, 13.0, Weight::Medium) + 46.0;
            x -= w;
            ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, cy - 17.0), vec2(w, 34.0)), |ui| pill(ui, c, &lbl, self.status == Kind::Busy));
        }
    }

    /// Hosts the current page in an Area so it can slide and fade in when the page changes.
    fn page_area(&mut self, ctx: &egui::Context, body: Rect) {
        let now = ctx.input(|i| i.time);
        let p = (((now - self.page_t) / 0.36) as f32).clamp(0.0, 1.0);
        if p < 1.0 { ctx.request_repaint(); }
        let t = anim::out_quart(p);
        let dx = (1.0 - t) * 28.0 * self.page_dir as f32;
        let rect = Rect::from_min_size(body.min + vec2(dx, 0.0), body.size());
        egui::Area::new(egui::Id::new("page-area")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(body);
            ui.set_opacity(t.clamp(0.0, 1.0));
            // an explicit rect (instead of set_max_size) guarantees that the page can never be wider than the body area
            ui.allocate_ui_at_rect(rect, |ui| self.body(ui));
        });
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        // progress bar while installing/downloading
        if self.busy.is_some() {
            ui.horizontal(|ui| {
                let (frac, txt) = match self.progress { Some((d, t)) if t > 1 => (Some(d as f32 / t as f32), format!("{:.0}%", 100.0 * d as f32 / t as f32)), _ => (None, String::new()) };
                progress_bar(ui, frac, (ui.available_width() - 130.0).max(100.0));
                muted(ui, txt);
                if self.cancel.is_some() && button_small(ui, &self.t("btn_cancel"), None, false, true).clicked() { if let Some(c) = &self.cancel { c.store(true, std::sync::atomic::Ordering::Relaxed); } }
            });
            ui.add_space(8.0);
        }
        match self.page {
            Page::Home => self.page_home(ui), Page::Files => self.page_files(ui), Page::Mods => self.page_mods(ui),
            Page::Optimize => self.page_optimize(ui), Page::Browser => self.page_browser(ui), Page::Console => self.page_console(ui), Page::Settings => self.page_settings(ui),
        }
    }

    fn paint_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let screen = ctx.screen_rect();
        let mut y = screen.bottom() - 24.0;
        for (i, t) in self.toasts.iter().enumerate().rev() {
            let age = (now - t.born) as f32;
            let k_in = (age / 0.25).clamp(0.0, 1.0); let k_out = ((4.6 - age) / 0.3).clamp(0.0, 1.0);
            let a = k_in.min(k_out); let e = anim::out_back(k_in);
            let font = font(13.5, Weight::Medium);
            let galley = ctx.fonts(|f| f.layout(t.text.clone(), font.clone(), TEXT, 520.0));
            let size = vec2(galley.size().x + 52.0, galley.size().y + 24.0);
            let pos = pos2(screen.center().x - size.x / 2.0 + 20.0 * (1.0 - e), y - size.y + 12.0 * (1.0 - e));
            let col = match t.level { Level::Error => ERR, Level::Warn => WARN, Level::Ok => OK, _ => ACCENT };
            egui::Area::new(egui::Id::new(("toast", i))).order(egui::Order::Tooltip).fixed_pos(pos).interactable(false).show(ctx, |ui| {
                ui.set_opacity(a);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect.translate(vec2(0.0, 4.0)), Rounding::same(14.0), Color32::from_black_alpha((70.0 * a) as u8));
                ui.painter().rect_filled(rect, Rounding::same(14.0), Color32::from_rgb(0x1c, 0x20, 0x28));
                ui.painter().rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0, white(0.12)));
                ui.painter().rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 12.0), vec2(3.0, rect.height() - 24.0)), Rounding::same(2.0), col);
                ui.painter().galley(rect.min + vec2(26.0, 12.0), galley, TEXT);
            });
            y -= size.y + 10.0;
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let (title, body, ok) = match c {
            Confirm::DeleteFiles(v) => (self.tf("delete_title", &[("n", &v.len().to_string())]), self.t("delete_body"), self.t("btn_confirm_delete")),
            Confirm::RemoveAccount(_) => (self.t("acc_remove"), String::new(), self.t("acc_remove")),
            Confirm::DeleteInstance(_) => (self.t("btn_delete"), self.t("delete_body"), self.t("btn_confirm_delete")),
        };
        let cancel = self.t("btn_cancel");
        match confirm_dialog(ctx, &title, &body, &ok, &cancel) {
            Some(true) => match self.confirm.take() {
                Some(Confirm::DeleteFiles(v)) => self.delete_paths(v),
                Some(Confirm::RemoveAccount(id)) => { self.cfg.accounts.retain(|a| a.id != id); self.cfg.migrate_accounts(); self.save_cfg(); }
                Some(Confirm::DeleteInstance(id)) => { if let Some(i) = self.cfg.instances.iter().find(|i| i.id == id) { let _ = std::fs::remove_dir_all(&i.dir); } self.cfg.instances.retain(|i| i.id != id); self.save_cfg(); }
                None => {}
            },
            Some(false) => self.confirm = None,
            None => {}
        }
    }

    fn delete_paths(&mut self, v: Vec<PathBuf>) {
        let mut n = 0;
        for p in v { let ok = if p.is_dir() { std::fs::remove_dir_all(&p).is_ok() } else { std::fs::remove_file(&p).is_ok() }; if ok { n += 1; } }
        let m = self.tf("deleted_n", &[("n", &n.to_string())]); self.toast(m, Level::Ok);
        self.reload_files();
    }

    pub fn reload_files(&mut self) { let gd = self.game_dir(); self.files.reload(&self.cfg, &gd); }
}

fn button_small_primary(ui: &mut egui::Ui, label: &str) -> egui::Response { button_primary_h(ui, label, 40.0) }

fn button_primary_h(ui: &mut egui::Ui, label: &str, h: f32) -> egui::Response {
    let tw = text_width(ui, label, 14.0, Weight::Semi);
    let (rect, r) = ui.allocate_exact_size(vec2(tw + 62.0, h), Sense::click());
    let hv = hover_t(ui, &r);
    ui.painter().rect_filled(rect, Rounding::same(12.0), lerp(ACCENT, ACCENT_HI, hv));
    ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0, white(0.18)));
    let x0 = rect.center().x - (tw + 26.0) / 2.0;
    ico(ui, "play", pos2(x0 + 8.0, rect.center().y), 16.0, ON_ACCENT);
    text_at(ui, pos2(x0 + 26.0, rect.center().y), Align2::LEFT_CENTER, label, 14.0, ON_ACCENT, Weight::Semi);
    feedback(ui, &r, "click");
    r
}
