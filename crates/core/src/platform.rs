//! Detects the OS, architecture, RAM, GPU and display session, with a dedicated branch per OS.
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os { Linux, Windows, MacOs }

pub const OS: Os = if cfg!(windows) { Os::Windows } else if cfg!(target_os = "macos") { Os::MacOs } else { Os::Linux };
pub const IS_WINDOWS: bool = cfg!(windows);
pub const IS_MAC: bool = cfg!(target_os = "macos");
pub const IS_LINUX: bool = !cfg!(windows) && !cfg!(target_os = "macos");

/// Architecture name as used by Adoptium: x64, x32, aarch64.
pub fn adoptium_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") { "x64" }
    else if cfg!(target_arch = "x86") { "x32" }
    else if cfg!(target_arch = "aarch64") { "aarch64" }
    else { "x64" }
}

pub fn arch_label() -> &'static str {
    if cfg!(target_arch = "x86_64") { "x64" }
    else if cfg!(target_arch = "x86") { "x86" }
    else if cfg!(target_arch = "aarch64") { "arm64" }
    else { std::env::consts::ARCH }
}

pub fn is_musl() -> bool {
    IS_LINUX && (Path::new("/lib/ld-musl-x86_64.so.1").exists() || Path::new("/lib/ld-musl-aarch64.so.1").exists())
}

/// Runs a command hidden and returns stdout (None on failure or if the command is missing).
pub fn run_capture(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    hide_window(&mut c);
    let out = c.output().ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(windows)]
pub fn hide_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
pub fn hide_window(_c: &mut Command) {}

pub fn which(cmd: &str) -> Option<std::path::PathBuf> {
    let exts: Vec<String> = if IS_WINDOWS {
        std::env::var("PATHEXT").unwrap_or(".EXE;.CMD;.BAT".into()).split(';').map(|s| s.to_lowercase()).collect()
    } else { vec![String::new()] };
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        for e in &exts {
            let p = dir.join(format!("{cmd}{e}"));
            if p.is_file() { return Some(p); }
        }
    }
    None
}

pub fn cpu_cores() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

pub fn session_type() -> String {
    if IS_WINDOWS { return "Windows".into(); }
    if IS_MAC { return "macOS".into(); }
    match std::env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase().as_str() {
        "wayland" => "Wayland".into(),
        "x11" => "X11".into(),
        _ => if std::env::var_os("WAYLAND_DISPLAY").is_some() { "Wayland".into() }
             else if std::env::var_os("DISPLAY").is_some() { "X11".into() } else { "tty".into() },
    }
}

// ---------------------------------------------------------------- RAM
#[cfg(windows)]
fn mem_status() -> Option<(u64, u64)> {
    #[repr(C)]
    struct MemEx { len: u32, load: u32, total: u64, avail: u64, tpf: u64, apf: u64, tv: u64, av: u64, aev: u64 }
    #[link(name = "kernel32")]
    extern "system" { fn GlobalMemoryStatusEx(m: *mut MemEx) -> i32; }
    let mut m = MemEx { len: std::mem::size_of::<MemEx>() as u32, load: 0, total: 0, avail: 0, tpf: 0, apf: 0, tv: 0, av: 0, aev: 0 };
    // SAFETY: the struct is initialized with the size the API requires.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { Some((m.total >> 20, m.avail >> 20)) } else { None }
}

#[cfg(target_os = "macos")]
fn mem_status() -> Option<(u64, u64)> {
    let total: u64 = run_capture("sysctl", &["-n", "hw.memsize"])?.trim().parse().ok()?;
    let vm = run_capture("vm_stat", &[])?;
    let page: u64 = vm.lines().next().and_then(|l| l.split("page size of ").nth(1)).and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(4096);
    let mut free = 0u64;
    for l in vm.lines() {
        if l.starts_with("Pages free") || l.starts_with("Pages inactive") || l.starts_with("Pages speculative") {
            if let Some(n) = l.split(':').nth(1) { free += n.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0); }
        }
    }
    Some((total >> 20, (free * page) >> 20))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn mem_status() -> Option<(u64, u64)> {
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    let get = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok());
    Some((get("MemTotal:")? / 1024, get("MemAvailable:").or_else(|| get("MemFree:"))? / 1024))
}

