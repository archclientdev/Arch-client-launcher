//! UI sounds: WAV data is synthesized in memory (no audio library) and played through each OS's built-in API or command.
use crate::platform::{self, IS_LINUX, IS_MAC, IS_WINDOWS};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

const SR: u32 = 44100;
pub const NAMES: &[&str] = &["hover", "click", "nav", "on", "off", "success", "error", "launch", "notify"];

struct Rng(u32);
impl Rng { fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0 } }

/// One note: the frequency glides from f0 to f1 under an attack + exponential-decay envelope, plus partials (ratio, amplitude) for a bell/wood timbre.
fn note(f0: f32, f1: f32, dur: f32, amp: f32, attack: f32, decay: f32, partials: &[(f32, f32)]) -> Vec<f32> {
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0f32; n];
    let mut phase = vec![0.0f32; partials.len()];
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let p = i as f32 / n as f32;
        let f = f0 + (f1 - f0) * p.powf(0.7);
        let a = if t < attack { t / attack } else { 1.0 } * (-(t - attack).max(0.0) * decay).exp();
        let tail = ((n - i) as f32 / (0.006 * SR as f32)).min(1.0); // avoids a click at the end of the note
        let mut s = 0.0;
        for (k, (ratio, pa)) in partials.iter().enumerate() {
            phase[k] += 2.0 * PI * f * ratio / SR as f32;
            s += phase[k].sin() * pa;
        }
        out[i] = s * a * amp * tail;
    }
    out
}

fn noise(dur: f32, amp: f32, decay: f32, seed: u32) -> Vec<f32> {
    let n = (dur * SR as f32) as usize;
    let mut r = Rng(seed);
    let mut lp = 0.0f32;
    (0..n).map(|i| { let t = i as f32 / SR as f32; lp += 0.25 * (r.next() - lp); lp * amp * (-t * decay).exp() * if i < 40 { i as f32 / 40.0 } else { 1.0 } }).collect()
}

fn mix(parts: &[(f32, Vec<f32>)]) -> Vec<f32> {
    let len = parts.iter().map(|(o, p)| (*o * SR as f32) as usize + p.len()).max().unwrap_or(0);
    let mut out = vec![0.0; len];
    for (o, p) in parts { let off = (*o * SR as f32) as usize; for (i, s) in p.iter().enumerate() { out[off + i] += s; } }
    out
}

/// Light echo (with feedback) for the "success"/"launch" sounds.
fn echo(x: &[f32], delay: f32, fb: f32, taps: usize) -> Vec<f32> {
    let d = (delay * SR as f32) as usize;
    let mut out = x.to_vec();
    out.resize(x.len() + d * taps, 0.0);
    for k in 1..=taps { let g = fb.powi(k as i32); for (i, s) in x.iter().enumerate() { out[i + d * k] += s * g; } }
    out
}

const BELL: &[(f32, f32)] = &[(1.0, 1.0), (2.76, 0.28), (5.4, 0.1)];
const SOFT: &[(f32, f32)] = &[(1.0, 1.0), (2.0, 0.22), (3.0, 0.07)];

pub fn synth(name: &str) -> Vec<f32> {
    match name {
        "hover" => note(2600.0, 2400.0, 0.018, 0.05, 0.002, 160.0, &[(1.0, 1.0)]),
        "click" => mix(&[(0.0, note(540.0, 380.0, 0.075, 0.30, 0.002, 38.0, SOFT)), (0.0, noise(0.012, 0.18, 260.0, 7))]),
        "nav" => mix(&[(0.0, note(700.0, 880.0, 0.07, 0.24, 0.003, 30.0, SOFT)), (0.035, note(880.0, 1040.0, 0.07, 0.18, 0.003, 30.0, SOFT))]),
        "on" => mix(&[(0.0, note(520.0, 520.0, 0.07, 0.26, 0.003, 32.0, SOFT)), (0.055, note(780.0, 780.0, 0.1, 0.26, 0.003, 26.0, SOFT))]),
        "off" => mix(&[(0.0, note(780.0, 780.0, 0.07, 0.24, 0.003, 32.0, SOFT)), (0.055, note(520.0, 480.0, 0.1, 0.24, 0.003, 26.0, SOFT))]),
        "success" => echo(&mix(&[(0.0, note(523.25, 523.25, 0.32, 0.22, 0.004, 9.0, BELL)), (0.085, note(659.25, 659.25, 0.32, 0.22, 0.004, 9.0, BELL)), (0.17, note(783.99, 783.99, 0.5, 0.22, 0.004, 7.0, BELL))]), 0.11, 0.32, 3),
        "error" => mix(&[(0.0, note(247.0, 233.0, 0.16, 0.30, 0.004, 14.0, SOFT)), (0.0, note(250.0, 236.0, 0.16, 0.16, 0.004, 14.0, SOFT)), (0.14, note(185.0, 165.0, 0.26, 0.30, 0.004, 10.0, SOFT)), (0.14, note(187.0, 167.0, 0.26, 0.16, 0.004, 10.0, SOFT))]),
        "launch" => echo(&mix(&[(0.0, note(180.0, 1000.0, 0.5, 0.20, 0.06, 1.6, SOFT)), (0.0, noise(0.5, 0.10, 3.0, 11)), (0.42, note(1318.5, 1318.5, 0.45, 0.16, 0.004, 8.0, BELL))]), 0.13, 0.3, 2),
        "notify" => echo(&note(1174.7, 1174.7, 0.4, 0.22, 0.003, 9.0, BELL), 0.12, 0.28, 2),
        _ => vec![],
    }
}

