//! Custom widgets: buttons, segmented control, toggle, pill, progress bar, card. Hover/press effects use animate_bool.
use crate::icons;
use crate::theme::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Response, Rounding, Sense, Stroke, Ui};
use std::sync::OnceLock;

static SOUND: OnceLock<archcore::sound::Sound> = OnceLock::new();
pub fn init_sound(s: archcore::sound::Sound) { let _ = SOUND.set(s); }
pub fn snd(name: &str) { if let Some(s) = SOUND.get() { s.play(name); } }
pub fn sound_set(on: bool, vol: u32) { if let Some(s) = SOUND.get() { s.set(on, vol); } }

/// Plays the hover sound when the pointer enters and the click sound when pressed.
pub fn feedback(ui: &Ui, r: &Response, click: &str) {
    let id = r.id.with("hov");
    let was: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    if r.hovered() && !was { snd("hover"); }
    ui.data_mut(|d| d.insert_temp(id, r.hovered()));
    if r.clicked() { snd(click); }
}

pub fn hover_t(ui: &Ui, r: &Response) -> f32 { ui.ctx().animate_bool_with_time(r.id.with("h"), r.hovered(), 0.12) }

pub fn label(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32, w: Weight) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s.into()).font(font(size, w)).color(color)).selectable(false))
}

pub fn text_at(ui: &Ui, pos: egui::Pos2, align: Align2, s: &str, size: f32, color: Color32, w: Weight) -> Rect {
    ui.painter().text(pos, align, s, font(size, w), color)
}

pub fn text_width(ui: &Ui, s: &str, size: f32, w: Weight) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(s.to_string(), font(size, w), Color32::WHITE).size().x)
}

pub fn ico(ui: &Ui, name: &str, c: egui::Pos2, size: f32, color: Color32) { icons::paint(ui, name, c, size, color) }

/// Left navigation button (rounded square; the active one gets a background + accent bar).
pub fn nav_button(ui: &mut Ui, icon: &str, active: bool, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
    let h = hover_t(ui, &r);
    let a = ui.ctx().animate_bool_with_time(r.id.with("act"), active, 0.18);
    let bg = lerp(white(0.0), with_alpha(ACCENT, 0.16), a).linear_multiply(1.0);
    let bg = lerp(bg, white(0.07), h * (1.0 - a));
    ui.painter().rect_filled(rect, Rounding::same(14.0), bg);
    if a > 0.01 { ui.painter().rect_filled(Rect::from_center_size(pos2(rect.left() - 14.0, rect.center().y), vec2(3.0, 22.0 * a)), Rounding::same(2.0), ACCENT); }
    ico(ui, icon, rect.center(), 22.0, lerp(lerp(MUTED, TEXT, h), ACCENT_HI, a));
    feedback(ui, &r, "nav");
    r.on_hover_text(tip)
}

pub fn icon_button(ui: &mut Ui, icon: &str, size: f32, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(size + 14.0, size + 14.0), Sense::click());
    let h = hover_t(ui, &r);
    ui.painter().rect_filled(rect, Rounding::same(9.0), white(0.08 * h));
    ico(ui, icon, rect.center(), size, lerp(MUTED, TEXT, h));
    feedback(ui, &r, "click");
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}

pub fn close_button(ui: &mut Ui) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let h = hover_t(ui, &r);
    ui.painter().rect_filled(rect, Rounding::same(9.0), lerp(white(0.0), with_alpha(ERR, 0.85), h));
    ico(ui, "x", rect.center(), 16.0, lerp(MUTED, Color32::WHITE, h));
    r
}

fn btn_base(ui: &mut Ui, label: &str, icon: Option<&str>, h_: f32, min_w: f32, enabled: bool) -> (Rect, Response) {
    let tw = text_width(ui, label, 14.0, Weight::Semi);
    let w = (tw + 36.0 + if icon.is_some() { 26.0 } else { 0.0 }).max(min_w);
    let (rect, r) = ui.allocate_exact_size(vec2(w, h_), if enabled { Sense::click() } else { Sense::hover() });
    (rect, r)
}

