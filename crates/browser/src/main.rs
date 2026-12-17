//! Arch Browser: a browser window built on the operating system's engine (WebView2 / WKWebView / WebKitGTK).
//! One window, many tabs; the toolbar is its own HTML webview and each tab is a child webview.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use archcore::browserdata::{self as bd, BrowserData, BrowserSettings, Entry, Target};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Window, WindowBuilder};
use wry::http::{Request, Response};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};
#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

const TOOLBAR_H: u32 = 84;
const FIND_H: u32 = 40;
const BANNER_H: u32 = 40;
const STYLE: &str = include_str!("ui/style.css");
const ICONS: &str = include_str!("ui/icons.js");
const TOOLBAR: &str = include_str!("ui/toolbar.html");
const PAGES: &str = include_str!("ui/pages.html");
const DANGEROUS: &[&str] = &["exe", "msi", "bat", "cmd", "com", "scr", "ps1", "vbs", "vbe", "js", "jse", "wsf", "jar", "sh", "run", "appimage", "dmg", "pkg", "apk", "app", "deb", "rpm", "lnk", "reg", "hta", "cpl"];

fn internal(path: &str) -> String { if cfg!(windows) { format!("http://arch.localhost/{path}") } else { format!("arch://localhost/{path}") } }
fn is_internal(u: &str) -> bool { u.starts_with("arch://") || u.starts_with("http://arch.localhost") }
fn internal_path(u: &str) -> String {
    let rest = u.strip_prefix("arch://localhost/").or_else(|| u.strip_prefix("http://arch.localhost/")).or_else(|| u.strip_prefix("arch://")).unwrap_or("");
    rest.to_string()
}
fn display_url(u: &str) -> String { if is_internal(u) { let p = internal_path(u); let p = p.split('?').next().unwrap_or(""); if p == "toolbar" { String::new() } else { format!("arch://{p}") } } else { u.to_string() } }
fn map_internal(u: String) -> String { if u.starts_with("arch://") && !u.starts_with("arch://localhost/") { internal(u.trim_start_matches("arch://")) } else { u } }

struct Dl { name: String, url: String, path: String, state: String }
struct Shared { settings: BrowserSettings, data: BrowserData, downloads: Vec<Dl>, allow_http: HashSet<String>, allow_dl: HashSet<String>, nonce: String, private: bool }
type Sh = Rc<RefCell<Shared>>;

enum Ev { Ipc(Option<u32>, String), Title(u32, String), Load(u32, bool, String), NewTab(String), HttpWarn(u32, String), BlockedDl(String, String), DlChanged }

struct Tab { id: u32, wv: WebView, title: String, url: String, loading: bool, favicon: String, zoom: f64 }

struct Host { window: Window, #[cfg(target_os = "linux")] fixed: gtk::Fixed }

struct Br {
    host: Host, toolbar: WebView, tabs: Vec<Tab>, active: u32, next: u32, find: bool, banner: bool, focus_addr: bool,
    sh: Sh, proxy: EventLoopProxy<Ev>, web_ctx: Option<WebContext>, _tool_ctx: WebContext,
}

fn rand_hex(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom_fallback(&mut b); b.iter().map(|x| format!("{x:02x}")).collect() }
fn getrandom_fallback(b: &mut [u8]) -> Result<(), ()> {
    // The nonce only has to be unguessable by web pages: it is read from the OS random source, with a time-based fallback.
    #[cfg(unix)]
    { use std::io::Read; if let Ok(mut f) = std::fs::File::open("/dev/urandom") { if f.read_exact(b).is_ok() { return Ok(()); } } }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1) as u64;
    let mut x = t ^ (std::process::id() as u64).rotate_left(32) ^ 0x9E37_79B9_7F4A_7C15;
    for v in b.iter_mut() { x ^= x << 13; x ^= x >> 7; x ^= x << 17; *v = (x >> 24) as u8; }
    Ok(())
}

