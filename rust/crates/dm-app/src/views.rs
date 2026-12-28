//! The window: battlefield banner, HUD bar, catalogue, mod sheet.

use dm_core::catalog::{CatalogFile, CatalogMod};
use dm_core::launch::open_folder;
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
const GAP: f32 = 14.0;
const STATUS_H: f32 = 40.0;
const HERO_MIN: f32 = 76.0;
const SHEET_W: f32 = 480.0;
const CAPTION: f32 = 64.0;

fn child(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), add);
}

fn compact(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=99_999 => format!("{:.1}k", n as f64 / 1e3),
        100_000..=999_999 => format!("{}k", n / 1_000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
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

/// Tile rectangles relative to the grid's top-left, and the grid height.
/// With `lead`, the first tile takes two columns and two rows.
fn grid(count: usize, width: f32, lead: bool) -> (Vec<Rect>, f32) {
    let cols = (((width + GAP) / (252.0 + GAP)) as usize).max(2);
    let w = (width - GAP * (cols - 1) as f32) / cols as f32;
    let h = (w * 9.0 / 16.0 + CAPTION).round();
    let lead = lead && cols >= 3;
    let mut rects = Vec::with_capacity(count);
    let mut cell = 0;
    for i in 0..count {
        let span = if lead && i == 0 { 2.0 } else { 1.0 };
        while lead && i > 0 && cell / cols < 2 && cell % cols < 2 {
            cell += 1;
        }
        let at = pos2(
            (cell % cols) as f32 * (w + GAP),
            (cell / cols) as f32 * (h + GAP),
        );
        rects.push(Rect::from_min_size(
            at,
            vec2(w * span + GAP * (span - 1.0), h * span + GAP * (span - 1.0)),
        ));
        cell += 1;
    }
    let bottom = rects.iter().map(|r| r.bottom()).fold(0.0, f32::max);
    (rects, bottom)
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

fn mod_tile(
    ui: &mut Ui,
    images: &mut Images,
    m: &CatalogMod,
    rect: Rect,
    installed: bool,
) -> Response {
    let big = rect.width() > 400.0;
    let response = ui.interact(rect, Id::unique(("tile", m.mod_id)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &m.name));
    if response.gained_focus() {
        ui.scroll_to_rect(rect, None);
    }
    let h = hover(ui, &response);
    let cut = if big { 26.0 } else { 16.0 };
    let caption = if big { 104.0 } else { CAPTION };
    let art = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - caption));
    plate(
        ui.painter(),
        rect,
        cut,
        mix(theme::PLATE, theme::PLATE_HIGH, h),
        Stroke::NONE,
    );
    let look = (1.0 + 0.05 * h, 0.86 + 0.14 * h);
    mod_picture(ui, images, Some(m), art, cut, big, look);

    let painter = ui.painter();
    let count = compact(m.downloads);
    let tag = text(&count, Face::Semi, 14.0, theme::TEXT);
    let tag_w = tag.galley(painter).size().x + 34.0;
    let tag_rect = Rect::from_min_size(art.min, vec2(tag_w, 26.0));
    painter.rect_filled(tag_rect, 0.0, theme::GROUND.gamma_multiply(0.86));
    icon(
        painter,
        Icon::Download,
        pos2(tag_rect.left() + 14.0, tag_rect.center().y),
        theme::MUTED,
    );
    tag.mid(painter, tag_rect.left() + 26.0, tag_rect.center().y);

    let x = rect.left() + 14.0;
    let inner = rect.width() - 28.0;
    let author = m.author.as_deref().unwrap_or("Unknown author");
    let (size, top) = if big { (24.0, 12.0) } else { (16.0, 10.0) };
    let name = text(&m.name, Face::Title, size, theme::TEXT)
        .fit(inner, 1)
        .at(painter, pos2(x, art.bottom() + top));
    let mut y = name.bottom() + 2.0;
    if big {
        let summary = m.summary.as_deref().unwrap_or("").replace('\n', " ");
        y = text(&summary, Face::Body, 14.0, theme::MUTED)
            .fit(inner, 1)
            .at(painter, pos2(x, y))
            .bottom()
            + 2.0;
    }
    let mut left = x;
    if installed {
        icon(painter, Icon::Check, pos2(left + 6.0, y + 9.0), theme::GREEN);
        left = text("Installed", Face::Semi, 13.5, theme::GREEN)
            .at(painter, pos2(left + 18.0, y))
            .right()
            + 10.0;
    }
    text(author, Face::Medium, 13.5, theme::DIM)
        .fit(rect.right() - 14.0 - left, 1)
        .at(painter, pos2(left, y));
    plate(
        painter,
        rect,
        cut,
        Color32::TRANSPARENT,
        Stroke::new(1.0 + h, mix(theme::LINE, theme::GOLD, h)),
    );
    focus_ring(painter, &response, rect);
    response
}

fn notice(ui: &mut Ui, title: &str, body: &str) {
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
        child(ui, row, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (label, sort) in [
                ("Updated", Sort::Updated),
                ("New", Sort::New),
                ("Popular", Sort::Popular),
            ] {
                if chip(ui, label, self.sort == sort).clicked() {
                    self.sort = sort;
                    changed = true;
                }
            }
            let left = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(left, 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width(left);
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
                },
            );
        });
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
                let (rects, height) = grid(9, ui.available_width(), true);
                let origin = ui.cursor().min;
                let pulse = 0.5 + 0.5 * (ui.input(|i| i.time) * 3.0).sin() as f32;
                for rect in rects {
                    let fill = mix(theme::PLATE, theme::PLATE_HIGH, pulse);
                    let rect = rect.translate(origin.to_vec2());
                    plate(ui.painter(), rect, 16.0, fill, Stroke::NONE);
                }
                ui.allocate_space(vec2(1.0, height));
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
            let lead = self.query.is_empty();
            let (rects, height) = grid(self.shown.len(), ui.available_width(), lead);
            let origin = ui.cursor().min.to_vec2();
            let view = ui.clip_rect().expand(240.0);
            let mut open = None;
            for (rect, &i) in rects.iter().zip(&self.shown) {
                let rect = rect.translate(origin);
                if !rect.intersects(view) {
                    continue;
                }
                let m = &mods[i];
                let here = self.installed.iter().any(|x| x.mod_id == m.mod_id);
                if mod_tile(ui, &mut self.images, m, rect, here).clicked() {
                    open = Some(m.mod_id);
                }
            }
            ui.allocate_space(vec2(1.0, height));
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
            let width = rect.right() - 150.0 - x;
            let name = text(&item.name, Face::Title, 19.0, theme::TEXT)
                .fit(width, 1)
                .at(ui.painter(), pos2(x, rect.top() + 20.0));
            let mut detail = format!("mods/{}", item.folder);
            if !item.version.is_empty() {
                detail = format!("Version {}, in {detail}", item.version);
            }
            text(&detail, Face::Body, 14.0, theme::MUTED)
                .fit(width, 1)
                .at(ui.painter(), pos2(x, name.bottom() + 4.0));
            focus_ring(ui.painter(), &response, rect);
            if response.clicked() {
                open = Some(item.mod_id);
            }
            let place = Rect::from_min_max(
                pos2(rect.right() - 140.0, rect.top()),
                rect.right_bottom() - vec2(16.0, 0.0),
            );
            child(ui, place, Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    if btn("Uninstall", Kind::Danger).show(ui).clicked() {
                        remove = Some((item.folder.clone(), item.name.clone()));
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
                "{} downloads, {} endorsements",
                compact(m.downloads),
                compact(m.endorsements)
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
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.images.poll(&ctx);
        self.tick();

        let full = ctx.content_rect();
        ui.set_clip_rect(full);
        ui.painter().rect_filled(full, 0.0, theme::GROUND);
        let body = Rect::from_min_max(full.min, full.max - vec2(0.0, STATUS_H));
        let hero_max = (full.width() * 0.235).clamp(240.0, 400.0).min(full.height() * 0.42);
        let hero_h = (hero_max - self.scroll).clamp(HERO_MIN, hero_max);
        let open = (hero_h - HERO_MIN) / (hero_max - HERO_MIN);
        let bar_h = if self.tab == Tab::Catalogue { 106.0 } else { 64.0 };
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
                    Tab::Catalogue => self.catalogue(ui),
                    Tab::Installed => self.installed_list(ui),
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
        self.bar(ui, bar);
        self.status_bar(ui, Rect::from_min_max(pos2(full.left(), body.bottom()), full.max));
        self.sheet(&ctx, body);
        self.confirm_dialog(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_tiles_never_overlap() {
        for (count, width) in [(1, 900.0), (9, 904.0), (40, 1224.0), (7, 400.0), (30, 1800.0)] {
            let (rects, height) = grid(count, width, true);
            for (i, a) in rects.iter().enumerate() {
                assert!(a.right() <= width + 0.5 && a.bottom() <= height + 0.5);
                for b in &rects[i + 1..] {
                    assert!(!a.shrink(1.0).intersects(b.shrink(1.0)), "{a:?} {b:?}");
                }
            }
        }
    }

    /// Drives the real window in memory. Set DM_SHOTS to a folder to get pictures.
    #[test]
    fn wheel_folds_the_banner_and_installed_mods_are_listed() {
        let game = std::env::temp_dir().join(format!("dm-app-ui-{}", std::process::id()));
        for folder in ["DefiladeSE", "zombies"] {
            std::fs::create_dir_all(game.join("mods").join(folder)).unwrap();
        }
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
        shoot(&mut harness, "catalogue");

        state(&mut harness, &|a| a.go(Tab::Installed));
        shoot(&mut harness, "installed");
        let names: Vec<String> = harness.state().as_ref().unwrap().installed.iter()
            .map(|i| i.name.clone())
            .collect();
        assert_eq!(names, ["DefiladeSE", "The Undead"]);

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
    }

    #[test]
    fn labels_read_well() {
        assert_eq!(day("2026-12-05T17:14:21Z"), "5 Dec 2026");
        assert_eq!(day(""), "");
        assert_eq!(compact(68_485), "68.5k");
        assert_eq!(size_label(1_149_276_160), "1.1 GB");
        assert_eq!(size_label(500), "1 KB");
    }
}
