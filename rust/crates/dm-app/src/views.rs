//! The window: battlefield banner, HUD bar, catalogue, mod sheet.

use dm_core::catalog::{CatalogFile, CatalogMod};
use dm_core::launch::open_folder;
use dm_core::saves::age;
use eframe::egui::{
    self, pos2, vec2, Align, Color32, Id, Key, Layout, Order, Pos2, Rect, Response, ScrollArea,
    Sense, Stroke, Ui, UiBuilder, WidgetInfo, Role,
};

use crate::app::{browse_to, mod_page_url, App, Confirm, Load, Sort, Tab, Target, Tone};
use crate::app::DEFILADE_SE_ID;
use crate::theme::{self, Face};
use crate::widgets::{
    btn, chip, diamond, fade, field, focus_ring, hover, icon, mix, picture, plate, tab, text, Icon,
    Kind,
};
use crate::{hero, images::Images};

const EDGE: f32 = 28.0;
const ROW_H: f32 = 84.0;
const ROW_STEP: f32 = ROW_H + 8.0;
/// Sortable columns, right to left, with the distance from the row's right
/// edge to the column's right edge.
const COLUMNS: [(&str, Sort, f32); 4] = [
    ("Last update", Sort::Updated, 18.0),
    ("Size", Sort::Size, 136.0),
    ("Likes", Sort::Likes, 220.0),
    ("Downloads", Sort::Downloads, 300.0),
];
const COLUMNS_W: f32 = 406.0;
const STATUS_H: f32 = 40.0;
const HERO_MIN: f32 = 76.0;
const SHEET_W: f32 = 480.0;

fn child(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), add);
}

/// 68485 -> "68,485"
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn size_label(bytes: u64) -> String {
    match bytes as f64 {
        b if b >= 1e9 => format!("{:.1} GB", b / 1e9),
        b if b >= 1e6 => format!("{:.0} MB", b / 1e6),
        b => format!("{:.0} KB", (b / 1e3).max(1.0)),
    }
}

/// "2026-12-25T17:14:21Z" -> "25 Dec 2026"
fn day(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = iso.get(..10).unwrap_or("").split('-');
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    let month = m.parse::<usize>().ok().and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    month.map_or(String::new(), |m| {
        format!("{} {m} {y}", d.trim_start_matches('0'))
    })
}

fn mod_picture(
    ui: &Ui,
    images: &mut Images,
    m: Option<&CatalogMod>,
    rect: Rect,
    cut: f32,
    large: bool,
    (zoom, light): (f32, f32),
) {
    let painter = ui.painter();
    plate(painter, rect, cut, theme::PLATE_HIGH, Stroke::NONE);
    let url = m.and_then(|m| m.picture(large));
    let ready = url.and_then(|url| images.url(url));
    let Some((texture, at)) = ready else {
        diamond(painter, rect.center(), 9.0, theme::LINE_HIGH, false);
        return;
    };
    let shown = ((ui.input(|i| i.time) - at) / 0.35).clamp(0.0, 1.0) as f32;
    if shown < 1.0 {
        ui.ctx().request_repaint();
    }
    let level = (255.0 * light) as u8;
    let tint = Color32::from_gray(level).gamma_multiply(shown);
    picture(painter, &texture, rect, cut, zoom, tint);
}

/// Text ending at `right`, vertically centred on `y`.
fn right_text(ui: &Ui, s: &str, face: Face, size: f32, color: Color32, (right, y): (f32, f32)) {
    let t = text(s, face, size, color);
    let w = t.galley(ui.painter()).size().x;
    t.mid(ui.painter(), right - w, y);
}

fn mod_row(
    ui: &mut Ui,
    images: &mut Images,
    m: &CatalogMod,
    rect: Rect,
    (rank, sort, installed): (usize, Sort, bool),
) -> Response {
    let response = ui.interact(rect, Id::unique(("mod", m.mod_id)), Sense::click());
    let (downloads, likes) = (thousands(m.downloads), thousands(m.endorsements));
    response.widget_info(|| {
        let label = format!("{rank}. {}, {downloads} downloads, {likes} likes", m.name);
        WidgetInfo::labeled(Role::Button, true, label)
    });
    if response.gained_focus() {
        ui.scroll_to_rect(rect, None);
    }
    let h = hover(ui, &response);
    plate(
        ui.painter(),
        rect,
        16.0,
        mix(theme::PLATE, theme::PLATE_HIGH, h),
        Stroke::new(1.0, mix(theme::LINE, theme::GOLD, h)),
    );
    let y = rect.center().y;
    let place = rank.to_string();
    let ink = if rank <= 3 { theme::TEXT } else { theme::DIM };
    right_text(ui, &place, Face::Title, 20.0, ink, (rect.left() + 42.0, y));

    let art = Rect::from_min_size(
        pos2(rect.left() + 58.0, rect.top() + 8.0),
        vec2(121.0, ROW_H - 16.0),
    );
    let look = (1.0 + 0.05 * h, 0.9 + 0.1 * h);
    mod_picture(ui, images, Some(m), art, 10.0, false, look);

    let x = art.right() + 16.0;
    let width = rect.right() - COLUMNS_W - x;
    let painter = ui.painter();
    let name = text(&m.name, Face::Title, 18.0, theme::TEXT)
        .fit(width, 1)
        .at(painter, pos2(x, rect.top() + 9.0));
    let summary = m.summary.as_deref().unwrap_or("").replace('\n', " ");
    let line = text(&summary, Face::Body, 14.0, theme::MUTED)
        .fit(width, 1)
        .at(painter, pos2(x, name.bottom() + 1.0));
    let mut left = x;
    let top = line.bottom() + 2.0;
    if installed {
        icon(painter, Icon::Check, pos2(x + 6.0, top + 9.0), theme::GREEN);
        left = text("Installed", Face::Semi, 13.5, theme::GREEN)
            .at(painter, pos2(x + 18.0, top))
            .right()
            + 10.0;
    }
    let by = format!(
        "{}, {}",
        m.author.as_deref().unwrap_or("Unknown author"),
        m.category()
    );
    text(&by, Face::Medium, 13.5, theme::DIM)
        .fit(x + width - left, 1)
        .at(painter, pos2(left, top));

    let size_text = match m.bytes() {
        0 => "Unknown".to_string(),
        bytes => size_label(bytes),
    };
    let updated = day(&m.updated_at);
    for (_, column, inset) in COLUMNS {
        let (value, size) = match column {
            Sort::Downloads => (&downloads, 19.0),
            Sort::Likes => (&likes, 19.0),
            Sort::Size => (&size_text, 14.5),
            Sort::Updated => (&updated, 14.5),
        };
        let number = size > 15.0;
        let ink = if column == sort {
            theme::GOLD
        } else if number {
            theme::TEXT
        } else {
            theme::MUTED
        };
        let face = if number { Face::Semi } else { Face::Medium };
        right_text(ui, value, face, size, ink, (rect.right() - inset, y));
    }
    focus_ring(ui.painter(), &response, rect);
    response
}