fn downloads_dir() -> PathBuf {
    let d = archcore::paths::home().join("Downloads");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let name = archcore::secure::safe_file_name(name).unwrap_or_else(|| "download".into());
    let mut p = dir.join(&name);
    let (stem, ext) = match name.rsplit_once('.') { Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")), _ => (name.clone(), String::new()) };
    let mut n = 1;
    while p.exists() { p = dir.join(format!("{stem} ({n}){ext}")); n += 1; }
    p
}

fn base_script() -> String {
    r#"(function(){if(window.__arch)return;window.__arch=1;
var P=function(o){try{window.ipc.postMessage(JSON.stringify(o))}catch(e){}};
addEventListener('keydown',function(e){var k=e.key,m=e.ctrlKey||e.metaKey,h=false;
 if(m&&'tTwWlLrRfFdDhHjJ+=-_0'.indexOf(k)>=0&&k.length===1)h=true;
 if(m&&(k==='Tab'||k==='N'||k==='n'))h=true; if(k==='F5'||k==='F12'||(k==='Escape')||(e.altKey&&(k==='ArrowLeft'||k==='ArrowRight')))h=true;
 if(h){if(k!=='Escape')e.preventDefault();P({cmd:'key',key:k,ctrl:m,shift:e.shiftKey,alt:e.altKey})}},true);
function fav(){if(!/^https?:$/.test(location.protocol))return;var l=document.querySelector('link[rel~="icon"],link[rel="shortcut icon"]');P({cmd:'favicon',href:l?l.href:location.origin+'/favicon.ico',page:location.href})}
if(document.readyState!=='loading')fav();else addEventListener('DOMContentLoaded',fav);})();"#.to_string()
}

