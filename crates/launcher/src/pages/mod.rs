pub mod browser;
pub mod console;
pub mod files;
pub mod home;
pub mod mods;
pub mod optimize;
pub mod settings;

use crate::theme::*;
use crate::widgets::*;
use eframe::egui::{self, Ui};

/// Drop-down selector; returns the new key if the user changes the selection.
pub fn combo(ui: &mut Ui, id: &str, width: f32, current_text: &str, items: &[(String, String)], current: &str) -> Option<String> {
    let mut out = None;
    egui::ComboBox::from_id_source(id).width(width).selected_text(egui::RichText::new(current_text).font(font(14.0, Weight::Medium))).show_ui(ui, |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            ui.set_min_width(width - 16.0);
            for (k, l) in items {
                if ui.selectable_label(k == current, egui::RichText::new(l).font(font(14.0, Weight::Regular))).clicked() { out = Some(k.clone()); snd("nav"); }
            }
        });
    });
    out
}

pub fn field_label(ui: &mut Ui, s: &str) { label(ui, s, 12.5, MUTED, Weight::Medium); }