pub fn total_ram_mb() -> u64 { mem_status().map(|m| m.0).unwrap_or(0) }
pub fn available_ram_mb() -> u64 { mem_status().map(|m| m.1).unwrap_or(0) }

/// Suggested game RAM: ~50% of system RAM, rounded to 512 MB, between 1 GB and 8 GB.
pub fn suggest_ram_mb() -> u32 {
    let t = total_ram_mb();
    if t == 0 { return 3072; }
    ((((t / 2).clamp(1024, 8192)) / 512) * 512) as u32
}

/// Never allocate more than 75% of system RAM (avoids the OOM killer / the OS closing the game).
pub fn clamp_ram_mb(ram: u32) -> u32 {
    let t = total_ram_mb();
    if t > 0 && (ram as u64) > t * 3 / 4 { return ((t * 3 / 4 / 512) * 512).max(1024) as u32; }
    ram
}

// ---------------------------------------------------------------- GPU / CPU
pub fn gpu_vendors() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    if IS_LINUX {
        if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if !n.starts_with("card") || n.contains('-') { continue; }
                let id = std::fs::read_to_string(e.path().join("device/vendor")).unwrap_or_default();
                let name = match id.trim() { "0x10de" => "nvidia", "0x1002" => "amd", "0x8086" => "intel", _ => continue };
                if !v.iter().any(|x| x == name) { v.push(name.into()); }
            }
        }
    } else if IS_WINDOWS {
        if let Some(o) = run_capture("wmic", &["path", "win32_VideoController", "get", "name"]) {
            for l in o.lines().skip(1) {
                let l = l.trim().to_lowercase();
                for (k, n) in [("nvidia", "nvidia"), ("amd", "amd"), ("radeon", "amd"), ("intel", "intel")] {
                    if l.contains(k) && !v.iter().any(|x| x == n) { v.push(n.into()); }
                }
            }
        }
    } else if IS_MAC {
        if let Some(o) = run_capture("system_profiler", &["SPDisplaysDataType"]) {
            for l in o.lines() {
                if let Some(n) = l.trim().strip_prefix("Chipset Model:") { v.push(n.trim().to_string()); }
            }
        }
    }
    v
}

pub fn gpu_label() -> String {
    let v = gpu_vendors();
    if v.is_empty() { return "GPU".into(); }
    v.iter().map(|s| match s.as_str() { "nvidia" => "NVIDIA".to_string(), "amd" => "AMD".to_string(), "intel" => "Intel".to_string(), o => o.to_string() })
        .collect::<Vec<_>>().join(" + ")
}

pub fn cpu_governor() -> Option<String> {
    if !IS_LINUX { return None; }
    std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").ok().map(|s| s.trim().to_string())
}

pub fn thp_available() -> bool {
    IS_LINUX && std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled").map(|s| !s.contains("[never]")).unwrap_or(false)
}

pub fn numa_nodes() -> usize {
    if !IS_LINUX { return 1; }
    std::fs::read_dir("/sys/devices/system/node").map(|rd| rd.flatten().filter(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        n.starts_with("node") && n[4..].chars().all(|c| c.is_ascii_digit())
    }).count()).unwrap_or(1).max(1)
}

/// OS name for display (Windows 7/8.1/10/11, macOS x, Linux distro).
pub fn os_label() -> String {
    if IS_LINUX {
        if let Ok(s) = std::fs::read_to_string("/etc/os-release") {
            if let Some(l) = s.lines().find(|l| l.starts_with("PRETTY_NAME=")) {
                return l[12..].trim_matches('"').to_string();
            }
        }
        return "Linux".into();
    }
    if IS_MAC {
        return format!("macOS {}", run_capture("sw_vers", &["-productVersion"]).unwrap_or_default().trim());
    }
    windows_label()
}