fn privacy_script(block: bool) -> String {
    let hosts = serde_json::to_string(&bd::BLOCKLIST.iter().filter(|d| !d.contains('/')).collect::<Vec<_>>()).unwrap_or("[]".into());
    let mut s = String::from(r#"(function(){try{
try{Object.defineProperty(navigator,'globalPrivacyControl',{get:function(){return true},configurable:true})}catch(e){}
try{Object.defineProperty(navigator,'doNotTrack',{get:function(){return '1'},configurable:true})}catch(e){}
if(navigator.geolocation){var d=function(a,f){if(f)f({code:1,message:'denied'})};navigator.geolocation.getCurrentPosition=d;navigator.geolocation.watchPosition=function(a,f){d(a,f);return 0}}
if(navigator.mediaDevices&&navigator.mediaDevices.getUserMedia)navigator.mediaDevices.getUserMedia=function(){return Promise.reject(new DOMException('denied','NotAllowedError'))};
if(window.Notification){try{Notification.requestPermission=function(){return Promise.resolve('denied')};Object.defineProperty(Notification,'permission',{get:function(){return 'denied'}})}catch(e){}}
"#);
    if block {
        s.push_str(&format!(r#"var B=new Set({hosts});
var blocked=function(h){{h=(h||'').toLowerCase();while(h){{if(B.has(h))return true;var i=h.indexOf('.');if(i<0)break;h=h.slice(i+1)}}return false}};
var bad=function(u){{try{{return blocked(new URL(u,location.href).hostname)}}catch(e){{return false}}}};
var of=window.fetch;if(of)window.fetch=function(i,o){{var u=typeof i==='string'?i:(i&&i.url);if(bad(u))return Promise.reject(new TypeError('blocked'));return of.apply(this,arguments)}};
var ox=XMLHttpRequest.prototype.open;XMLHttpRequest.prototype.open=function(m,u){{if(bad(u))this.__b=1;return ox.apply(this,arguments)}};
var os=XMLHttpRequest.prototype.send;XMLHttpRequest.prototype.send=function(){{if(this.__b){{try{{this.abort()}}catch(e){{}}return}}return os.apply(this,arguments)}};
if(navigator.sendBeacon){{var ob=navigator.sendBeacon.bind(navigator);navigator.sendBeacon=function(u,d){{return bad(u)?false:ob(u,d)}}}}
[[HTMLScriptElement,'src'],[HTMLImageElement,'src'],[HTMLIFrameElement,'src']].forEach(function(a){{var ds=Object.getOwnPropertyDescriptor(a[0].prototype,a[1]);if(ds&&ds.set)Object.defineProperty(a[0].prototype,a[1],{{get:ds.get,set:function(v){{if(bad(v))return;ds.set.call(this,v)}},configurable:true}})}});
var sa=Element.prototype.setAttribute;Element.prototype.setAttribute=function(n,v){{if((n==='src'||n==='href')&&/^(SCRIPT|IMG|IFRAME|LINK)$/.test(this.tagName)&&bad(v))return;return sa.call(this,n,v)}};
new MutationObserver(function(ms){{ms.forEach(function(m){{m.addedNodes.forEach(function(n){{if(n.nodeType===1&&/^(SCRIPT|IMG|IFRAME)$/.test(n.tagName)&&n.src&&bad(n.src))n.remove()}})}})}}).observe(document,{{childList:true,subtree:true}});
"#));
    }
    s.push_str("}catch(e){}})();");
    s
}

impl Br {
}

fn build_wv(host: &Host, web_ctx: Option<&mut WebContext>, sh: &Sh, proxy: &EventLoopProxy<Ev>, url: &str, bounds: Rect, visible: bool, tab: Option<u32>) -> Result<WebView, String> {
let (sh, proxy) = (sh.clone(), proxy.clone());
    let private = sh.borrow().private;
    let s = sh.borrow().settings.clone();
    #[cfg(target_os = "linux")]
    let mut b = WebViewBuilder::new_gtk(&host.fixed);
    #[cfg(not(target_os = "linux"))]
    let mut b = WebViewBuilder::new_as_child(&host.window);
    b = b.with_url(url).with_bounds(bounds).with_visible(visible).with_devtools(true).with_clipboard(true).with_incognito(private);
    // internal arch:// protocol
    // WebKitGTK allows registering a scheme only once per shared WebContext, and the user content manager (init scripts + IPC handler) is shared too, so only the first webview of each context registers them.
    // WebView2/WKWebView register per webview, so every webview registers its own.
    let shared = cfg!(target_os = "linux") && web_ctx.is_some();
    let own = !shared || tab.map_or(true, |id| id == 1);
    let register = own;
    let sh2 = sh.clone();
    if register { b = b.with_custom_protocol("arch".into(), move |req: Request<Vec<u8>>| {
        let path = req.uri().path().trim_start_matches('/').to_string();
        let csp = "default-src 'self' 'unsafe-inline'; img-src 'self' data: https: http:; connect-src 'self'";
        let (ct, body): (&str, Vec<u8>) = match path.as_str() {
            "api/data" => ("application/json", api_data(&sh2)),
            "toolbar" => ("text/html; charset=utf-8", render_page(&sh2, "toolbar")),
            "newtab" | "history" | "bookmarks" | "downloads" | "settings" | "warn" => ("text/html; charset=utf-8", render_page(&sh2, "pages")),
            _ => ("text/plain", b"not found".to_vec()),
        };
        Response::builder().header("Content-Type", ct).header("Content-Security-Policy", csp).header("Cache-Control", "no-store").body(Cow::Owned(body)).unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
    }); }
    let p = proxy.clone();
    if own { b = b.with_ipc_handler(move |msg: String| { let _ = p.send_event(Ev::Ipc(tab, msg)); }); }
    if let Some(id) = tab {
        let sh3 = sh.clone(); let p = proxy.clone();
        b = b.with_navigation_handler(move |url: String| {
            if is_internal(&url) || url == "about:blank" { return true; }
            let Ok(u) = parse_lite(&url) else { return false };
            let host = u.1.to_lowercase();
            match u.0.as_str() {
                "http" | "https" => {
                    let st = sh3.borrow();
                    if st.settings.block_trackers && bd::is_blocked_host(&host) { return false; }
                    if u.0 == "http" && st.settings.https_only && !is_local(&host) && !st.allow_http.contains(&host) { drop(st); let _ = p.send_event(Ev::HttpWarn(id, url)); return false; }
                    true
                }
                _ => false,
            }
        });
        let p = proxy.clone();
        b = b.with_document_title_changed_handler(move |t| { let _ = p.send_event(Ev::Title(id, t)); });
        let p = proxy.clone();
        b = b.with_on_page_load_handler(move |e, u| { let _ = p.send_event(Ev::Load(id, matches!(e, PageLoadEvent::Started), u)); });
        let p = proxy.clone();
        b = b.with_new_window_req_handler(move |u| { let _ = p.send_event(Ev::NewTab(u)); false });
        let (sh4, p) = (sh.clone(), proxy.clone());
        b = b.with_download_started_handler(move |url, path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("download").to_string();
            let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
            let allowed = sh4.borrow().allow_dl.contains(&url);
            if DANGEROUS.contains(&ext.as_str()) && !allowed { let _ = p.send_event(Ev::BlockedDl(name, url)); return false; }
            let dest = unique_path(&downloads_dir(), &name);
            *path = dest.clone();
            sh4.borrow_mut().downloads.push(Dl { name: dest.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(), url, path: dest.to_string_lossy().into_owned(), state: "run".into() });
            let _ = p.send_event(Ev::DlChanged);
            true
        });
        let (sh5, p) = (sh.clone(), proxy.clone());
        b = b.with_download_completed_handler(move |url, path, ok| {
            { let mut st = sh5.borrow_mut(); if let Some(d) = st.downloads.iter_mut().rev().find(|d| d.url == url && d.state == "run") { d.state = if ok { "done".into() } else { "fail".into() }; if let Some(pa) = path { d.path = pa.to_string_lossy().into_owned(); } } }
            let _ = p.send_event(Ev::DlChanged);
        });
        if own { b = b.with_initialization_script(&base_script()).with_initialization_script(&privacy_script(s.block_trackers)); }
    }
    if let Some(c) = web_ctx { b = b.with_web_context(c); }
    b.build().map_err(|e| e.to_string())
}

impl Br {
    fn size(&self) -> (u32, u32) {
        let s = self.host.window.inner_size().to_logical::<f64>(self.host.window.scale_factor());
        (s.width.max(200.0) as u32, s.height.max(200.0) as u32)
    }
    fn toolbar_h(&self) -> u32 { TOOLBAR_H + if self.find { FIND_H } else { 0 } + if self.banner { BANNER_H } else { 0 } }

    fn layout(&self) {
        let (w, h) = self.size();
        let th = self.toolbar_h().min(h.saturating_sub(50));
        let _ = self.toolbar.set_bounds(Rect { x: 0, y: 0, width: w, height: th });
        for t in &self.tabs { let _ = t.wv.set_bounds(Rect { x: 0, y: th as i32, width: w, height: h - th }); }
    }

    fn new_tab(&mut self, url: String) {
        let (w, h) = self.size();
        let th = self.toolbar_h();
        let id = self.next; self.next += 1;
        let url = map_internal(url);
        let bounds = Rect { x: 0, y: th as i32, width: w, height: h.saturating_sub(th) };
        match build_wv(&self.host, self.web_ctx.as_mut(), &self.sh, &self.proxy, &url, bounds, false, Some(id)) {
            Ok(wv) => { self.tabs.push(Tab { id, wv, title: String::new(), url: url.clone(), loading: true, favicon: String::new(), zoom: 1.0 }); self.switch(id); }
            Err(e) => eprintln!("tab: {e}"),
        }
    }

    fn switch(&mut self, id: u32) {
        if !self.tabs.iter().any(|t| t.id == id) { return; }
        self.active = id;
        for t in &self.tabs { let _ = t.wv.set_visible(t.id == id); }
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) { let _ = t.wv.focus(); self.host.window.set_title(&title_for(&t.title)); }
        self.layout(); self.push_state();
    }

    fn close(&mut self, id: u32) -> bool {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return false };
        self.tabs.remove(i);
        if self.tabs.is_empty() { return true; }
        if self.active == id { let n = self.tabs[i.min(self.tabs.len() - 1)].id; self.switch(n); } else { self.push_state(); }
        false
    }

    fn tab(&mut self) -> Option<&mut Tab> { let a = self.active; self.tabs.iter_mut().find(|t| t.id == a) }

    fn push_state(&mut self) {
        let sh = self.sh.borrow();
        let tabs: Vec<Value> = self.tabs.iter().map(|t| {
            let internal = is_internal(&t.url);
            json!({"id": t.id, "title": if internal { display_title(&t.url, &t.title) } else { t.title.clone() }, "url_display": display_url(&t.url), "loading": t.loading, "secure": t.url.starts_with("https://"),
                   "internal": internal, "favicon": t.favicon, "bookmarked": sh.data.bookmarks.iter().any(|b| b.url == t.url), "zoom": (t.zoom * 100.0).round() as i32, "private": sh.private})
        }).collect();
        let js = format!("window.setState({})", json!({"tabs": tabs, "active": self.active, "private": sh.private, "find": self.find, "focus_addr": self.focus_addr}));
        drop(sh);
        let want_focus = self.focus_addr;
        self.focus_addr = false;
        let _ = self.toolbar.evaluate_script(&js);
        if want_focus { let _ = self.toolbar.focus(); }
    }

    fn navigate(&mut self, url: String) {
        let url = map_internal(url);
        if let Some(t) = self.tab() { t.url = url.clone(); t.loading = true; let _ = t.wv.load_url(&url); }
        self.push_state();
    }

    fn open_page(&mut self, page: &str) {
        let url = internal(page);
        // reuse the current tab if it is an empty new tab, otherwise open a new one
        let reuse = self.tab().map(|t| is_internal(&t.url) && internal_path(&t.url).starts_with("newtab")).unwrap_or(false);
        if reuse { self.navigate(url) } else { self.new_tab(url) }
    }

    fn save_data(&self) { if !self.sh.borrow().private { self.sh.borrow().data.save(); } }

    fn handle(&mut self, ev: Ev) -> bool {
        match ev {
            Ev::Ipc(from, body) => return self.ipc(from, &body),
            Ev::Title(id, title) => {
                let mut changed_url = None;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) { t.title = title.clone(); if !t.loading { changed_url = Some(t.url.clone()); } }
                if self.active == id { self.host.window.set_title(&title_for(&title)); }
                if let Some(u) = changed_url { let mut st = self.sh.borrow_mut(); if let Some(e) = st.data.history.last_mut() { if e.url == u && !title.is_empty() { e.title = title; } } }
                self.push_state();
            }
            Ev::Load(id, started, url) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.loading = started; t.url = url.clone();
                    if started { t.favicon.clear(); }
                    if !started && !is_internal(&url) && url.starts_with("http") {
                        let title = t.title.clone();
                        let mut st = self.sh.borrow_mut();
                        if !st.private && st.data.history.last().map_or(true, |e| e.url != url) {
                            st.data.history.push(Entry { title, url, ts: archcore::util::now_secs() });
                            let n = st.data.history.len(); if n > 3000 { st.data.history.drain(0..n - 3000); }
                            drop(st); self.save_data();
                        }
                    }
                }
                self.push_state();
            }
            Ev::NewTab(u) => { if u.starts_with("http") { self.new_tab(u); } }
            Ev::HttpWarn(id, url) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) { let w = internal(&format!("warn?u={}", archcore::net::url_encode(&url))); t.url = w.clone(); t.loading = false; let _ = t.wv.load_url(&w); }
                self.push_state();
            }
            Ev::BlockedDl(name, url) => { let js = format!("window.showBanner({},{})", json!(name), json!(url)); self.banner = true; self.layout(); let _ = self.toolbar.evaluate_script(&js); }
            Ev::DlChanged => {}
        }
        false
    }

    fn ipc(&mut self, from: Option<u32>, body: &str) -> bool {
        if std::env::var_os("ARCH_BROWSER_DEBUG").is_some() { eprintln!("ipc from={from:?} {}", body.chars().take(160).collect::<String>()); }
        let Ok(v) = serde_json::from_str::<Value>(body) else { return false };
        let cmd = v["cmd"].as_str().unwrap_or("").to_string();
        let authed = v["n"].as_str() == Some(self.sh.borrow().nonce.as_str());
        match cmd.as_str() {
            "key" if from.is_some() || authed => return self.on_key(&v),
            "favicon" => {
                if let (Some(_), Some(h)) = (from, v["href"].as_str()) {
                    // IPC of the tabs shares one channel (WebKitGTK), so the sender is unknown: match by page URL, defaulting to the active tab.
                    let page = v["page"].as_str().unwrap_or("");
                    let act = self.active;
                    if (h.starts_with("https://") || h.starts_with("http://")) && h.len() < 2048 {
                        let idx = self.tabs.iter().position(|t| !page.is_empty() && t.url == page).or_else(|| self.tabs.iter().position(|t| t.id == act));
                        if let Some(i) = idx { self.tabs[i].favicon = h.to_string(); }
                        self.push_state();
                    }
                }
                return false;
            }
            _ if !authed => return false,
            _ => {}
        }
        let engine = self.sh.borrow().settings.search.clone();
        match cmd.as_str() {
            "ready" => self.push_state(),
            "new" => { self.new_tab(internal("newtab")); self.focus_addr = true; self.push_state(); }
            "close" => { if let Some(id) = v["id"].as_u64() { return self.close(id as u32); } }
            "switch" => { if let Some(id) = v["id"].as_u64() { self.switch(id as u32); } }
            "go" => { match bd::resolve_input(v["text"].as_str().unwrap_or(""), &engine) { Target::Url(u) | Target::Search(u) => self.navigate(u), Target::Blocked(_) => {} } if let Some(t) = self.tab() { let _ = t.wv.focus(); } }
            "back" => { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script("history.back()"); } }
            "forward" => { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script("history.forward()"); } }
            "reload" => { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script("location.reload()"); } }
            "stop" => { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script("window.stop()"); t.loading = false; } self.push_state(); }
            "home" => self.navigate(internal("newtab")),
            "bookmark" => {
                if let Some(t) = self.tab() {
                    if !is_internal(&t.url) && t.url.starts_with("http") {
                        let (url, title) = (t.url.clone(), t.title.clone());
                        let mut st = self.sh.borrow_mut();
                        if let Some(i) = st.data.bookmarks.iter().position(|b| b.url == url) { st.data.bookmarks.remove(i); } else { st.data.bookmarks.push(Entry { title, url, ts: archcore::util::now_secs() }); }
                        drop(st); self.save_data();
                    }
                }
                self.push_state();
            }
            "find_toggle" => { self.find = !self.find; if !self.find { self.clear_find(); } self.layout(); self.push_state(); }
            "find_close" => { if self.find { self.find = false; self.clear_find(); self.layout(); self.push_state(); } }
            "find" => { let q = v["text"].as_str().unwrap_or("").to_string(); let back = v["back"].as_bool().unwrap_or(false); if !q.is_empty() { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script(&format!("window.find({}, false, {}, true)", json!(q), back)); } } }
            "print" => { if let Some(t) = self.tab() { let _ = t.wv.print(); } }
            "devtools" => { if let Some(t) = self.tab() { t.wv.open_devtools(); } }
            "open_internal" => { if let Some(p) = v["page"].as_str() { if ["history", "bookmarks", "downloads", "settings", "newtab"].contains(&p) { self.open_page(p); } } }
            "private" => { if let Ok(exe) = std::env::current_exe() { let mut c = std::process::Command::new(exe); c.arg("--private"); archcore::platform::hide_window(&mut c); let _ = c.spawn(); } }
            "zoom" => { let d = v["value"].as_i64().unwrap_or(0); self.zoom(d); }
            "banner_close" => { self.banner = false; self.layout(); }
            "allow_download" => { if let Some(u) = v["url"].as_str() { self.sh.borrow_mut().allow_dl.insert(u.to_string()); self.banner = false; self.layout(); self.navigate(u.to_string()); } }
            "allow_http" => { if let Some(u) = v["url"].as_str() { if let Ok(p) = parse_lite(u) { self.sh.borrow_mut().allow_http.insert(p.1.to_lowercase()); self.navigate(u.to_string()); } } }
            "setting" => {
                let (k, val) = (v["key"].as_str().unwrap_or(""), &v["value"]);
                { let mut st = self.sh.borrow_mut();
                  match k { "search" => if let Some(s) = val.as_str() { if bd::ENGINES.iter().any(|e| e.0 == s) { st.settings.search = s.to_string(); } },
                            "https_only" => st.settings.https_only = val.as_bool().unwrap_or(true), "block_trackers" => st.settings.block_trackers = val.as_bool().unwrap_or(true),
                            "clear_on_exit" => st.settings.clear_on_exit = val.as_bool().unwrap_or(false), _ => {} }
                  if !st.private { st.settings.save(); } }
            }
            "bm_remove" => { if let Some(u) = v["url"].as_str() { self.sh.borrow_mut().data.bookmarks.retain(|b| b.url != u); self.save_data(); self.push_state(); } }
            "history_clear" => { self.sh.borrow_mut().data.history.clear(); self.save_data(); }
            "clear_data" => { self.sh.borrow_mut().data.history.clear(); self.save_data(); for t in &self.tabs { let _ = t.wv.clear_all_browsing_data(); } }
            "dl_show" | "dl_open" => {
                // only act on files in this session's download list and never "open" an executable
                if let Some(p) = v["path"].as_str() {
                    let ok = self.sh.borrow().downloads.iter().any(|d| d.path == p);
                    let ext = Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if ok { let path = Path::new(p); if cmd == "dl_open" && !DANGEROUS.contains(&ext.as_str()) { archcore::platform::open_path(path); } else if let Some(d) = path.parent() { archcore::platform::open_path(d); } }
                }
            }
            _ => {}
        }
        false
    }

    fn clear_find(&mut self) { if let Some(t) = self.tab() { let _ = t.wv.evaluate_script("getSelection().removeAllRanges()"); } }

    fn zoom(&mut self, d: i64) {
        if let Some(t) = self.tab() {
            t.zoom = if d == 0 { 1.0 } else { (t.zoom + 0.1 * d as f64).clamp(0.3, 5.0) };
            let _ = t.wv.zoom(t.zoom);
        }
        self.push_state();
    }

    fn on_key(&mut self, v: &Value) -> bool {
        let (k, ctrl, shift, alt) = (v["key"].as_str().unwrap_or(""), v["ctrl"].as_bool().unwrap_or(false), v["shift"].as_bool().unwrap_or(false), v["alt"].as_bool().unwrap_or(false));
        let lk = k.to_lowercase();
        let nonce = self.sh.borrow().nonce.clone();
        let act_id = self.active;
        let mut cmd = |c: Value| { let mut c = c; c["n"] = json!(nonce); self.ipc(None, &c.to_string()) };
        match (ctrl, shift, alt, lk.as_str()) {
            (true, false, _, "t") => { return cmd(json!({"cmd": "new"})); }
            (true, false, _, "w") => { return cmd(json!({"cmd": "close", "id": act_id})); }
            (true, false, _, "l") => { self.focus_addr = true; let _ = self.toolbar.focus(); self.push_state(); }
            (true, _, _, "r") | (false, _, _, "f5") => { cmd(json!({"cmd": "reload"})); }
            (true, false, _, "f") => { cmd(json!({"cmd": "find_toggle"})); }
            (true, false, _, "d") => { cmd(json!({"cmd": "bookmark"})); }
            (true, false, _, "h") => { cmd(json!({"cmd": "open_internal", "page": "history"})); }
            (true, false, _, "j") => { cmd(json!({"cmd": "open_internal", "page": "downloads"})); }
            (true, _, _, "+") | (true, _, _, "=") => self.zoom(1),
            (true, _, _, "-") | (true, _, _, "_") => self.zoom(-1),
            (true, _, _, "0") => self.zoom(0),
            (true, true, _, "n") => { cmd(json!({"cmd": "private"})); }
            (true, _, _, "tab") => { if !self.tabs.is_empty() { let act = self.active; let i = self.tabs.iter().position(|t| t.id == act).unwrap_or(0); let n = if shift { (i + self.tabs.len() - 1) % self.tabs.len() } else { (i + 1) % self.tabs.len() }; let id = self.tabs[n].id; self.switch(id); } }
            (_, _, true, "arrowleft") => { cmd(json!({"cmd": "back"})); }
            (_, _, true, "arrowright") => { cmd(json!({"cmd": "forward"})); }
            (_, _, _, "f12") => { cmd(json!({"cmd": "devtools"})); }
            (_, _, _, "escape") => { cmd(json!({"cmd": "find_close"})); }
            _ => {}
        }
        false
    }

    fn on_exit(&mut self) {
        let clear = { let s = self.sh.borrow(); s.settings.clear_on_exit && !s.private };
        if clear { for t in &self.tabs { let _ = t.wv.clear_all_browsing_data(); } self.sh.borrow_mut().data.history.clear(); self.save_data(); }
    }
}