/// Column title; clicking it sorts the list, an arrow marks the current one.
fn column_title(ui: &mut Ui, label: &str, on: bool, right: f32, y: f32) -> Response {
    let t = text(label, Face::Semi, 14.0, theme::TEXT);
    let w = t.galley(ui.painter()).size().x;
    let rect = Rect::from_min_max(pos2(right - w - 18.0, y - 15.0), pos2(right + 4.0, y + 15.0));
    let response = ui.interact(rect, Id::unique(("column", label)), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, true, on, format!("Sort by {label}"))
    });
    let h = hover(ui, &response);
    let color = if on {
        theme::GOLD
    } else {
        mix(theme::MUTED, theme::TEXT, h)
    };
    right_text(ui, label, Face::Semi, 14.0, color, (right, y));
    if on || h > 0.0 {
        let c = pos2(right - w - 10.0, y + 1.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 3.0)],
            if on { color } else { color.gamma_multiply(h) },
            Stroke::NONE,
        ));
    }
    focus_ring(ui.painter(), &response, rect);
    response
}

pub fn notice(ui: &mut Ui, title: &str, body: &str) {
    ui.add_space(36.0);
    text(title, Face::Title, 26.0, theme::TEXT).show(ui);
    let width = ui.available_width().min(560.0);
    text(body, Face::Body, 15.0, theme::MUTED)
        .fit(width, 4)
        .show(ui);
    ui.add_space(8.0);
}

impl App {
    fn moving(&self, ui: &Ui) -> bool {
        !self.config.still && ui.input(|i| i.viewport().focused != Some(false))
    }

    fn banner(&mut self, ui: &mut Ui, rect: Rect, open: f32) {
        let time = if self.config.still {
            // A frame with a salvo in the air.
            0.35
        } else {
            ui.input(|i| i.time)
        };
        let art = self.hero_art.clone().and_then(|p| self.images.file(&p));
        let logo = self.logo_art.clone().and_then(|p| self.images.file(&p));
        hero::paint(
            ui.painter(),
            rect,
            art.as_ref().map(|a| &a.0),
            logo.as_ref().map(|a| &a.0),
            time,
            open,
        );
        if self.moving(ui) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        if self.config.setup_pending {
            return;
        }
        let height = 44.0 + 14.0 * open;
        let y = rect.bottom() - (HERO_MIN - 44.0) / 2.0 - 12.0 * open - height;
        let place = Rect::from_min_max(
            pos2(rect.right() - 340.0, y),
            pos2(rect.right() - EDGE, y + height),
        );
        child(ui, place, Layout::right_to_left(Align::Center), |ui| {
            let ready = self.game_ready();
            let label = if ready { "Launch Defilade" } else { "Find Defilade" };
            let launch = btn(label, Kind::Primary)
                .icon(if ready { Icon::Play } else { Icon::Folder })
                .size(200.0 + 30.0 * open, height);
            let clicked = ui
                .add_enabled_ui(!self.busy, |ui| launch.show(ui).clicked())
                .inner;
            if clicked && ready {
                self.launch();
            } else if clicked {
                self.go(Tab::Settings);
            }
        });
    }