pub fn windows_label() -> String {
    if !IS_WINDOWS { return String::new(); }
    let out = run_capture("cmd", &["/C", "ver"]).unwrap_or_default();
    // "Microsoft Windows [Version 10.0.22631.3007]"
    let ver = out.split("Version").nth(1).unwrap_or("").trim().trim_end_matches(']').trim().to_string();
    let mut it = ver.split('.');
    let (maj, min, build): (u32, u32, u32) = (
        it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
        it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
        it.next().and_then(|v| v.parse().ok()).unwrap_or(0));
    match (maj, min) {
        (10, 0) if build >= 22000 => "Windows 11".into(),
        (10, 0) => "Windows 10".into(),
        (6, 3) => "Windows 8.1".into(),
        (6, 2) => "Windows 8".into(),
        (6, 1) => "Windows 7".into(),
        _ => "Windows".into(),
    }
}

/// Legacy Windows (7/8/8.1): no modern WebView2 and some Windows 10+ tweaks are unavailable.
pub fn is_legacy_windows() -> bool {
    IS_WINDOWS && matches!(windows_label().as_str(), "Windows 7" | "Windows 8" | "Windows 8.1")
}

pub fn open_url(url: &str) {
    // Only http(s) is allowed so this cannot be abused to open arbitrary commands or files.
    if !(url.starts_with("https://") || url.starts_with("http://")) { return; }
    let mut c = if IS_WINDOWS { let mut c = Command::new("rundll32"); c.args(["url.dll,FileProtocolHandler", url]); c }
        else if IS_MAC { let mut c = Command::new("open"); c.arg(url); c }
        else { let mut c = Command::new("xdg-open"); c.arg(url); c };
    hide_window(&mut c);
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn open_path(p: &Path) {
    let mut c = if IS_WINDOWS { let mut c = Command::new("explorer"); c.arg(p); c }
        else if IS_MAC { let mut c = Command::new("open"); c.arg(p); c }
        else { let mut c = Command::new("xdg-open"); c.arg(p); c };
    hide_window(&mut c);
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Folder / file pickers built on each OS's own tools (no extra GUI library needed).
pub fn pick_folder(title: &str) -> Option<String> {
    let out = if IS_WINDOWS {
        let ps = format!("Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='{}'; if($d.ShowDialog() -eq 'OK'){{$d.SelectedPath}}", title.replace('\'', ""));
        run_capture("powershell", &["-NoProfile", "-STA", "-Command", &ps])
    } else if IS_MAC {
        run_capture("osascript", &["-e", &format!("POSIX path of (choose folder with prompt \"{}\")", title.replace('"', ""))])
    } else if which("zenity").is_some() {
        run_capture("zenity", &["--file-selection", "--directory", &format!("--title={title}")])
    } else if which("kdialog").is_some() {
        run_capture("kdialog", &["--getexistingdirectory", &std::env::var("HOME").unwrap_or_default()])
    } else { None };
    out.map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty())
}

pub fn pick_files(title: &str) -> Vec<String> {
    let out = if IS_WINDOWS {
        let ps = format!("Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Title='{}'; $d.Multiselect=$true; if($d.ShowDialog() -eq 'OK'){{$d.FileNames -join \"`n\"}}", title.replace('\'', ""));
        run_capture("powershell", &["-NoProfile", "-STA", "-Command", &ps])
    } else if IS_MAC {
        run_capture("osascript", &["-e", "set f to choose file with multiple selections allowed\nset o to \"\"\nrepeat with i in f\nset o to o & POSIX path of i & linefeed\nend repeat\no"])
    } else if which("zenity").is_some() {
        run_capture("zenity", &["--file-selection", "--multiple", "--separator=\n", &format!("--title={title}")])
    } else if which("kdialog").is_some() {
        run_capture("kdialog", &["--getopenfilename", &std::env::var("HOME").unwrap_or_default()])
    } else { None };
    out.map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
}