fn render_page(sh: &Sh, which: &str) -> Vec<u8> {
    let sh = sh.borrow();
    let lang = serde_json::to_string(&sh.settings.lang).unwrap_or("\"en\"".into());
    let send = format!("JSON.stringify(Object.assign({{n:\"{}\"}},o))", sh.nonce);
    let html = if which == "toolbar" { TOOLBAR.replace("/*LANG*/", &lang) } else { PAGES.to_string() };
    html.replace("/*STYLE*/", STYLE).replace("/*ICONS*/", ICONS).replace("JSON.stringify(o)", &send).into_bytes()
}

fn api_data(sh: &Sh) -> Vec<u8> {
    let st = sh.borrow();
    let dl: Vec<Value> = st.downloads.iter().map(|d| json!({"name": d.name, "url": d.url, "path": d.path, "state": d.state})).collect();
    json!({"lang": st.settings.lang, "private": st.private, "settings": {"search": st.settings.search, "https_only": st.settings.https_only, "block_trackers": st.settings.block_trackers, "clear_on_exit": st.settings.clear_on_exit},
           "bookmarks": st.data.bookmarks, "history": st.data.history, "downloads": dl, "engines": bd::ENGINES.iter().map(|e| json!([e.0, e.1])).collect::<Vec<_>>()}).to_string().into_bytes()
}

