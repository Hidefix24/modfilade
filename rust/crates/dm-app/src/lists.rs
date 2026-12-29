//! Lists page: save the mods that are on, switch between lists, share them as text.

use dm_core::lists::to_text;
use eframe::egui::{Align, Frame, Layout, Stroke, Ui};

use crate::app::{browse_to, mod_page_url, App, Confirm, Tone};
use crate::theme::{self, Face};
use crate::views::notice;
use crate::widgets::{btn, field, text, Icon, Kind};

/// Missing mods shown per list; the rest is only counted.
const MISSING_ROWS: usize = 5;

impl App {
    pub fn lists_page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            field(ui, "Name of the new list", &mut self.list_name, 280.0, false);
            let ready = !self.list_name.trim().is_empty() && !self.installed.is_empty();
            ui.add_enabled_ui(ready, |ui| {
                let b = btn("Save the mods that are on", Kind::Plain).size(0.0, 38.0);
                if b.show(ui).clicked() {
                    self.save_list();
                }
            });
            if btn("Paste a list", Kind::Plain).size(0.0, 38.0).show(ui).clicked() {
                self.paste_list();
            }
        });
        ui.add_space(8.0);
        if self.lists.is_empty() {
            notice(
                ui,
                "No lists yet",
                "Save the mods you play with, then switch between lists in one click. To use a friend's list, copy their message and press Paste a list.",
            );
            return;
        }
        for index in 0..self.lists.len() {
            self.list_card(ui, index);
        }
    }

    fn list_card(&mut self, ui: &mut Ui, index: usize) {
        let list = self.lists[index].clone();
        let missing: Vec<_> = list.mods.iter().filter(|m| !self.is_here(m)).collect();
        let frame = Frame::new()
            .fill(theme::PLATE)
            .stroke(Stroke::new(1.0, theme::LINE))
            .corner_radius(theme::RADIUS)
            .inner_margin(16);
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let width = ui.available_width() - 300.0;
                ui.vertical(|ui| {
                    ui.set_width(width);
                    text(&list.name, Face::Title, 19.0, theme::TEXT).fit(width, 1).show(ui);
                    let mut detail = match list.mods.len() {
                        1 => "1 mod".to_string(),
                        n => format!("{n} mods"),
                    };
                    if !missing.is_empty() {
                        detail += &format!(", {} missing", missing.len());
                    }
                    text(&detail, Face::Body, 14.5, theme::MUTED).show(ui);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn("Delete", Kind::Danger).show(ui).clicked() {
                        self.confirm = Some(Confirm::DeleteList(index));
                    }
                    if btn("Copy", Kind::Plain).show(ui).clicked() {
                        ui.ctx().copy_text(to_text(&list));
                        self.say(Tone::Good, "Copied. Paste it in Discord.");
                    }
                    ui.add_enabled_ui(self.idle(), |ui| {
                        if btn("Use", Kind::Primary).show(ui).clicked() {
                            self.use_list(index);
                        }
                    });
                });
            });
            for m in missing.iter().take(MISSING_ROWS) {
                ui.horizontal(|ui| {
                    if m.mod_id != 0 {
                        let b = btn("Get", Kind::Plain).icon(Icon::Download);
                        if b.show(ui).clicked() {
                            if self.find(m.mod_id).is_some() {
                                self.open_mod(m.mod_id);
                            } else {
                                browse_to(&mod_page_url(m.mod_id));
                            }
                        }
                    }
                    let width = ui.available_width();
                    text(&m.name, Face::Medium, 15.0, theme::TEXT).fit(width, 1).show(ui);
                });
            }
            if missing.len() > MISSING_ROWS {
                let more = format!("and {} more", missing.len() - MISSING_ROWS);
                text(&more, Face::Body, 14.5, theme::MUTED).show(ui);
            }
        });
    }
}
