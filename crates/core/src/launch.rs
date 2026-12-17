//! Game launch: JVM flags, environment, per-OS tuning and log capture to a file.
use crate::config::Config;
use crate::java::JavaInfo;
use crate::mojang::{self, Features, LaunchParams};
use crate::platform::{self, IS_LINUX, IS_MAC, IS_WINDOWS};
use crate::util::{Ctx, Res};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const G1: &[&str] = &[
    "-XX:+UseG1GC", "-XX:+ParallelRefProcEnabled", "-XX:MaxGCPauseMillis=200", "-XX:+UnlockExperimentalVMOptions",
    "-XX:+DisableExplicitGC", "-XX:+AlwaysPreTouch", "-XX:G1NewSizePercent=30", "-XX:G1MaxNewSizePercent=40",
    "-XX:G1HeapRegionSize=8M", "-XX:G1ReservePercent=20", "-XX:G1HeapWastePercent=5", "-XX:G1MixedGCCountTarget=4",
    "-XX:InitiatingHeapOccupancyPercent=15", "-XX:G1MixedGCLiveThresholdPercent=90", "-XX:G1RSetUpdatingPauseTimePercent=5",
    "-XX:SurvivorRatio=32", "-XX:+PerfDisableSharedMem", "-XX:MaxTenuringThreshold=1",
];
const ZGC: &[&str] = &["-XX:+UnlockExperimentalVMOptions", "-XX:+UseZGC", "-XX:+DisableExplicitGC", "-XX:+AlwaysPreTouch", "-XX:+PerfDisableSharedMem"];

const LIB_DIRS: &[&str] = &["/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu", "/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib/i386-linux-gnu"];

fn find_lib(names: &[&str]) -> Option<String> {
    for d in LIB_DIRS { for n in names { let p = Path::new(d).join(n); if p.exists() { return Some(p.to_string_lossy().into_owned()); } } }
    None
}

fn zgc_key() -> &'static str { if IS_WINDOWS { "win_zgc" } else if IS_MAC { "mac_zgc" } else { "linux_zgc" } }

pub fn jvm_flags(cfg: &Config, ram_mb: u32, java: &JavaInfo) -> Vec<String> {
    let mut ram = platform::clamp_ram_mb(ram_mb);
    // A 32-bit JVM cannot reserve more than ~1.4 GB of contiguous heap.
    if java.bits == 32 { ram = ram.min(1400); }
    let mut a: Vec<String> = vec![format!("-Xms{ram}M"), format!("-Xmx{ram}M")];
    if java.bits == 32 {
        a.extend(["-XX:+UseSerialGC".into(), "-XX:+DisableExplicitGC".into()]);
    } else if cfg.tweak(zgc_key()) && ram >= 8192 && java.major >= 17 {
        a.extend(ZGC.iter().map(|s| s.to_string()));
        if java.major <= 23 { a.push("-XX:+ZGenerational".into()); }
    } else {
        a.extend(G1.iter().map(|s| s.to_string()));
    }
    if IS_LINUX && cfg.tweak("linux_thp") {
        if platform::thp_available() { a.push("-XX:+UseTransparentHugePages".into()); }
        if platform::numa_nodes() > 1 { a.extend(["-XX:+UseNUMA".into(), "-XX:+UseNUMAInterleaving".into()]); }
    }
    a.push("-Dorg.lwjgl.util.NoChecks=true".into());
    a.push("-Dlog4j2.formatMsgNoLookups=true".into()); // Log4Shell mitigation for MC 1.12–1.18
    a.push("-Dfile.encoding=UTF-8".into());
    if IS_LINUX && cfg.tweak("linux_system_glfw") {
        if let Some(g) = find_lib(&["libglfw.so.3", "libglfw.so"]) { a.push(format!("-Dorg.lwjgl.glfw.libname={g}")); }
    }
    a
}