fn is_local(h: &str) -> bool { h == "localhost" || h == "127.0.0.1" || h == "[::1]" || h.ends_with(".localhost") }
fn title_for(t: &str) -> String { if t.is_empty() { "Arch Browser".into() } else { format!("{t} — Arch Browser") } }
fn display_title(url: &str, title: &str) -> String {
    if !title.is_empty() && title != "Arch Browser" { return title.to_string(); }
    match internal_path(url).split('?').next().unwrap_or("") { "history" => "History", "bookmarks" => "Bookmarks", "downloads" => "Downloads", "settings" => "Settings", "warn" => "Not secure", _ => "New tab" }.to_string()
}

/// Splits (scheme, host) without pulling the url crate into the browser binary.
fn parse_lite(s: &str) -> Result<(String, String), ()> {
    let (scheme, rest) = s.split_once("://").ok_or(())?;
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or("");
    let host = if auth.starts_with('[') { auth.split(']').next().map(|h| format!("{h}]")).unwrap_or_default() } else { auth.split(':').next().unwrap_or("").to_string() };
    if host.is_empty() { return Err(()); }
    Ok((scheme.to_lowercase(), host))
}

fn load_icon() -> Option<Icon> {
    let mut d = png::Decoder::new(&include_bytes!("../../../assets/img/icon-256.png")[..]);
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    buf.truncate(i.buffer_size());
    Icon::from_rgba(buf, i.width, i.height).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("Arch Browser {}", archcore::paths::APP_VERSION); return; }
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let private = args.iter().any(|a| a == "--private");
    let mut settings = BrowserSettings::load();
    if let Some(l) = arg("--lang") { settings.lang = l; }
    let start = arg("--url").map(|u| match bd::resolve_input(&u, &settings.search) { Target::Url(x) | Target::Search(x) => x, Target::Blocked(_) => "arch://newtab".into() }).unwrap_or_else(|| "arch://newtab".into());
    let data = if private { BrowserData::default() } else { BrowserData::load() };
    let sh: Sh = Rc::new(RefCell::new(Shared { settings, data, downloads: vec![], allow_http: HashSet::new(), allow_dl: HashSet::new(), nonce: rand_hex(24), private }));

    #[cfg(target_os = "linux")]
    if gtk::init().is_err() { eprintln!("Could not initialise GTK (a graphical environment is required)"); std::process::exit(3); }
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new().with_title(if private { "Arch Browser — Private" } else { "Arch Browser" }).with_inner_size(LogicalSize::new(1180.0, 780.0)).with_min_inner_size(LogicalSize::new(560.0, 360.0)).with_window_icon(load_icon()).build(&event_loop).expect("window");
    #[cfg(target_os = "linux")]
    let fixed = { let vbox = window.default_vbox().expect("vbox"); let f = gtk::Fixed::new(); vbox.pack_start(&f, true, true, 0); f.show_all(); f };
    let mut web_ctx = if private { None } else { let d = archcore::paths::browser_dir().join("profile"); let _ = std::fs::create_dir_all(&d); Some(WebContext::new(Some(d))) };
    let host = Host { window, #[cfg(target_os = "linux")] fixed };
    let sz = host.window.inner_size().to_logical::<f64>(host.window.scale_factor());
    let mut tool_ctx = WebContext::new(None);
    let toolbar = match build_wv(&host, Some(&mut tool_ctx), &sh, &proxy, &internal("toolbar"), Rect { x: 0, y: 0, width: sz.width as u32, height: TOOLBAR_H }, true, None) {
        Ok(w) => w, Err(e) => { eprintln!("Could not create the webview: {e}"); std::process::exit(3); }
    };
    let mut br = Br { host, toolbar, tabs: vec![], active: 0, next: 1, find: false, banner: false, focus_addr: false, sh: sh.clone(), proxy: proxy.clone(), web_ctx, _tool_ctx: tool_ctx };
    br.new_tab(start);
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { br.on_exit(); *flow = ControlFlow::Exit; }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => br.layout(),
            Event::UserEvent(ev) => { if br.handle(ev) { br.on_exit(); *flow = ControlFlow::Exit; } }
            _ => {}
        }
    });
}
