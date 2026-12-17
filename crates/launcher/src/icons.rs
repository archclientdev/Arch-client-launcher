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
    Some(ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &buf[..info.buffer_size()]))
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
    let img = ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &rgba);
    Some((ctx.load_texture(name, img, TextureOptions::LINEAR), [info.width as f32, info.height as f32]))
}

/// Decodes a PNG or JPEG (Modrinth thumbnail) into a ColorImage.
pub fn decode_thumb(bytes: &[u8]) -> Option<ColorImage> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut d = png::Decoder::new(bytes);
        d.set_transformations(png::Transformations::EXPAND);
        let mut r = d.read_info().ok()?;
        if (r.info().width as u64) * (r.info().height as u64) > 4_000_000 { return None; }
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
        Some(ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &rgba))
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        let px = d.decode().ok()?;
        let i = d.info()?;
        if (i.width as u64) * (i.height as u64) > 4_000_000 { return None; }
        let rgba: Vec<u8> = match i.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
            _ => return None,
        };
        Some(ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &rgba))
    } else { None }
}
