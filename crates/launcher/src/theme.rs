//! Palette, fonts and shared style (keeps the Python version's palette: a dark blue-grey background and a single blue accent).
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke};
use eframe::epaint::Shadow;

pub const BG_TOP: Color32 = Color32::from_rgb(0x14, 0x17, 0x1d);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x13);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xed);
pub const MUTED: Color32 = Color32::from_rgb(0x8c, 0x94, 0xa3);
pub const FAINT: Color32 = Color32::from_rgb(0x5c, 0x64, 0x72);
pub const ACCENT: Color32 = Color32::from_rgb(0x4d, 0xa3, 0xd4);
pub const ACCENT_HI: Color32 = Color32::from_rgb(0x6a, 0xb6, 0xe2);
pub const OK: Color32 = Color32::from_rgb(0x5f, 0xbd, 0x8b);
pub const WARN: Color32 = Color32::from_rgb(0xd8, 0xa5, 0x4b);
pub const ERR: Color32 = Color32::from_rgb(0xe2, 0x78, 0x82);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x11);

#[derive(Clone, Copy)]
pub enum Weight { Regular, Medium, Semi }

pub fn font(size: f32, w: Weight) -> FontId {
    FontId::new(size, match w { Weight::Regular => FontFamily::Proportional, Weight::Medium => FontFamily::Name("medium".into()), Weight::Semi => FontFamily::Name("semibold".into()) })
}
pub fn mono(size: f32) -> FontId { FontId::new(size, FontFamily::Monospace) }

/// Colour `c` with opacity `a` (0..1) CSS-style (blended in gamma space).
/// Do not use egui's Color32::from_rgba_unmultiplied / from_white_alpha: they premultiply in linear space,
/// so low alphas come out much brighter than in CSS/Qt, which the original version used.
pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let m = |v: u8| (v as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(m(c.r()), m(c.g()), m(c.b()), (a * 255.0).round() as u8)
}
pub fn white(a: f32) -> Color32 { with_alpha(Color32::WHITE, a) }
pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fd = FontDefinitions::default();
    let add = |fd: &mut FontDefinitions, name: &str, bytes: &'static [u8]| { fd.font_data.insert(name.into(), FontData::from_static(bytes)); };
    add(&mut fd, "inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf"));
    add(&mut fd, "inter-medium", include_bytes!("../../../assets/fonts/Inter-Medium.ttf"));
    add(&mut fd, "inter-semibold", include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"));
    add(&mut fd, "jbmono", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"));
    let fallback: Vec<String> = fd.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fam = |first: &str| { let mut v = vec![first.to_string()]; v.extend(fallback.iter().cloned()); v };
    fd.families.insert(FontFamily::Proportional, fam("inter"));
    fd.families.insert(FontFamily::Name("medium".into()), fam("inter-medium"));
    fd.families.insert(FontFamily::Name("semibold".into()), fam("inter-semibold"));
    let mono_fb: Vec<String> = fd.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut m = vec!["jbmono".to_string()]; m.extend(mono_fb);
    fd.families.insert(FontFamily::Monospace, m);
    ctx.set_fonts(fd);

    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgb(0x18, 0x1b, 0x22);
    v.window_stroke = Stroke::new(1.0, white(0.10));
    v.window_rounding = Rounding::same(14.0);
    v.menu_rounding = Rounding::same(10.0);
    v.window_shadow = Shadow { offset: egui::vec2(0.0, 8.0), blur: 24.0, spread: 0.0, color: Color32::from_black_alpha(110) };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = white(0.05);
    v.faint_bg_color = white(0.025);
    v.selection.bg_fill = with_alpha(ACCENT, 0.35);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT_HI;
    let r = Rounding::same(10.0);
    for (w, fill, stroke) in [
        (&mut v.widgets.inactive, white(0.05), Stroke::new(1.0, white(0.09))),
        (&mut v.widgets.hovered, white(0.085), Stroke::new(1.0, white(0.16))),
        (&mut v.widgets.active, white(0.12), Stroke::new(1.0, ACCENT)),
        (&mut v.widgets.open, white(0.085), Stroke::new(1.0, ACCENT)),
    ] { w.bg_fill = fill; w.weak_bg_fill = fill; w.bg_stroke = stroke; w.rounding = r; w.fg_stroke = Stroke::new(1.0, TEXT); }
    v.widgets.noninteractive.rounding = r;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, white(0.07));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);

    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = egui::vec2(10.0, 10.0);
    s.spacing.button_padding = egui::vec2(14.0, 8.0);
    s.spacing.interact_size.y = 36.0;
    s.spacing.slider_width = 220.0;
    s.spacing.combo_width = 170.0;
    s.spacing.scroll = egui::style::ScrollStyle::floating();
    s.spacing.scroll.bar_width = 6.0;
    s.spacing.scroll.floating_allocated_width = 0.0;
    s.animation_time = 0.12;
    ctx.set_style(s);
}