pub fn button_primary(ui: &mut Ui, label: &str, icon: Option<&str>, enabled: bool) -> Response {
    let (rect, r) = btn_base(ui, label, icon, 46.0, 120.0, enabled);
    let h = if enabled { hover_t(ui, &r) } else { 0.0 };
    let press = if r.is_pointer_button_down_on() && enabled { 1.0 } else { 0.0 };
    let base = if enabled { lerp(ACCENT, ACCENT_HI, h) } else { white(0.10) };
    let rect = rect.shrink(press * 1.0);
    if enabled { ui.painter().rect_filled(rect.translate(vec2(0.0, 3.0)), Rounding::same(13.0), with_alpha(ACCENT, 0.18 + 0.12 * h)); }
    ui.painter().rect_filled(rect, Rounding::same(13.0), base);
    ui.painter().rect_stroke(rect, Rounding::same(13.0), Stroke::new(1.0, white(if enabled { 0.18 } else { 0.05 })));
    let col = if enabled { ON_ACCENT } else { FAINT };
    let tw = text_width(ui, label, 14.0, Weight::Semi);
    let total = tw + if icon.is_some() { 26.0 } else { 0.0 };
    let mut x = rect.center().x - total / 2.0;
    if let Some(i) = icon { ico(ui, i, pos2(x + 9.0, rect.center().y), 18.0, col); x += 26.0; }
    text_at(ui, pos2(x, rect.center().y), Align2::LEFT_CENTER, label, 14.0, col, Weight::Semi);
    if enabled { feedback(ui, &r, "click"); }
    r
}

pub fn button_secondary(ui: &mut Ui, label: &str, icon: Option<&str>, enabled: bool) -> Response {
    let (rect, r) = btn_base(ui, label, icon, 46.0, 100.0, enabled);
    let h = if enabled { hover_t(ui, &r) } else { 0.0 };
    ui.painter().rect_filled(rect, Rounding::same(13.0), lerp(white(0.055), white(0.11), h));
    ui.painter().rect_stroke(rect, Rounding::same(13.0), Stroke::new(1.0, lerp(white(0.10), white(0.2), h)));
    let col = if enabled { lerp(TEXT, Color32::WHITE, h) } else { FAINT };
    let tw = text_width(ui, label, 14.0, Weight::Semi);
    let total = tw + if icon.is_some() { 26.0 } else { 0.0 };
    let mut x = rect.center().x - total / 2.0;
    if let Some(i) = icon { ico(ui, i, pos2(x + 9.0, rect.center().y), 18.0, col); x += 26.0; }
    text_at(ui, pos2(x, rect.center().y), Align2::LEFT_CENTER, label, 14.0, col, Weight::Semi);
    if enabled { feedback(ui, &r, "click"); }
    r
}

/// Small button (32 high) for lists.
pub fn button_small(ui: &mut Ui, label: &str, icon: Option<&str>, accent: bool, enabled: bool) -> Response {
    let (rect, r) = btn_base(ui, label, icon, 32.0, 64.0, enabled);
    let h = if enabled { hover_t(ui, &r) } else { 0.0 };
    let (bg, fg) = if !enabled { (white(0.04), FAINT) } else if accent { (lerp(ACCENT, ACCENT_HI, h), ON_ACCENT) } else { (lerp(white(0.06), white(0.12), h), TEXT) };
    ui.painter().rect_filled(rect, Rounding::same(10.0), bg);
    if !accent { ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0, white(0.1))); }
    let tw = text_width(ui, label, 13.0, Weight::Semi);
    let total = tw + if icon.is_some() { 22.0 } else { 0.0 };
    let mut x = rect.center().x - total / 2.0;
    if let Some(i) = icon { ico(ui, i, pos2(x + 8.0, rect.center().y), 15.0, fg); x += 22.0; }
    text_at(ui, pos2(x, rect.center().y), Align2::LEFT_CENTER, label, 13.0, fg, Weight::Semi);
    if enabled { feedback(ui, &r, "click"); }
    r
}

