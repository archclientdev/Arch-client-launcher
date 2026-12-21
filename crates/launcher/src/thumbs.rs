//! Thumbnail pipeline for Modrinth lists: worker threads, an on-disk cache of downscaled PNGs and decoders for
//! PNG, JPEG, WebP and GIF (Modrinth serves all of them). Images are downscaled before they become textures.
use crate::app::Msg;
use eframe::egui::{self, Color32, ColorImage};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

const MAX_DOWNLOAD: usize = 8 * 1024 * 1024;
const MAX_SIDE: usize = 160;
const MAX_PIXELS: u64 = 16_000_000;

pub struct Raw { pub w: usize, pub h: usize, pub rgba: Vec<u8> }

/// Starts the worker threads and returns the queue used to request thumbnails.
pub fn start(tx: Sender<Msg>, ctx: egui::Context) -> Sender<String> {
    let (jtx, jrx) = channel::<String>();
    let jrx = Arc::new(Mutex::new(jrx));
    for i in 0..4 {
        let (jrx, tx, ctx) = (jrx.clone(), tx.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name(format!("thumb-{i}")).spawn(move || loop {
            let url = match jrx.lock().ok().and_then(|r| r.recv().ok()) { Some(u) => u, None => break };
            let img = load(&url).map(to_color_image);
            let _ = tx.send(Msg::Thumb(url, img));
            ctx.request_repaint();
        });
    }
    jtx
}

fn cache_path(url: &str) -> PathBuf { archcore::paths::cache_dir().join("thumbs").join(format!("{}.png", archcore::net::url_hash(url))) }

fn load(url: &str) -> Option<Raw> {
    let cp = cache_path(url);
    if let Ok(b) = std::fs::read(&cp) { if let Some(r) = decode_png(&b) { return Some(r); } }
    let bytes = archcore::net::get_bytes(url, MAX_DOWNLOAD).ok()?;
    let raw = downscale(decode_any(&bytes)?, MAX_SIDE);
    let _ = write_png(&cp, &raw); // best effort: a missing cache only costs a re-download
    Some(raw)
}

pub fn decode_any(b: &[u8]) -> Option<Raw> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) { decode_png(b) }
    else if b.starts_with(&[0xFF, 0xD8]) { decode_jpeg(b) }
    else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { decode_webp(b) }
    else if b.starts_with(b"GIF8") { decode_gif(b) }
    else { None }
}

fn decode_png(b: &[u8]) -> Option<Raw> {
    let mut d = png::Decoder::new(b);
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().ok()?;
    if (r.info().width as u64) * (r.info().height as u64) > MAX_PIXELS { return None; }
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    let px = &buf[..i.buffer_size()];
    let rgba = match i.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
        _ => return None,
    };
    Some(Raw { w: i.width as usize, h: i.height as usize, rgba })
}

fn decode_jpeg(b: &[u8]) -> Option<Raw> {
    let mut d = jpeg_decoder::Decoder::new(b);
    let px = d.decode().ok()?;
    let i = d.info()?;
    if (i.width as u64) * (i.height as u64) > MAX_PIXELS { return None; }
    let rgba = match i.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
        _ => return None,
    };
    Some(Raw { w: i.width as usize, h: i.height as usize, rgba })
}

fn decode_webp(b: &[u8]) -> Option<Raw> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).ok()?;
    let (w, h) = d.dimensions();
    if (w as u64) * (h as u64) > MAX_PIXELS { return None; }
    let mut buf = vec![0u8; d.output_buffer_size()?];
    if d.is_animated() { d.read_frame(&mut buf).ok()?; } else { d.read_image(&mut buf).ok()?; }
    let n = (w * h) as usize;
    let rgba = if buf.len() >= n * 4 { buf[..n * 4].to_vec() } else if buf.len() >= n * 3 { buf.chunks(3).take(n).flat_map(|c| [c[0], c[1], c[2], 255]).collect() } else { return None };
    Some(Raw { w: w as usize, h: h as usize, rgba })
}

