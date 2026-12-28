//! First-launch page: the few things the manager needs, checked live.

use dm_core::watch::watch_folder;
use eframe::egui::{pos2, vec2, Align, Color32, Layout, Rect, Sense, Stroke, Ui, UiBuilder};

use crate::app::{browse_to, App, DEFILADE_SE_ID};
use crate::theme::{self, Face};
use crate::widgets::{btn, diamond, field, icon, plate, text, Icon, Kind};

const ROW_H: f32 = 78.0;

/// One step: marker, title and state on the left, its control on the right.
fn row(
    ui: &mut Ui,
    (done, title): (bool, &str),
    (detail, ink): (&str, Color32),
    control_w: f32,
    control: impl FnOnce(&mut Ui),
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
    let edge = Stroke::new(1.0, theme::LINE);
    plate(ui.painter(), rect, 14.0, theme::PLATE, edge);
    let mark = pos2(rect.left() + 30.0, rect.center().y);
    if done {
        icon(ui.painter(), Icon::Check, mark, theme::GREEN);
    } else {
        diamond(ui.painter(), mark, 6.0, ink, false);
    }
    let left = Rect::from_min_max(
        pos2(rect.left() + 58.0, rect.top() + 13.0),
        pos2(rect.right() - control_w - 36.0, rect.bottom()),
    );
    // `new_child` leaves the page's own cursor below the whole row.
    let place = |rect, layout| UiBuilder::new().max_rect(rect).layout(layout);
    let mut words = ui.new_child(place(left, Layout::top_down(Align::Min)));
    words.spacing_mut().item_spacing.y = 4.0;
    text(title, Face::Title, 18.0, theme::TEXT).show(&mut words);
    text(detail, Face::Body, 14.5, ink)
        .fit(left.width(), 2)
        .show(&mut words);
    let right = Rect::from_min_max(
        pos2(rect.right() - control_w - 18.0, rect.top()),
        pos2(rect.right() - 18.0, rect.bottom()),
    );
    control(&mut ui.new_child(place(right, Layout::right_to_left(Align::Center))));
}

impl App {
    pub fn setup(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        text("Get ready for mods", Face::Title, 26.0, theme::TEXT).show(ui);

        let game = self.game_ready();
        let folder = self.config.game_root.clone();
        let detail = match (game, folder.is_empty()) {
            (true, _) => (folder.as_str(), theme::MUTED),
            (_, true) => ("Not found. Choose the folder that contains Defilade.exe.", theme::RED),
            _ => ("Defilade.exe is not in this folder. Choose another one.", theme::RED),
        };
        row(ui, (game, "Defilade folder"), detail, 110.0, |ui| {
            let label = if game { "Change" } else { "Browse" };
            if btn(label, Kind::Plain).size(100.0, 38.0).show(ui).clicked() {
                self.pick_folder(false);
            }
        });

        let loader = self.is_installed(DEFILADE_SE_ID);
        let working = self.installing_se || !self.idle();
        let status = self.status.1.clone();
        let detail = if loader {
            ("Installed. In the game, F9 opens its menu.", theme::MUTED)
        } else if working {
            (status.as_str(), theme::GOLD)
        } else {
            ("Most mods need it to run. Free, from Nexus Mods.", theme::GOLD)
        };
        row(ui, (loader, "DefiladeSE"), detail, 110.0, |ui| {
            if loader {
                return;
            }
            ui.add_enabled_ui(game && !working, |ui| {
                let b = btn("Install", Kind::Plain).size(100.0, 38.0);
                if b.show(ui).clicked() {
                    self.install_defilade_se();
                }
            });
        });

        let downloads = watch_folder(&self.config.watch_folder);
        let found = downloads.is_dir();
        let path = downloads.display().to_string();
        let detail = if found {
            (path.as_str(), theme::MUTED)
        } else {
            ("Not found. Choose where your browser saves files.", theme::RED)
        };
        row(ui, (found, "Browser downloads"), detail, 110.0, |ui| {
            let label = if found { "Change" } else { "Browse" };
            if btn(label, Kind::Plain).size(100.0, 38.0).show(ui).clicked() {
                self.pick_folder(true);
            }
        });

        let key = !self.config.api_key.trim().is_empty();
        let detail = (
            "Optional. Only useful with Nexus Premium.",
            theme::MUTED,
        );
        row(ui, (key, "Nexus API key"), detail, 370.0, |ui| {
            if btn("Get a key", Kind::Plain).size(100.0, 38.0).show(ui).clicked() {
                browse_to("https://www.nexusmods.com/settings/api-keys");
            }
            let width = ui.available_width();
            if field(ui, "Paste your key", &mut self.config.api_key, width, true).changed() {
                self.save_config();
            }
        });

        ui.add_space(8.0);
        ui.add_enabled_ui(game, |ui| {
            let b = btn("Browse mods", Kind::Primary).size(220.0, 50.0);
            if b.show(ui).clicked() {
                self.finish_setup();
            }
        });
    }
}