/// 16-bit mono 44.1 kHz WAV scaled by a 0.0–1.0 volume (peak-normalized so it never clips).
pub fn wav_bytes(name: &str, volume: f32) -> Vec<u8> {
    let mut s = synth(name);
    let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs())).max(1e-6);
    let g = (volume.clamp(0.0, 1.0) * 0.9) * if peak > 0.9 { 0.9 / peak } else { 1.0 };
    for x in s.iter_mut() { *x *= g; }
    let data: Vec<u8> = s.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let mut w = Vec::with_capacity(44 + data.len());
    w.extend(b"RIFF"); w.extend((36 + data.len() as u32).to_le_bytes()); w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes()); w.extend(1u16.to_le_bytes()); w.extend(1u16.to_le_bytes());
    w.extend(SR.to_le_bytes()); w.extend((SR * 2).to_le_bytes()); w.extend(2u16.to_le_bytes()); w.extend(16u16.to_le_bytes());
    w.extend(b"data"); w.extend((data.len() as u32).to_le_bytes()); w.extend(data);
    w
}

#[cfg(windows)]
fn play_memory(buf: &'static [u8]) {
    #[link(name = "winmm")]
    extern "system" { fn PlaySoundW(p: *const u8, h: usize, flags: u32) -> i32; }
    // SND_MEMORY | SND_ASYNC | SND_NODEFAULT
    // SAFETY: `buf` is 'static, so it stays valid while playback runs asynchronously.
    unsafe { PlaySoundW(buf.as_ptr(), 0, 0x0004 | 0x0001 | 0x0002); }
}
#[cfg(not(windows))]
fn play_memory(_: &'static [u8]) {}

fn cli_player() -> Option<(&'static str, Vec<&'static str>)> {
    if IS_MAC { return platform::which("afplay").map(|_| ("afplay", vec![])); }
    if IS_LINUX {
        for (c, a) in [("pw-play", vec![]), ("paplay", vec![]), ("aplay", vec!["-q"]), ("play", vec!["-q"])] { if platform::which(c).is_some() { return Some((c, a)); } }
    }
    None
}

#[derive(Clone)]
pub struct Sound { tx: Sender<String>, state: Arc<Mutex<(bool, u32)>> }

impl Sound {
    pub fn new(enabled: bool, volume: u32) -> Sound {
        let (tx, rx) = channel::<String>();
        let state = Arc::new(Mutex::new((enabled, volume.min(100))));
        let st = state.clone();
        std::thread::Builder::new().name("arch-sound".into()).spawn(move || {
            let player = cli_player();
            let mut cache: HashMap<(String, u32), Vec<u8>> = HashMap::new();
            let dir = crate::paths::cache_dir().join("sounds");
            let mut last_hover = std::time::Instant::now() - std::time::Duration::from_secs(1);
            while let Ok(name) = rx.recv() {
                let (on, vol) = *st.lock().unwrap();
                if !on || vol == 0 || !NAMES.contains(&name.as_str()) { continue; }
                if name == "hover" {
                    if !IS_WINDOWS || last_hover.elapsed().as_millis() < 70 { continue; } // hover is only played through the in-memory API
                    last_hover = std::time::Instant::now();
                }
                let key = (name.clone(), vol);
                let bytes = cache.entry(key).or_insert_with(|| wav_bytes(&name, vol as f32 / 100.0));
                if IS_WINDOWS {
                    // PlaySound needs the buffer to live until playback ends, so it is leaked on purpose (a few tens of KB per volume level).
                    let leaked: &'static [u8] = Box::leak(bytes.clone().into_boxed_slice());
                    play_memory(leaked);
                } else if let Some((cmd, args)) = &player {
                    let p = dir.join(format!("{name}-{vol}.wav"));
                    if !p.is_file() { let _ = std::fs::create_dir_all(&dir); let _ = std::fs::write(&p, &*bytes); }
                    let mut c = std::process::Command::new(cmd);
                    c.args(args).arg(&p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                    if let Ok(mut ch) = c.spawn() { std::thread::spawn(move || { let _ = ch.wait(); }); }
                }
            }
        }).ok();
        Sound { tx, state }
    }
    pub fn play(&self, name: &str) { let _ = self.tx.send(name.to_string()); }
    pub fn set(&self, enabled: bool, volume: u32) { *self.state.lock().unwrap() = (enabled, volume.min(100)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_sounds_valid() {
        for n in NAMES {
            let s = synth(n);
            assert!(s.len() > 500, "{n} is too short");
            assert!(s.iter().all(|x| x.is_finite()), "{n} contains NaN");
            let w = wav_bytes(n, 1.0);
            assert_eq!(&w[0..4], b"RIFF"); assert_eq!(&w[8..12], b"WAVE");
            let data = &w[44..];
            let peak = data.chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
            assert!(peak > if *n == "hover" { 500 } else { 1500 } && peak < 32767, "{n} peak {peak}");
            // no click: the first and last samples must be near 0
            assert!(i16::from_le_bytes([data[0], data[1]]).abs() < 800 && i16::from_le_bytes([data[data.len() - 2], data[data.len() - 1]]).abs() < 800, "{n} start/end is not smooth");
        }
    }
    #[test]
    fn volume_scales() {
        let p = |v: f32| wav_bytes("success", v)[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
        assert!(p(0.3) < p(1.0) / 2);
    }
}