/// (variables to set, variables to remove)
pub fn launch_env(cfg: &Config) -> (Vec<(String, String)>, Vec<String>) {
    let mut set: Vec<(String, String)> = vec![];
    let mut rm: Vec<String> = vec![];
    if !IS_LINUX { return (set, rm); }
    rm.extend(["_JAVA_OPTIONS".into(), "JAVA_TOOL_OPTIONS".into()]); // often overrides the launcher's -Xmx
    let vendors = platform::gpu_vendors();
    let mut s = |k: &str, v: &str| set.push((k.to_string(), v.to_string()));
    if cfg.tweak("linux_glthread") { s("mesa_glthread", "true"); s("__GL_THREADED_OPTIMIZATIONS", "1"); }
    if cfg.tweak("linux_shader_cache") {
        let d = crate::paths::shader_cache_dir();
        let _ = std::fs::create_dir_all(&d);
        let d = d.to_string_lossy().into_owned();
        s("MESA_SHADER_CACHE_DIR", &d); s("MESA_SHADER_CACHE_MAX_SIZE", "4G");
        s("__GL_SHADER_DISK_CACHE", "1"); s("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1"); s("__GL_SHADER_DISK_CACHE_PATH", &d);
    }
    if cfg.tweak("linux_no_vsync") { s("vblank_mode", "0"); s("__GL_SYNC_TO_VBLANK", "0"); }
    if cfg.tweak("linux_wm_fix") { s("_JAVA_AWT_WM_NONREPARENTING", "1"); }
    if cfg.tweak("linux_dgpu") {
        if vendors.iter().any(|v| v == "nvidia") { s("__NV_PRIME_RENDER_OFFLOAD", "1"); s("__GLX_VENDOR_LIBRARY_NAME", "nvidia"); s("__VK_LAYER_NV_optimus", "NVIDIA_only"); }
        else { s("DRI_PRIME", "1"); }
    }
    if cfg.tweak("linux_allocator") {
        if let Some(l) = find_lib(&["libjemalloc.so.2", "libjemalloc.so", "libmimalloc.so.2", "libmimalloc.so"]) {
            let cur = std::env::var("LD_PRELOAD").unwrap_or_default();
            s("LD_PRELOAD", &format!("{cur} {l}").trim().to_string());
        }
    }
    (set, rm)
}

pub fn launch_prefix(cfg: &Config) -> Vec<String> {
    let mut p: Vec<String> = vec![];
    if IS_LINUX {
        if cfg.tweak("linux_gamemode") && platform::which("gamemoderun").is_some() { p.push("gamemoderun".into()); }
        if cfg.tweak("linux_mangohud") && platform::which("mangohud").is_some() { p.push("mangohud".into()); }
        if cfg.tweak("linux_dgpu") && platform::which("prime-run").is_some() && platform::gpu_vendors().iter().any(|v| v == "nvidia") { p.insert(0, "prime-run".into()); }
        if cfg.tweak("linux_high_priority") && platform::which("nice").is_some() { let mut n = vec!["nice".to_string(), "-n".into(), "-5".into()]; n.extend(p); p = n; }
    } else if IS_MAC {
        if cfg.tweak("mac_caffeinate") && platform::which("caffeinate").is_some() { p.extend(["caffeinate".into(), "-i".into()]); }
        if cfg.tweak("mac_high_priority") && platform::which("nice").is_some() { let mut n = vec!["nice".to_string(), "-n".into(), "-5".into()]; n.extend(p); p = n; }
    }
    p
}

/// Describes the active tuning (written to the Console).
pub fn describe_setup(cfg: &Config) -> Vec<String> {
    let mut v = vec![];
    let pf = launch_prefix(cfg);
    if !pf.is_empty() { v.push(format!("Command prefix: {}", pf.join(" "))); }
    let (set, _) = launch_env(cfg);
    if !set.is_empty() { v.push(format!("Environment variables: {}", set.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", "))); }
    v
}

// ---------------------------------------------------------------- Windows
fn reg_add(key: &str, name: &str, kind: &str, data: &str) -> bool {
    platform::run_capture("reg", &["add", key, "/v", name, "/t", kind, "/d", data, "/f"]).is_some()
}

