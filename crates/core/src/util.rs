//! Shared types: results, log levels and the background-task context (log + progress + cancel).
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type Res<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level { Info, Ok, Warn, Error, Dim }

#[derive(Clone)]
pub struct Ctx {
    log: Arc<dyn Fn(Level, &str) + Send + Sync>,
    prog: Arc<dyn Fn(u64, u64) + Send + Sync>,
    pub cancel: Arc<AtomicBool>,
}

impl Ctx {
    pub fn new(log: impl Fn(Level, &str) + Send + Sync + 'static, prog: impl Fn(u64, u64) + Send + Sync + 'static) -> Self {
        Ctx { log: Arc::new(log), prog: Arc::new(prog), cancel: Arc::new(AtomicBool::new(false)) }
    }
    /// Silent context (for tests).
    pub fn quiet() -> Self { Ctx::new(|_, _| {}, |_, _| {}) }
    /// Context that prints to stderr (used by `--selftest`).
    pub fn stderr() -> Self {
        Ctx::new(|l, m| eprintln!("[{:?}] {}", l, m), |_, _| {})
    }
    pub fn log(&self, l: Level, m: &str) { (self.log)(l, m) }
    pub fn info(&self, m: impl AsRef<str>) { self.log(Level::Info, m.as_ref()) }
    pub fn ok(&self, m: impl AsRef<str>) { self.log(Level::Ok, m.as_ref()) }
    pub fn warn(&self, m: impl AsRef<str>) { self.log(Level::Warn, m.as_ref()) }
    pub fn err(&self, m: impl AsRef<str>) { self.log(Level::Error, m.as_ref()) }
    pub fn dim(&self, m: impl AsRef<str>) { self.log(Level::Dim, m.as_ref()) }
    pub fn progress(&self, done: u64, total: u64) { (self.prog)(done, total) }
    pub fn cancelled(&self) -> bool { self.cancel.load(Ordering::Relaxed) }
    pub fn check_cancel(&self) -> Res<()> { if self.cancelled() { Err("cancelled".into()) } else { Ok(()) } }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn human_size(n: u64) -> String {
    let mut v = n as f64;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 || u == "TB" { return if u == "B" { format!("{} B", n) } else { format!("{:.1} {}", v, u) }; }
        v /= 1024.0;
    }
    unreachable!()
}

/// Atomic write: write to .tmp then rename, so a power loss never corrupts the old file.
pub fn write_atomic(path: &std::path::Path, data: &[u8], private: bool) -> Res<()> {
    if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(|e| format!("{}: {e}", tmp.display()))?;
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = private;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Writes an error report into the error_logs folder (like the Python version) and returns its path.
pub fn write_error_log(title: &str, detail: &str) -> Option<std::path::PathBuf> {
    let dir = crate::paths::error_log_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let name = format!("error-{}.log", now_secs());
    let p = dir.join(name);
    let body = format!("{title}\nArch Client {} · {} · {}\n\n{detail}\n", crate::paths::APP_VERSION, crate::platform::os_label(), crate::platform::arch_label());
    std::fs::write(&p, crate::secure::redact(&body)).ok()?;
    // keep at most 30 files
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut v: Vec<_> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        v.sort();
        while v.len() > 30 { let (_, old) = v.remove(0); let _ = std::fs::remove_file(old); }
    }
    Some(p)
}
