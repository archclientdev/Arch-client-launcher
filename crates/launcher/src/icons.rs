//! Embedded Lucide icons as white PNGs in several sizes, tinted at draw time. The closest size for the pixel density is chosen so they stay crisp.
use crate::gen::icons_data::ICONS;
use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureId, TextureOptions};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SIZES: [u32; 4] = [24, 32, 48, 72];
static CACHE: OnceLock<Mutex<HashMap<(&'static str, usize), TextureHandle>>> = OnceLock::new();

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut d = png::Decoder::new(bytes);
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight { return None; }
    Some(premul_image(info.width as usize, info.height as usize, &buf[..info.buffer_size()]))
}

fn texture(ctx: &egui::Context, name: &str, px: f32) -> Option<TextureId> {
    let (key, sizes) = ICONS.iter().find(|(n, _)| *n == name)?;
    let idx = SIZES.iter().position(|s| *s as f32 >= px).unwrap_or(SIZES.len() - 1);
    let mut c = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(t) = c.get(&(*key, idx)) { return Some(t.id()); }
    let img = decode(sizes[idx])?;
    let h = ctx.load_texture(format!("icon-{key}-{idx}"), img, TextureOptions::LINEAR);
    let id = h.id();
    c.insert((*key, idx), h);
    Some(id)
}

/// Draws icon `name` in a square centred on `center` with side `size` points.
pub fn paint(ui: &egui::Ui, name: &str, center: egui::Pos2, size: f32, color: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let Some(id) = texture(ui.ctx(), name, size * ppp) else { return };
    let rect = Rect::from_center_size(center, egui::vec2(size, size));
    ui.painter().image(id, rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);
}

pub fn has(name: &str) -> bool { ICONS.iter().any(|(n, _)| *n == name) }

/// Loads any PNG (RGB/RGBA/grey) as a texture; used for the logo.
pub fn load_png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<(TextureHandle, [f32; 2])> {
    let mut d = png::Decoder::new(bytes);
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
        _ => return None,
    };
    let img = premul_image(info.width as usize, info.height as usize, &rgba);
    Some((ctx.load_texture(name, img, TextureOptions::LINEAR), [info.width as f32, info.height as f32]))
}

/// RGBA8 (straight alpha) to an egui image, premultiplied in gamma space so soft edges are not brightened.
pub fn premul_image(w: usize, h: usize, rgba: &[u8]) -> ColorImage {
    ColorImage { size: [w, h], pixels: rgba.chunks_exact(4).map(|p| crate::thumbs::premultiply(p[0], p[1], p[2], p[3])).collect() }
}