/// Segmented control with a smoothly sliding highlight. Returns the new id when the user picks one.
pub fn segmented(ui: &mut Ui, id: &str, items: &[(&str, &str, &str)], selected: &str) -> Option<String> {
    let pad = 14.0;
    let widths: Vec<f32> = items.iter().map(|(_, l, _)| text_width(ui, l, 13.5, Weight::Medium) + 22.0 + pad * 2.0 - 6.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 44.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(14.0), white(0.045));
    ui.painter().rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0, white(0.08)));
    let mut x = rect.left() + 4.0;
    let mut out = None;
    let sel_idx = items.iter().position(|i| i.0 == selected).unwrap_or(0);
    let mut starts = vec![];
    for w in &widths { starts.push(x); x += w; }
    let tx = ui.ctx().animate_value_with_time(Id::new((id, "x")), starts[sel_idx], 0.2);
    let tw = ui.ctx().animate_value_with_time(Id::new((id, "w")), widths[sel_idx], 0.2);
    let hl = Rect::from_min_size(pos2(tx, rect.top() + 4.0), vec2(tw, 36.0));
    ui.painter().rect_filled(hl, Rounding::same(10.0), with_alpha(ACCENT, 0.20));
    ui.painter().rect_stroke(hl, Rounding::same(10.0), Stroke::new(1.0, with_alpha(ACCENT, 0.55)));
    for (i, (key, label, icon)) in items.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(starts[i], rect.top() + 4.0), vec2(widths[i], 36.0));
        let r = ui.interact(cell, Id::new((id, *key)), Sense::click());
        let h = hover_t(ui, &r);
        let active = *key == selected;
        let col = if active { ACCENT_HI } else { lerp(MUTED, TEXT, h) };
        let tw_ = text_width(ui, label, 13.5, Weight::Medium);
        let total_w = 18.0 + 8.0 + tw_;
        let x0 = cell.center().x - total_w / 2.0;
        ico(ui, icon, pos2(x0 + 9.0, cell.center().y), 17.0, col);
        text_at(ui, pos2(x0 + 26.0, cell.center().y), Align2::LEFT_CENTER, label, 13.5, col, Weight::Medium);
        feedback(ui, &r, "nav");
        if r.clicked() && !active { out = Some(key.to_string()); }
    }
    out
}

/// Pick-one control as flat chips (secondary tabs such as Mods/Resource packs).
pub fn tabs(ui: &mut Ui, id: &str, items: &[(&str, String)], selected: &str) -> Option<String> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (key, label) in items {
            let tw = text_width(ui, label, 13.5, Weight::Medium);
            let (rect, r) = ui.allocate_exact_size(vec2(tw + 28.0, 34.0), Sense::click());
            let h = hover_t(ui, &r);
            let a = ui.ctx().animate_bool_with_time(Id::new((id, *key, "a")), *key == selected, 0.15);
            ui.painter().rect_filled(rect, Rounding::same(10.0), lerp(lerp(white(0.0), white(0.06), h), with_alpha(ACCENT, 0.2), a));
            if a > 0.01 { ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0, with_alpha(ACCENT, 0.5 * a))); }
            text_at(ui, rect.center(), Align2::CENTER_CENTER, label, 13.5, lerp(lerp(MUTED, TEXT, h), ACCENT_HI, a), Weight::Medium);
            feedback(ui, &r, "nav");
            if r.clicked() && *key != selected { out = Some(key.to_string()); }
        }
    });
    out
}

pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    if r.clicked() { *on = !*on; r.mark_changed(); snd(if *on { "on" } else { "off" }); }
    let a = ui.ctx().animate_bool_with_time(r.id.with("t"), *on, 0.16);
    let h = hover_t(ui, &r);
    ui.painter().rect_filled(rect, Rounding::same(12.0), lerp(lerp(white(0.10), white(0.16), h), ACCENT, a));
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), a);
    ui.painter().circle_filled(pos2(x, rect.center().y), 9.0, lerp(Color32::from_rgb(0xc9, 0xcf, 0xda), Color32::WHITE, a));
    r
}