/// Applies Windows tuning before launch; returns the process creation flags and the power plan to restore.
pub fn prepare_windows(cfg: &Config, java: &Path, ctx: &Ctx) -> (u32, Option<String>) {
    if !IS_WINDOWS { return (0, None); }
    let legacy = platform::is_legacy_windows();
    let mut done: Vec<&str> = vec![];
    let exe = java.to_string_lossy().into_owned();
    if cfg.tweak("win_gpu_pref") && !legacy && reg_add(r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", &exe, "REG_SZ", "GpuPreference=2;") { done.push("high-performance GPU"); }
    if cfg.tweak("win_gamemode") && !legacy && reg_add(r"HKCU\Software\Microsoft\GameBar", "AutoGameModeEnabled", "REG_DWORD", "1") { done.push("Game Mode"); }
    if cfg.tweak("win_disable_dvr") && !legacy && reg_add(r"HKCU\System\GameConfigStore", "GameDVR_Enabled", "REG_DWORD", "0") { done.push("Game DVR off"); }
    if cfg.tweak("win_disable_fso") && !legacy && reg_add(r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers", &exe, "REG_SZ", "~ DISABLEDXMAXIMIZEDWINDOWEDMODE") { done.push("Fullscreen Optimizations off"); }
    let mut restore = None;
    if cfg.tweak("win_power_plan") {
        let cur = platform::run_capture("powercfg", &["/getactivescheme"]).and_then(|s| s.split_whitespace().find(|w| w.len() == 36 && w.matches('-').count() == 4).map(String::from));
        if let Some(cur) = cur {
            if platform::run_capture("powercfg", &["/setactive", "SCHEME_MIN"]).is_some() { restore = Some(cur); done.push("High performance power plan"); }
        }
    }
    let prio = cfg.tweak("win_high_priority");
    if prio { done.push("high CPU priority"); }
    if !done.is_empty() { ctx.dim(format!("Windows tuning: {}", done.join(", "))); }
    // CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW (| HIGH_PRIORITY_CLASS)
    (0x0000_0200 | 0x0800_0000 | if prio { 0x0000_0080 } else { 0 }, restore)
}

pub fn restore_power_plan(guid: &str) { let _ = platform::run_capture("powercfg", &["/setactive", guid]); }

// ---------------------------------------------------------------- launch
pub struct GameAuth { pub name: String, pub uuid: String, pub token: String, pub microsoft: bool }

pub struct Started { pub child: std::process::Child, pub log_path: PathBuf, pub power_restore: Option<String>, pub command_preview: String }

pub fn start(ctx: &Ctx, cfg: &Config, version_id: &str, game_dir: &Path, java: &JavaInfo, auth: &GameAuth, ram_mb: u32, features: Features) -> Res<Started> {
    let mc = cfg.mc_path();
    std::fs::create_dir_all(game_dir).map_err(|e| e.to_string())?;
    let params = LaunchParams {
        mc_dir: &mc, game_dir, version_id, username: &auth.name, uuid: &auth.uuid, access_token: &auth.token,
        user_type: if auth.microsoft { "msa" } else { "legacy" }, xuid: "", client_id: "",
        jvm_extra: jvm_flags(cfg, ram_mb, java), features, launcher_name: "ArchClient", launcher_version: crate::paths::APP_VERSION,
    };
    let cmd = mojang::build_launch(&params)?;
    let exe = crate::java::game_exe(&java.exe);
    let prefix = launch_prefix(cfg);
    let mut argv: Vec<String> = prefix;
    argv.push(exe.to_string_lossy().into_owned());
    argv.extend(cmd.args);
    let preview = crate::secure::redact(&argv.join(" "));
    for l in describe_setup(cfg) { ctx.dim(l); }
    let (flags, restore) = prepare_windows(cfg, &exe, ctx);

    let log_dir = crate::paths::game_log_dir();
    std::fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    prune_logs(&log_dir, 12);
    let safe: String = auth.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let log_path = log_dir.join(format!("game-{safe}-{}.log", crate::util::now_secs()));
    // The game writes stdout to a FILE so closing the launcher neither kills the game nor causes SIGPIPE.
    let logf = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let logf2 = logf.try_clone().map_err(|e| e.to_string())?;
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]).current_dir(game_dir).stdin(Stdio::null()).stdout(logf).stderr(logf2);
    let (set, rm) = launch_env(cfg);
    for k in rm { c.env_remove(k); }
    for (k, v) in set { c.env(k, v); }
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; c.process_group(0); }
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(flags); }
    #[cfg(not(windows))]
    let _ = flags;
    let child = c.spawn().map_err(|e| { if let Some(g) = &restore { restore_power_plan(g); } format!("Could not start Java ({}): {e}", exe.display()) })?;
    Ok(Started { child, log_path, power_restore: restore, command_preview: preview })
}

fn prune_logs(dir: &Path, keep: usize) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut v: Vec<_> = rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("game-")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, p) in v.into_iter().skip(keep) { let _ = std::fs::remove_file(p); }
    }
}

/// Reads the new part of the game log file since `*pos`.
pub fn read_new_log(path: &Path, pos: &mut u64) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len < *pos { *pos = 0; }
    if f.seek(SeekFrom::Start(*pos)).is_err() { return vec![]; }
    let mut buf = Vec::new();
    let _ = f.take(256 * 1024).read_to_end(&mut buf);
    // only take up to the last complete line
    let cut = buf.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
    *pos += cut as u64;
    String::from_utf8_lossy(&buf[..cut]).lines().map(|l| crate::secure::redact(l)).collect()
}
