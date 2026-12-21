#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Arch Client — a Minecraft launcher written in Rust (egui).
mod anim;
mod app;
mod gen;
mod icons;
mod pages;
mod thumbs;
mod theme;
mod widgets;

use archcore::{platform, paths};
use eframe::egui;
use std::net::TcpListener;

/// Is there a compositor / transparent window support? (Windows 10+, macOS, Wayland: yes; X11: check _NET_WM_CM_S0)
fn detect_translucent(mode: &str) -> bool {
    match mode { "on" => return true, "off" => return false, _ => {} }
    if std::env::var_os("ARCH_TRANSLUCENT").is_some() { return std::env::var("ARCH_TRANSLUCENT").map(|v| v != "0").unwrap_or(true); }
    if platform::IS_MAC { return true; }
    if platform::IS_WINDOWS { return !platform::is_legacy_windows(); }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() { return true; }
    platform::run_capture("xprop", &["-root", "_NET_WM_CM_S0"]).map(|o| o.contains("window id")).unwrap_or(false)
}

fn window_icon() -> egui::IconData {
    let (img, w, h) = {
        let mut d = png::Decoder::new(&include_bytes!("../../../assets/img/icon-256.png")[..]);
        d.set_transformations(png::Transformations::EXPAND);
        let mut r = d.read_info().expect("icon");
        let mut buf = vec![0; r.output_buffer_size()];
        let i = r.next_frame(&mut buf).expect("icon");
        buf.truncate(i.buffer_size());
        (buf, i.width, i.height)
    };
    egui::IconData { rgba: img, width: w, height: h }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("Arch Client {} ({} {})", paths::APP_VERSION, platform::os_label(), platform::arch_label()); return; }
    if args.iter().any(|a| a == "--selftest") { std::process::exit(selftest()); }
    if args.iter().any(|a| a == "--install-shortcuts") { for p in archcore::shortcuts::install() { println!("{p}"); } return; }
    if args.iter().any(|a| a == "--remove-shortcuts") { for p in archcore::shortcuts::remove() { println!("{p}"); } return; }

    // Allow only one launcher window at a time (locked via a fixed localhost port).
    let _lock = match TcpListener::bind("127.0.0.1:47831") {
        Ok(l) => Some(l),
        Err(_) if std::env::var_os("ARCH_ALLOW_MULTI").is_none() => { eprintln!("{}", archcore::i18n::t(archcore::i18n::detect(), "already_running")); return; }
        Err(_) => None,
    };

    let cfg = archcore::config::Config::load();
    let translucent = detect_translucent(&cfg.translucent);
    let (w, h) = (if cfg.win_w >= 760 { cfg.win_w as f32 } else { 940.0 }, if cfg.win_h >= 560 { cfg.win_h as f32 } else { 700.0 });
    let viewport = egui::ViewportBuilder::default()
        .with_title("Arch Client").with_app_id("arch-client")
        .with_inner_size([w, h]).with_min_inner_size([820.0, 600.0])
        .with_decorations(false).with_transparent(translucent).with_icon(window_icon());
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let res = eframe::run_native("Arch Client", options, Box::new(move |cc| Box::new(app::App::new(cc, translucent))));
    if let Err(e) = res {
        eprintln!("{}: {e}", archcore::i18n::t(archcore::i18n::detect(), "opengl_fail"));
        // No hardware OpenGL (VM, old GPU, Windows 7 without a driver): rerun with Mesa software rendering if available.
        if platform::IS_LINUX && std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
            if let Ok(exe) = std::env::current_exe() {
                drop(_lock);
                let _ = std::process::Command::new(exe).args(&args[1..]).env("LIBGL_ALWAYS_SOFTWARE", "1").status();
                return;
            }
        }
        if let Some(p) = archcore::util::write_error_log("GUI start failed", &e.to_string()) { eprintln!("log: {}", p.display()); }
        std::process::exit(2);
    }
}

/// `arch-client --selftest`: quick headless check (used in CI on all three operating systems).
fn selftest() -> i32 {
    let mut fails = 0;
    let mut chk = |ok: bool, what: &str| { println!("{} {what}", if ok { "ok  " } else { "FAIL" }); if !ok { fails += 1; } };
    chk(archcore::auth::offline_uuid("Notch") == "b50ad385-829d-3141-a216-7e7d7539ba7f", "offline UUID matches Java");
    chk(platform::total_ram_mb() > 0, &format!("RAM detected: {} MB", platform::total_ram_mb()));
    chk(!platform::os_label().is_empty(), &format!("OS: {} · {}", platform::os_label(), platform::arch_label()));
    chk(platform::cpu_cores() >= 1, &format!("CPU: {} cores", platform::cpu_cores()));
    let tmp = std::env::temp_dir().join(format!("arch-selftest-{}", archcore::util::now_secs()));
    std::env::set_var("ARCH_CONFIG_DIR", &tmp);
    let mut c = archcore::config::Config::load();
    c.ram_mb = 4096;
    chk(c.save().is_ok() && archcore::config::Config::load().ram_mb == 4096, "config write/read");
    chk(archcore::secure::decrypt(&archcore::secure::encrypt("tok")).as_deref() == Some("tok"), "token encryption");
    chk(archcore::secure::safe_join(&tmp, "../x").is_none(), "path traversal blocked");
    let w = archcore::sound::wav_bytes("success", 0.5);
    chk(w.len() > 1000 && &w[0..4] == b"RIFF", "sound synthesis");
    chk(archcore::java::required_major("1.21.1") == 21, "Java requirement table");
    let mut ok_icons = 0;
    for (n, _) in gen::icons_data::ICONS { if !n.is_empty() { ok_icons += 1; } }
    chk(ok_icons >= 60, &format!("{ok_icons} embedded icons"));
    let _ = std::fs::remove_dir_all(&tmp);
    if fails == 0 { println!("SELFTEST OK"); } else { println!("SELFTEST FAILED ({fails})"); }
    fails
}