    fn bar(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, theme::GROUND);
        // Swallow clicks so tiles scrolled underneath never get them.
        ui.interact(rect, Id::unique("bar"), Sense::click());
        let row = Rect::from_min_size(
            pos2(rect.left() + EDGE, rect.top() + 12.0),
            vec2(rect.width() - 2.0 * EDGE, 40.0),
        );
        child(ui, row, Layout::left_to_right(Align::Center), |ui| {
            let total = match &self.catalog {
                Load::Ready(mods) => Some(mods.len()),
                _ => None,
            };
            for (label, count, which) in [
                ("Catalogue", total, Tab::Catalogue),
                ("Installed", Some(self.installed.len()), Tab::Installed),
                ("Lists", Some(self.lists.len()), Tab::Lists),
                ("Settings", None, Tab::Settings),
            ] {
                if tab(ui, label, count, self.tab == which).clicked() {
                    self.go(which);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let width = ui.available_width().min(340.0);
                let r = field(ui, "Search every Defilade mod", &mut self.query, width, false);
                icon(
                    ui.painter(),
                    Icon::Search,
                    pos2(r.rect.right() - 18.0, r.rect.center().y),
                    theme::DIM,
                );
                if ui.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
                    r.request_focus();
                }
                if r.changed() {
                    self.tab = Tab::Catalogue;
                    self.refilter();
                }
            });
        });
        if self.tab == Tab::Catalogue {
            self.filters(ui, row.translate(vec2(0.0, 48.0)));
        }
        let line = Stroke::new(1.0, theme::LINE);
        ui.painter().hline(rect.x_range(), rect.bottom(), line);
    }

    fn filters(&mut self, ui: &mut Ui, row: Rect) {
        let mut names: Vec<(String, usize)> = Vec::new();
        if let Load::Ready(mods) = &self.catalog {
            for m in mods {
                match names.iter_mut().find(|(n, _)| n == m.category()) {
                    Some((_, n)) => *n += 1,
                    None => names.push((m.category().to_string(), 1)),
                }
            }
        }
        names.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut changed = false;
        child(ui, row, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ScrollArea::horizontal().id_salt("categories").show(ui, |ui| {
                if chip(ui, "All", self.category.is_none()).clicked() {
                    self.category = None;
                    changed = true;
                }
                for (name, _) in names {
                    let on = self.category.as_deref() == Some(name.as_str());
                    if chip(ui, &name, on).clicked() {
                        self.category = (!on).then_some(name);
                        changed = true;
                    }
                }
            });
        });
        let y = row.bottom() + 16.0;
        let shown = match self.shown.len() {
            1 => "1 mod".to_string(),
            n => format!("{n} mods"),
        };
        text(&shown, Face::Medium, 14.0, theme::DIM).mid(ui.painter(), row.left() + 58.0, y);
        for (label, sort, inset) in COLUMNS {
            let right = row.right() - inset;
            if column_title(ui, label, self.sort == sort, right, y).clicked() {
                self.sort = sort;
                changed = true;
            }
        }
        if changed {
            self.refilter();
        }
    }

    fn catalogue(&mut self, ui: &mut Ui) {
        let mods = match &self.catalog {
            Load::Ready(_) => match std::mem::replace(&mut self.catalog, Load::Waiting) {
                Load::Ready(mods) => mods,
                _ => return,
            },
            Load::Waiting => {
                let width = ui.available_width();
                let pulse = 0.5 + 0.5 * (ui.input(|i| i.time) * 3.0).sin() as f32;
                for _ in 0..6 {
                    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::hover());
                    let fill = mix(theme::PLATE, theme::PLATE_HIGH, pulse);
                    plate(ui.painter(), rect, 16.0, fill, Stroke::NONE);
                }
                return;
            }
            Load::Failed(why) => {
                let why = why.clone();
                notice(ui, "The catalogue did not load", &why);
                if btn("Try again", Kind::Primary).show(ui).clicked() {
                    self.load_catalog();
                }
                return;
            }
        };
        if self.shown.is_empty() {
            notice(
                ui,
                "No mod matches",
                "Try a shorter word, or look in every category.",
            );
            if btn("Clear the search", Kind::Plain).show(ui).clicked() {
                self.query.clear();
                self.category = None;
                self.catalog = Load::Ready(mods);
                self.refilter();
                return;
            }
        } else {
            let origin = ui.cursor().min;
            let size = vec2(ui.available_width(), ROW_H);
            // Only the rows on screen, plus two each side for keyboard focus.
            let view = ui.clip_rect();
            let row_at = |y: f32| ((y - origin.y) / ROW_STEP).floor().max(0.0) as usize;
            let first = row_at(view.top()).saturating_sub(2);
            let last = (row_at(view.bottom()) + 3).min(self.shown.len());
            let mut open = None;
            for n in first..last {
                let m = &mods[self.shown[n]];
                let rect =
                    Rect::from_min_size(origin + vec2(0.0, n as f32 * ROW_STEP), size);
                let here = self.installed.iter().any(|x| x.mod_id == m.mod_id);
                let row = (n + 1, self.sort, here);
                if mod_row(ui, &mut self.images, m, rect, row).clicked() {
                    open = Some(m.mod_id);
                }
            }
            ui.allocate_space(vec2(1.0, self.shown.len() as f32 * ROW_STEP));
            if let Some(id) = open {
                self.open_mod(id);
            }
        }
        self.catalog = Load::Ready(mods);
    }

    fn installed_list(&mut self, ui: &mut Ui) {
        let idle = self.idle();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(idle, |ui| {
                let b = btn("Install from a file", Kind::Plain).icon(Icon::Download);
                if b.show(ui).clicked() {
                    self.install_from_disk();
                }
            });
            let b = btn("Open mods folder", Kind::Plain).icon(Icon::Folder);
            if b.show(ui).clicked() {
                open_folder(&format!("{}/mods", self.config.game_root));
            }
        });
        ui.add_space(8.0);
        if self.installed.is_empty() {
            notice(
                ui,
                "No mods yet",
                "Start with DefiladeSE: it loads the other mods and adds the F9 menu in the game.",
            );
            if btn("Get DefiladeSE", Kind::Primary).show(ui).clicked() {
                self.open_mod(DEFILADE_SE_ID);
            }
            return;
        }
        let (mut open, mut remove) = (None, None);
        let (mut turn, mut update) = (None, None);
        for item in &self.installed {
            let size = vec2(ui.available_width(), 92.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let found = match &self.catalog {
                Load::Ready(mods) => mods.iter().find(|m| m.mod_id == item.mod_id),
                _ => None,
            };
            let sense = if found.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(rect, Id::unique(("row", &item.folder)), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &item.name));
            let h = if found.is_some() {
                hover(ui, &response)
            } else {
                0.0
            };
            plate(
                ui.painter(),
                rect,
                16.0,
                mix(theme::PLATE, theme::PLATE_HIGH, h),
                Stroke::new(1.0, mix(theme::LINE, theme::GOLD, h)),
            );
            let art = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(128.0, 72.0));
            mod_picture(ui, &mut self.images, found, art, 10.0, false, (1.0, 1.0));
            let x = art.right() + 18.0;
            let width = rect.right() - 350.0 - x;
            let name = text(&item.name, Face::Title, 19.0, if item.on { theme::TEXT } else { theme::DIM })
                .fit(width, 1)
                .at(ui.painter(), pos2(x, rect.top() + 20.0));
            let mut detail = format!("mods/{}", item.folder);
            if !item.version.is_empty() {
                detail = format!("Version {}, in {detail}", item.version);
            }
            if !item.on {
                detail = format!("Off. {detail}");
            }
            let newer = self.updates.get(&item.folder);
            if let Some(file) = newer {
                detail = format!("Update ready: {}. {detail}", file.version.as_deref().unwrap_or("new file"));
            }
            text(&detail, Face::Body, 14.0, if newer.is_some() { theme::GOLD } else { theme::MUTED })
                .fit(width, 1)
                .at(ui.painter(), pos2(x, name.bottom() + 4.0));
            focus_ring(ui.painter(), &response, rect);
            if response.clicked() {
                open = Some(item.mod_id);
            }
            let place = Rect::from_min_max(
                pos2(rect.right() - 340.0, rect.top()),
                rect.right_bottom() - vec2(16.0, 0.0),
            );
            child(ui, place, Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    if btn("Uninstall", Kind::Danger).show(ui).clicked() {
                        remove = Some((item.folder.clone(), item.name.clone()));
                    }
                    if !item.ids.is_empty() {
                        let label = if item.on { "Turn off" } else { "Turn on" };
                        if btn(label, Kind::Plain).size(92.0, 36.0).show(ui).clicked() {
                            turn = Some((item.ids.clone(), !item.on));
                        }
                    }
                    if newer.is_some() && btn("Update", Kind::Primary).show(ui).clicked() {
                        update = Some(item.folder.clone());
                    }
                });
            });
        }
        if let Some(id) = open {
            self.open_mod(id);
        }
        if let Some((folder, name)) = remove {
            self.confirm = Some(Confirm::Uninstall { folder, name });
        }
        match turn {
            Some((ids, true)) => self.switch(&ids, &[]),
            Some((ids, false)) => self.switch(&[], &ids),
            None => false,
        };
        if let Some(folder) = update {
            self.install_update(&folder);
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let width = ui.available_width().min(720.0);
        let head = |ui: &mut Ui, title: &str, body: &str| {
            text(title, Face::Title, 20.0, theme::TEXT).show(ui);
            text(body, Face::Body, 15.0, theme::MUTED)
                .fit(width, 3)
                .show(ui);
        };
        let state = |ui: &mut Ui, good: bool, message: &str| {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
            let color = if good { theme::GREEN } else { theme::RED };
            diamond(
                ui.painter(),
                pos2(rect.left() + 6.0, rect.center().y),
                5.0,
                color,
                !good,
            );
            text(message, Face::Medium, 14.0, color).mid(
                ui.painter(),
                rect.left() + 20.0,
                rect.center().y,
            );
        };

        head(
            ui,
            "Defilade folder",
            "The folder that contains Defilade.exe. Mods are installed in its mods folder.",
        );
        ui.horizontal(|ui| {
            let r = field(ui, "", &mut self.config.game_root, width - 110.0, false);
            if r.changed() {
                self.save_config();
                self.refresh_installed();
            }
            if btn("Browse", Kind::Plain).size(100.0, 38.0).show(ui).clicked() {
                self.pick_folder(false);
            }
        });
        if self.game_ready() {
            state(ui, true, "Defilade found");
        } else {
            state(ui, false, "Defilade.exe is not in this folder");
        }

        ui.add_space(24.0);
        head(
            ui,
            "Nexus API key",
            "Optional. With a Premium account, mods download without opening the browser. The key stays on this PC.",
        );
        ui.horizontal(|ui| {
            let r = field(
                ui,
                "Paste your key",
                &mut self.config.api_key,
                width - 110.0,
                true,
            );
            if r.changed() {
                self.save_config();
            }
            let b = btn("Get a key", Kind::Plain).size(100.0, 38.0);
            if b.show(ui).clicked() {
                browse_to("https://www.nexusmods.com/settings/api-keys");
            }
        });

        ui.add_space(24.0);
        head(
            ui,
            "Downloads folder",
            "Where your browser saves files. New mods that arrive here install themselves. Empty means your Windows Downloads folder.",
        );
        ui.horizontal(|ui| {
            let r = field(
                ui,
                "Windows Downloads folder",
                &mut self.config.watch_folder,
                width - 110.0,
                false,
            );
            if r.changed() {
                self.save_config();
            }
            if btn("Browse", Kind::Plain).size(100.0, 38.0).show(ui).clicked() {
                self.pick_folder(true);
            }
        });

        ui.add_space(24.0);
        head(
            ui,
            "Animated battlefield",
            "Turn it off to save battery or if movement bothers you.",
        );
        ui.horizontal(|ui| {
            for (label, still) in [("On", false), ("Off", true)] {
                if chip(ui, label, self.config.still == still).clicked() {
                    self.config.still = still;
                    self.save_config();
                }
            }
        });

        ui.add_space(24.0);
        head(
            ui,
            "Save backups",
            "Modfilade copies your campaign, battles and game settings each time you start Defilade from here. The last 10 different copies are kept.",
        );
        if self.backups.is_empty() {
            text("No copy yet", Face::Medium, 14.0, theme::DIM).show(ui);
        }
        for stamp in self.backups.clone() {
            ui.horizontal(|ui| {
                let b = btn("Put back", Kind::Plain).size(100.0, 34.0);
                if b.show(ui).clicked() {
                    self.confirm = Some(Confirm::Restore(stamp));
                }
                text(&age(stamp), Face::Medium, 15.0, theme::TEXT).show(ui);
            });
        }

        ui.add_space(24.0);
        if btn("Run setup again", Kind::Plain).show(ui).clicked() {
            self.config.setup_pending = true;
            self.reset_scroll = true;
            self.save_config();
        }
    }

    fn status_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme::GROUND);
        painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme::LINE));
        let (tone, message) = self.status.clone();
        let color = match tone {
            Tone::Idle => theme::DIM,
            Tone::Working => theme::GOLD,
            Tone::Good => theme::GREEN,
            Tone::Bad => theme::RED,
        };
        let c = pos2(rect.left() + EDGE + 6.0, rect.center().y);
        let working = self.busy || self.watching();
        if working {
            let beat = (ui.input(|i| i.time) * 1.1).fract() as f32;
            let ring = if self.config.still { 0.4 } else { beat };
            diamond(
                painter,
                c,
                5.0 + 9.0 * ring,
                color.gamma_multiply(1.0 - ring),
                false,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        diamond(painter, c, 5.0, color, tone != Tone::Idle);
        let ink = if tone == Tone::Idle {
            theme::MUTED
        } else {
            theme::TEXT
        };
        text(&message, Face::Medium, 14.5, ink)
            .fit(rect.width() - 400.0, 1)
            .mid(painter, c.x + 18.0, c.y);
        let place = rect.shrink2(vec2(EDGE, 4.0));
        child(ui, place, Layout::right_to_left(Align::Center), |ui| {
            if self.watching() {
                if btn("Stop waiting", Kind::Plain).size(0.0, 30.0).show(ui).clicked() {
                    self.cancel_watch();
                }
                return;
            }
            let ready = self.is_installed(DEFILADE_SE_ID);
            let (label, color) = if ready {
                ("DefiladeSE ready", theme::GREEN)
            } else {
                ("DefiladeSE missing", theme::RED)
            };
            if chip(ui, label, false).clicked() {
                self.open_mod(DEFILADE_SE_ID);
            }
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 20.0), Sense::hover());
            diamond(ui.painter(), dot.center(), 5.0, color, true);
        });
    }

    fn sheet(&mut self, ctx: &egui::Context, body: Rect) {
        let id = Id::unique("sheet");
        let time = if self.config.still { 0.0 } else { 0.28 };
        let linear = ctx.animate_bool_with_time(id, self.open.is_some(), time);
        if linear <= 0.0 {
            return;
        }
        let slide = 1.0 - (1.0 - linear).powi(4);
        let Some(m) = self.find(self.sheet).cloned() else {
            self.open = None;
            return;
        };
        let area = egui::Area::new(id)
            .order(Order::Middle)
            .fixed_pos(body.min)
            .constrain(false)
            .movable(false)
            .fade_in(false);
        area.show(ctx, |ui| {
            ui.set_clip_rect(body);
            let scrim = ui.allocate_rect(body, Sense::click());
            ui.painter()
                .rect_filled(body, 0.0, Color32::from_black_alpha((slide * 165.0) as u8));
            let panel = Rect::from_min_size(
                pos2(body.right() - SHEET_W * slide, body.top()),
                vec2(SHEET_W, body.height()),
            );
            ui.interact(panel, id.with("panel"), Sense::click());
            ui.painter().rect_filled(panel, 0.0, theme::PLATE);
            ui.painter()
                .vline(panel.left(), panel.y_range(), Stroke::new(1.0, theme::LINE_HIGH));
            child(ui, panel, Layout::top_down(Align::Min), |ui| {
                ui.set_clip_rect(panel.intersect(body));
                ScrollArea::vertical()
                    .id_salt(("sheet", m.mod_id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.sheet_body(ui, &m));
            });
            let close = Rect::from_center_size(
                pos2(panel.right() - 34.0, panel.top() + 34.0),
                vec2(36.0, 36.0),
            );
            let r = ui.interact(close, id.with("close"), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
            let h = hover(ui, &r);
            ui.painter().rect_filled(
                close,
                theme::RADIUS,
                mix(theme::GROUND, theme::LINE_HIGH, h),
            );
            icon(ui.painter(), Icon::Close, close.center(), theme::TEXT);
            focus_ring(ui.painter(), &r, close);
            let escape = self.confirm.is_none() && ui.input(|i| i.key_pressed(Key::Escape));
            if r.clicked() || scrim.clicked() || escape {
                self.open = None;
            }
        });
    }

    fn sheet_body(&mut self, ui: &mut Ui, m: &CatalogMod) {
        let (art, _) =
            ui.allocate_exact_size(vec2(SHEET_W, SHEET_W * 9.0 / 16.0), Sense::hover());
        mod_picture(ui, &mut self.images, Some(m), art, 0.0, true, (1.0, 1.0));
        let shade = Rect::from_min_max(pos2(art.left(), art.bottom() - 60.0), art.max);
        fade(ui.painter(), shade, Color32::TRANSPARENT, theme::PLATE);

        let inner = Rect::from_min_size(
            art.left_bottom() + vec2(EDGE, 6.0),
            vec2(SHEET_W - 2.0 * EDGE, 0.0),
        );
        child(ui, inner, Layout::top_down(Align::Min), |ui| {
            let width = inner.width();
            text(&m.name, Face::Title, 28.0, theme::TEXT)
                .fit(width, 3)
                .show(ui);
            let author = m.author.as_deref().unwrap_or("Unknown author");
            let by = format!("By {author}, updated {}", day(&m.updated_at));
            text(&by, Face::Medium, 14.5, theme::MUTED)
                .fit(width, 1)
                .show(ui);
            let numbers = format!(
                "{} downloads, {} likes",
                thousands(m.downloads),
                thousands(m.endorsements)
            );
            text(&numbers, Face::Medium, 14.5, theme::MUTED).show(ui);
            ui.add_space(8.0);

            if m.mod_id != DEFILADE_SE_ID && !self.is_installed(DEFILADE_SE_ID) {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(12.0, 36.0), Sense::hover());
                    diamond(ui.painter(), dot.center(), 5.0, theme::RED, true);
                    text("Most mods need DefiladeSE first", Face::Medium, 14.5, theme::TEXT)
                        .show(ui);
                    if btn("Get it", Kind::Plain).show(ui).clicked() {
                        self.open_mod(DEFILADE_SE_ID);
                    }
                });
            }
            self.install_button(ui, m, width);
            ui.add_space(12.0);
            if let Some(summary) = m.summary.as_deref() {
                text(summary.trim(), Face::Body, 16.0, theme::TEXT)
                    .fit(width, 12)
                    .show(ui);
            }
            ui.add_space(4.0);
            let b = btn("Read more on Nexus", Kind::Plain).icon(Icon::External);
            if b.show(ui).clicked() {
                browse_to(&mod_page_url(m.mod_id));
            }
            ui.add_space(18.0);
            self.file_list(ui, m, width);
            ui.add_space(EDGE);
        });
    }

    fn install_button(&mut self, ui: &mut Ui, m: &CatalogMod, width: f32) {
        let main = match &self.files {
            Load::Ready(files) => files.first().cloned(),
            _ => None,
        };
        let label = if self.busy || self.watching() {
            "Install in progress".to_string()
        } else if self.is_installed(m.mod_id) {
            "Reinstall".to_string()
        } else {
            match &main {
                Some(f) => format!("Install ({})", size_label(f.bytes())),
                None if matches!(self.files, Load::Waiting) => "Loading files".to_string(),
                None => "No file to install".to_string(),
            }
        };
        ui.add_enabled_ui(main.is_some() && self.idle(), |ui| {
            let b = btn(&label, Kind::Primary)
                .icon(Icon::Download)
                .size(width, 52.0);
            if b.show(ui).clicked() {
                if let Some(file) = &main {
                    self.request_install(target(m, file));
                }
            }
        });
    }

    fn file_list(&mut self, ui: &mut Ui, m: &CatalogMod, width: f32) {
        let files = match &self.files {
            Load::Ready(files) if files.len() > 1 => files.clone(),
            Load::Failed(why) => {
                text(why, Face::Body, 15.0, theme::RED).fit(width, 3).show(ui);
                return;
            }
            _ => return,
        };
        text("All files", Face::Title, 20.0, theme::TEXT).show(ui);
        let idle = self.idle();
        for file in &files {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 54.0), Sense::hover());
            let painter = ui.painter();
            painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme::LINE));
            let name = text(&file.name, Face::Semi, 15.0, theme::TEXT)
                .fit(width - 104.0, 1)
                .at(painter, rect.min + vec2(0.0, 9.0));
            let kind = if file.is_main() { "Main" } else { "Optional" };
            let detail = format!(
                "{kind}, version {}, {}",
                file.version.as_deref().unwrap_or("unknown"),
                size_label(file.bytes())
            );
            text(&detail, Face::Body, 13.5, theme::MUTED)
                .fit(width - 104.0, 1)
                .at(painter, pos2(rect.left(), name.bottom()));
            child(ui, rect, Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    if btn("Install", Kind::Plain).size(84.0, 34.0).show(ui).clicked() {
                        self.request_install(target(m, file));
                    }
                });
            });
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let (title, body, action, kind) = match &confirm {
            Confirm::Uninstall { name, .. } => (
                format!("Uninstall {name}?"),
                "Its folder is deleted from Defilade, with any settings saved inside it.",
                "Uninstall",
                Kind::Danger,
            ),
            Confirm::Overwrite(t) => (
                format!("Replace {}?", t.mod_name),
                "It is already installed. The current copy is replaced by this file.",
                "Replace",
                Kind::Primary,
            ),
            Confirm::Restore(stamp) => (
                format!("Put back the copy from {}?", age(*stamp).to_lowercase()),
                "Your campaign, battles and game settings return to that point. What you have now is copied first.",
                "Put back",
                Kind::Primary,
            ),
            Confirm::DeleteList(index) => (
                format!("Delete {}?", self.lists.get(*index).map_or("this list", |l| &l.name)),
                "Only the list goes away. Your mods stay installed.",
                "Delete",
                Kind::Danger,
            ),
        };
        let mut answer = None;
        let frame = egui::Frame::new()
            .fill(theme::PLATE)
            .stroke(Stroke::new(1.0, theme::LINE_HIGH))
            .corner_radius(theme::RADIUS)
            .inner_margin(24);
        let modal = egui::Modal::new(Id::unique("confirm"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                text(&title, Face::Title, 22.0, theme::TEXT)
                    .fit(380.0, 3)
                    .show(ui);
                text(body, Face::Body, 15.0, theme::MUTED)
                    .fit(380.0, 3)
                    .show(ui);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if btn(action, kind).size(110.0, 38.0).show(ui).clicked() {
                        answer = Some(true);
                    }
                    if btn("Cancel", Kind::Plain).size(90.0, 38.0).show(ui).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if modal.should_close() {
            answer = answer.or(Some(false));
        }
        let Some(yes) = answer else { return };
        self.confirm = None;
        match confirm {
            Confirm::Uninstall { folder, name } if yes => self.uninstall(&folder, &name),
            Confirm::Overwrite(target) if yes => self.start_install(target),
            Confirm::Restore(stamp) if yes => self.restore_saves(stamp),
            Confirm::DeleteList(index) if yes => self.delete_list(index),
            _ => {}
        }
    }
}