fn decode_gif(b: &[u8]) -> Option<Raw> {
    let mut o = gif::DecodeOptions::new();
    o.set_color_output(gif::ColorOutput::RGBA);
    let mut d = o.read_info(std::io::Cursor::new(b)).ok()?;
    let f = d.read_next_frame().ok()??;
    let (w, h) = (f.width as usize, f.height as usize);
    if (w * h) as u64 > MAX_PIXELS || f.buffer.len() < w * h * 4 { return None; }
    Some(Raw { w, h, rgba: f.buffer[..w * h * 4].to_vec() })
}

/// Box-filter downscale (alpha-weighted) so that the longest side is at most `max`.
pub fn downscale(r: Raw, max: usize) -> Raw {
    let big = r.w.max(r.h);
    if big <= max || r.w == 0 || r.h == 0 { return r; }
    let (tw, th) = (((r.w * max) / big).max(1), ((r.h * max) / big).max(1));
    let mut out = vec![0u8; tw * th * 4];
    for ty in 0..th {
        let (y0, y1) = (ty * r.h / th, (((ty + 1) * r.h) / th).max(ty * r.h / th + 1).min(r.h));
        for tx in 0..tw {
            let (x0, x1) = (tx * r.w / tw, (((tx + 1) * r.w) / tw).max(tx * r.w / tw + 1).min(r.w));
            let (mut sr, mut sg, mut sb, mut sa, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in y0..y1 { for x in x0..x1 {
                let p = &r.rgba[(y * r.w + x) * 4..(y * r.w + x) * 4 + 4];
                let a = p[3] as u64;
                sr += p[0] as u64 * a; sg += p[1] as u64 * a; sb += p[2] as u64 * a; sa += a; n += 1;
            } }
            let o = (ty * tw + tx) * 4;
            if sa > 0 { out[o] = (sr / sa) as u8; out[o + 1] = (sg / sa) as u8; out[o + 2] = (sb / sa) as u8; }
            out[o + 3] = (sa / n.max(1)) as u8;
        }
    }
    Raw { w: tw, h: th, rgba: out }
}

fn write_png(path: &PathBuf, r: &Raw) -> Result<(), String> {
    if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("tmp");
    {
        let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), r.w as u32, r.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut w| w.write_image_data(&r.rgba)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Premultiplies in gamma space (CSS-style) so soft icon edges are not brightened; see `theme::with_alpha`.
pub fn premultiply(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    if a == 255 { return Color32::from_rgb(r, g, b); }
    let m = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(m(r), m(g), m(b), a)
}

pub fn to_color_image(r: Raw) -> ColorImage {
    ColorImage { size: [r.w, r.h], pixels: r.rgba.chunks_exact(4).map(|p| premultiply(p[0], p[1], p[2], p[3])).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downscale_keeps_aspect_and_colour() {
        let r = Raw { w: 400, h: 200, rgba: [10u8, 20, 30, 255].repeat(400 * 200) };
        let d = downscale(r, 160);
        assert_eq!((d.w, d.h), (160, 80));
        assert_eq!(&d.rgba[0..4], &[10, 20, 30, 255]);
    }
    #[test]
    fn rejects_unknown_formats() { assert!(decode_any(b"<svg></svg>").is_none() && decode_any(&[]).is_none()); }
    #[test]
    fn webp_and_gif_decode() {
        // 1x1 lossless WebP (white) and a 1x1 GIF (red), generated with Pillow
        let webp: &[u8] = &[82, 73, 70, 70, 30, 0, 0, 0, 87, 69, 66, 80, 86, 80, 56, 76, 17, 0, 0, 0, 47, 0, 0, 0, 0, 7, 208, 255, 254, 247, 191, 255, 129, 136, 232, 127, 0, 0];
        let r = decode_any(webp).expect("webp");
        assert_eq!((r.w, r.h), (1, 1));
        assert_eq!(&r.rgba[0..3], &[255, 255, 255]);
        let gif: &[u8] = &[71, 73, 70, 56, 55, 97, 1, 0, 1, 0, 129, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 8, 4, 0, 1, 4, 4, 0, 59];
        let g = decode_any(gif).expect("gif");
        assert_eq!((g.w, g.h), (1, 1));
        assert_eq!(&g.rgba[0..3], &[255, 0, 0]);
    }
}