pub fn pill(ui: &mut Ui, color: Color32, text: &str, pulse: bool) -> Response {
    let tw = text_width(ui, text, 13.0, Weight::Medium);
    let (rect, r) = ui.allocate_exact_size(vec2(tw + 46.0, 34.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(17.0), white(0.045));
    ui.painter().rect_stroke(rect, Rounding::same(17.0), Stroke::new(1.0, white(0.09)));
    let c = pos2(rect.left() + 17.0, rect.center().y);
    if pulse {
        let t = ui.input(|i| i.time) as f32;
        let k = (t * 1.6).fract();
        ui.painter().circle_filled(c, 4.5 + 6.0 * k, with_alpha(color, 0.35 * (1.0 - k)));
        ui.ctx().request_repaint();
    }
    ui.painter().circle_filled(c, 4.5, color);
    text_at(ui, pos2(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, text, 13.0, TEXT, Weight::Medium);
    r
}

/// frac = Some(0..1) or None (indeterminate → moving bar).
pub fn progress_bar(ui: &mut Ui, frac: Option<f32>, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(3.0), white(0.08));
    let t = ui.input(|i| i.time) as f32;
    match frac {
        Some(f) => {
            let w = ui.ctx().animate_value_with_time(Id::new(("pb", width as i32)), f.clamp(0.0, 1.0), 0.15) * rect.width();
            ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(w.max(6.0), 6.0)), Rounding::same(3.0), ACCENT);
        }
        None => {
            let seg = rect.width() * 0.3;
            let x = rect.left() + (rect.width() + seg) * ((t * 0.9).fract()) - seg;
            let r = Rect::from_min_max(pos2(x.max(rect.left()), rect.top()), pos2((x + seg).min(rect.right()), rect.bottom()));
            if r.width() > 0.0 { ui.painter().rect_filled(r, Rounding::same(3.0), ACCENT); }
        }
    }
    ui.ctx().request_repaint();
}

/// Glass card: translucent white fill + thin border.
pub fn card<R>(ui: &mut Ui, margin: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::none().fill(white(0.04)).stroke(Stroke::new(1.0, white(0.075))).rounding(Rounding::same(18.0)).inner_margin(egui::Margin::same(margin));
    frame.show(ui, add).inner
}

pub fn section_title(ui: &mut Ui, s: &str) { label(ui, s, 15.0, TEXT, Weight::Semi); }
pub fn muted(ui: &mut Ui, s: impl Into<String>) -> Response { label(ui, s, 12.5, MUTED, Weight::Regular) }

/// Row with a title + description on the left and the control on the right.
pub fn row(ui: &mut Ui, title: &str, desc: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if desc.is_empty() { ui.add_space(9.0); }
            label(ui, title, 14.0, TEXT, Weight::Medium);
            if !desc.is_empty() { label(ui, desc, 12.0, MUTED, Weight::Regular); }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

pub fn thin_sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, white(0.06));
}

/// Modal confirmation dialog. Returns Some(true) = confirmed, Some(false) = cancelled.
pub fn confirm_dialog(ctx: &egui::Context, title: &str, body: &str, ok: &str, cancel: &str) -> Option<bool> {
    let mut res = None;
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("modal-dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let (_, r) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(screen, Rounding::same(16.0), Color32::from_black_alpha(150));
        let _ = r;
    });
    egui::Window::new("confirm").title_bar(false).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(egui::Frame::none().fill(Color32::from_rgb(0x1a, 0x1e, 0x26)).stroke(Stroke::new(1.0, white(0.12))).rounding(Rounding::same(18.0)).inner_margin(egui::Margin::same(24.0)).shadow(eframe::epaint::Shadow { offset: vec2(0.0, 12.0), blur: 32.0, spread: 0.0, color: Color32::from_black_alpha(140) }))
        .show(ctx, |ui| {
            ui.set_width(360.0);
            label(ui, title, 18.0, TEXT, Weight::Semi);
            ui.add_space(4.0);
            label(ui, body, 13.0, MUTED, Weight::Regular);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if button_primary(ui, ok, None, true).clicked() { res = Some(true); }
                if button_secondary(ui, cancel, None, true).clicked() { res = Some(false); }
            });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { res = Some(false); }
    res
}