fn target(m: &CatalogMod, file: &CatalogFile) -> Target {
    Target {
        mod_id: m.mod_id,
        mod_name: m.name.clone(),
        file_id: file.file_id,
        version: file.version.clone().unwrap_or_default(),
        path: None,
        replaces: None,
    }
}

impl eframe::App for App {
    /// Also runs while minimized, so a finished download is still noticed.
    fn logic(&mut self, _ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        self.tick();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.images.poll(&ctx);

        let full = ctx.content_rect();
        ui.set_clip_rect(full);
        ui.painter().rect_filled(full, 0.0, theme::GROUND);
        let body = Rect::from_min_max(full.min, full.max - vec2(0.0, STATUS_H));
        let hero_max = (full.width() * 0.125).clamp(140.0, 210.0);
        let hero_h = (hero_max - self.scroll).clamp(HERO_MIN, hero_max);
        let open = (hero_h - HERO_MIN) / (hero_max - HERO_MIN);
        let setup = self.config.setup_pending;
        let bar_h = match self.tab {
            _ if setup => 0.0,
            Tab::Catalogue => 142.0,
            _ => 64.0,
        };
        let bar_top = body.top() + hero_h;

        // The page scrolls under the banner, which shrinks to a strip.
        let page = Rect::from_min_max(pos2(body.left() + EDGE, body.top()), body.max);
        child(ui, page, Layout::top_down(Align::Min), |ui| {
            ui.set_clip_rect(Rect::from_min_max(
                Pos2::new(body.left(), bar_top + bar_h),
                body.max,
            ));
            let mut area = ScrollArea::vertical()
                .id_salt("page")
                .auto_shrink([false, false]);
            if std::mem::take(&mut self.reset_scroll) {
                area = area.vertical_scroll_offset(0.0);
            } else if self.open.is_none() && self.confirm.is_none() {
                // The wheel also works over the banner and the bar.
                let above = Rect::from_min_max(body.min, pos2(body.right(), bar_top + bar_h));
                let wheel = ui.input(|i| match i.pointer.latest_pos() {
                    Some(p) if above.contains(p) => i.smooth_scroll_delta().y,
                    _ => 0.0,
                });
                if wheel != 0.0 {
                    area = area.vertical_scroll_offset((self.scroll - wheel).max(0.0));
                }
            }
            let out = area.show(ui, |ui| {
                ui.set_width(ui.available_width() - EDGE);
                ui.add_space(hero_max + bar_h + 18.0);
                match self.tab {
                    _ if setup => self.setup(ui),
                    Tab::Catalogue => self.catalogue(ui),
                    Tab::Installed => self.installed_list(ui),
                    Tab::Lists => self.lists_page(ui),
                    Tab::Settings => self.settings(ui),
                }
                ui.add_space(EDGE);
            });
            if (out.state.clamped_offset().y - self.scroll).abs() > 0.1 {
                self.scroll = out.state.clamped_offset().y;
                ctx.request_repaint();
            }
        });
        let banner = Rect::from_min_size(body.min, vec2(body.width(), hero_h));
        self.banner(ui, banner, open);
        let bar = Rect::from_min_size(pos2(body.left(), bar_top), vec2(body.width(), bar_h));
        if !setup {
            self.bar(ui, bar);
        }
        self.status_bar(ui, Rect::from_min_max(pos2(full.left(), body.bottom()), full.max));
        self.sheet(&ctx, body);
        self.confirm_dialog(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dm_core::lists::{ListMod, ModList};

    /// Drives the real window in memory. Set DM_SHOTS to a folder to get pictures.
    #[test]
    fn wheel_folds_the_banner_and_installed_mods_are_listed() {
        let game = std::env::temp_dir().join(format!("dm-app-ui-{}", std::process::id()));
        for folder in ["DefiladeSE", "zombies"] {
            std::fs::create_dir_all(game.join("mods").join(folder)).unwrap();
        }
        std::fs::write(game.join("Defilade.exe"), b"").unwrap();
        std::fs::write(game.join("mods/zombies/mod.json"), r#"{"name":"The Undead"}"#).unwrap();
        let config = dm_core::store::Config {
            game_root: game.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mods: Vec<CatalogMod> = match std::env::var("DM_SHOTS") {
            Ok(_) => dm_core::catalog::load().unwrap().0,
            Err(_) => Vec::new(),
        };
        let mut app = None;
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(1280.0, 840.0))
            .with_max_steps(400)
            .build_ui_state(
                move |ui, app: &mut Option<App>| {
                    if app.is_none() {
                        theme::install(ui.ctx());
                        // Mod names from Nexus come in every script.
                        ui.ctx().set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
                        let mut new = App::new(config.clone(), ui.ctx());
                        new.config.still = true;
                        new.catalog = Load::Ready(mods.clone());
                        new.refilter();
                        *app = Some(new);
                        return;
                    }
                    app.as_mut().unwrap().draw(ui);
                },
                app.take(),
            );
        let shoot = |harness: &mut egui_kittest::Harness<Option<App>>, name: &str| {
            let live = std::env::var("DM_SHOTS").ok();
            for _ in 0..if live.is_some() { 60 } else { 8 } {
                harness.step();
                if live.is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                }
            }
            if let Some(dir) = live {
                let path = std::path::Path::new(&dir).join(format!("{name}.png"));
                harness.render().unwrap().save(path).unwrap();
            }
        };
        let state = |h: &mut egui_kittest::Harness<Option<App>>, f: &dyn Fn(&mut App)| {
            f(h.state_mut().as_mut().unwrap());
        };
        state(&mut harness, &|a| a.config.setup_pending = true);
        shoot(&mut harness, "setup");
        harness.set_size(vec2(960.0, 640.0));
        shoot(&mut harness, "setup-small");
        harness.set_size(vec2(1280.0, 840.0));
        state(&mut harness, &|a| a.config.setup_pending = false);
        shoot(&mut harness, "catalogue");

        state(&mut harness, &|a| a.go(Tab::Installed));
        shoot(&mut harness, "installed");
        let names: Vec<String> = harness.state().as_ref().unwrap().installed.iter()
            .map(|i| i.name.clone())
            .collect();
        assert_eq!(names, ["DefiladeSE", "The Undead"]);

        state(&mut harness, &|a| {
            a.go(Tab::Lists);
            let make = |id, name: &str| ListMod {
                mod_id: id,
                name: name.into(),
                folder: String::new(),
            };
            a.lists = vec![ModList {
                name: "Friday war".into(),
                mods: vec![make(3, "DefiladeSE"), make(5, "Brutal Gore"), make(203, "The Undead")],
            }];
        });
        shoot(&mut harness, "lists");
        state(&mut harness, &|a| a.go(Tab::Installed));

        state(&mut harness, &|a| {
            a.confirm = Some(Confirm::Uninstall {
                folder: "zombies".into(),
                name: "The Undead".into(),
            });
        });
        shoot(&mut harness, "confirm");
        state(&mut harness, &|a| {
            a.confirm = None;
            a.go(Tab::Settings);
        });
        harness.set_size(vec2(960.0, 640.0));
        shoot(&mut harness, "settings-small");
        assert_eq!(harness.state().as_ref().unwrap().scroll, 0.0);

        // Pointer over the banner: the wheel must still move the page.
        harness.event(egui::Event::PointerMoved(pos2(300.0, 60.0)));
        harness.step();
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Wheel,
            delta: vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        shoot(&mut harness, "settings-scrolled");
        assert!(harness.state().as_ref().unwrap().scroll > 50.0);

        state(&mut harness, &|a| a.go(Tab::Catalogue));
        harness.set_size(vec2(1280.0, 840.0));
        shoot(&mut harness, "catalogue-top");
        harness.event(egui::Event::PointerMoved(pos2(300.0, 60.0)));
        harness.step();
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Wheel,
            delta: vec2(0.0, -700.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        shoot(&mut harness, "catalogue-scrolled");
        state(&mut harness, &|a| {
            a.sort = Sort::Likes;
            a.refilter();
        });
        harness.set_size(vec2(960.0, 640.0));
        shoot(&mut harness, "likes-small");
    }

    #[test]
    fn labels_read_well() {
        assert_eq!(day("2026-12-05T17:14:21Z"), "5 Dec 2026");
        assert_eq!(day(""), "");
        assert_eq!(thousands(68_485), "68,485");
        assert_eq!(thousands(594), "594");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(size_label(1_149_276_160), "1.1 GB");
        assert_eq!(size_label(500), "1 KB");
    }
}
