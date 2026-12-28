//! Defilade HUD pieces: clipped-corner picture tiles, plates, tabs, buttons.

use std::sync::Arc;

use eframe::egui::epaint::{Mesh, PathShape, StrokeKind};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    lerp, pos2, vec2, Color32, CornerRadius, Frame, Galley, Margin, Painter, Pos2, Rect, Response,
    Rgba, RichText, Sense, Shape, Stroke, TextEdit, TextureHandle, Ui, WidgetInfo, Role,
};

use crate::theme::{self, Face, RADIUS};

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from(lerp(Rgba::from(a)..=Rgba::from(b), t))
}

pub struct Text<'a> {
    pub s: &'a str,
    pub face: Face,
    pub size: f32,
    pub color: Color32,
    pub track: f32,
    pub width: f32,
    pub rows: usize,
}

/// One line of text; adjust the fields that differ.
pub fn text(s: &str, face: Face, size: f32, color: Color32) -> Text<'_> {
    Text {
        s,
        face,
        size,
        color,
        track: 0.0,
        width: f32::INFINITY,
        rows: 1,
    }
}

impl Text<'_> {
    pub fn track(mut self, track: f32) -> Self {
        self.track = track;
        self
    }

    pub fn fit(mut self, width: f32, rows: usize) -> Self {
        self.width = width.max(1.0);
        self.rows = rows;
        self
    }

    pub fn galley(&self, painter: &Painter) -> Arc<Galley> {
        let mut job = LayoutJob::single_section(
            self.s.to_string(),
            TextFormat {
                font_id: self.face.at(self.size),
                color: self.color,
                extra_letter_spacing: self.track,
                line_height: Some((self.size * 1.3).round()),
                ..Default::default()
            },
        );
        job.wrap = TextWrapping {
            max_width: self.width,
            max_rows: self.rows,
            ..Default::default()
        };
        painter.layout_job(job)
    }

    /// Paint with the top-left corner at `pos`; returns the painted size.
    pub fn at(&self, painter: &Painter, pos: Pos2) -> Rect {
        let galley = self.galley(painter);
        let rect = Rect::from_min_size(pos, galley.size());
        painter.galley(pos, galley, self.color);
        rect
    }

    /// Paint vertically centred on `y`, starting at `x`.
    pub fn mid(&self, painter: &Painter, x: f32, y: f32) -> Rect {
        let h = self.galley(painter).size().y;
        self.at(painter, pos2(x, y - h / 2.0))
    }

    /// Add to a flowing layout.
    pub fn show(&self, ui: &mut Ui) -> Response {
        let galley = self.galley(ui.painter());
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.s));
        ui.painter().galley(rect.min, galley, self.color);
        response
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    None,
    Play,
    Search,
    Download,
    Close,
    Check,
    Folder,
    External,
}

pub fn icon(painter: &Painter, kind: Icon, c: Pos2, color: Color32) {
    let s = Stroke::new(1.8, color);
    let p = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let line = |pts: Vec<Pos2>| {
        painter.add(Shape::line(pts, s));
    };
    match kind {
        Icon::None => {}
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(-4.0, -6.0), p(6.5, 0.0), p(-4.0, 6.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Search => {
            painter.circle_stroke(p(-1.5, -1.5), 5.0, s);
            line(vec![p(2.2, 2.2), p(6.5, 6.5)]);
        }
        Icon::Download => {
            line(vec![p(0.0, -6.5), p(0.0, 2.5)]);
            line(vec![p(-4.0, -1.5), p(0.0, 2.5), p(4.0, -1.5)]);
            line(vec![p(-6.0, 6.0), p(6.0, 6.0)]);
        }
        Icon::Close => {
            line(vec![p(-5.0, -5.0), p(5.0, 5.0)]);
            line(vec![p(5.0, -5.0), p(-5.0, 5.0)]);
        }
        Icon::Check => line(vec![p(-5.0, 0.0), p(-1.5, 4.0), p(5.5, -4.5)]),
        Icon::Folder => {
            painter.add(Shape::closed_line(
                vec![
                    p(-6.5, -5.0),
                    p(-1.5, -5.0),
                    p(0.5, -2.5),
                    p(6.5, -2.5),
                    p(6.5, 5.5),
                    p(-6.5, 5.5),
                ],
                s,
            ));
        }
        Icon::External => {
            line(vec![p(-1.0, -4.0), p(-5.5, -4.0), p(-5.5, 5.5), p(4.0, 5.5), p(4.0, 1.0)]);
            line(vec![p(-1.0, 1.0), p(6.0, -6.0)]);
            line(vec![p(1.5, -6.0), p(6.0, -6.0), p(6.0, -1.5)]);
        }
    }
}

/// The HUD's objective marker, used for every status.
pub fn diamond(painter: &Painter, c: Pos2, r: f32, color: Color32, filled: bool) {
    let pts = vec![
        pos2(c.x, c.y - r),
        pos2(c.x + r, c.y),
        pos2(c.x, c.y + r),
        pos2(c.x - r, c.y),
    ];
    let fill = if filled { color } else { Color32::TRANSPARENT };
    painter.add(Shape::convex_polygon(pts, fill, Stroke::new(1.5, color)));
}

/// Outline of a tile whose top-right corner is cut, as in the build menu.
fn clipped(rect: Rect, cut: f32) -> Vec<Pos2> {
    vec![
        rect.left_top(),
        pos2(rect.right() - cut, rect.top()),
        pos2(rect.right(), rect.top() + cut),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

pub fn plate(painter: &Painter, rect: Rect, cut: f32, fill: Color32, stroke: Stroke) {
    painter.add(PathShape::convex_polygon(clipped(rect, cut), fill, stroke));
}

/// Picture cropped to fill `rect`, top-right corner cut. `zoom` > 1 pushes in.
pub fn picture(
    painter: &Painter,
    texture: &TextureHandle,
    rect: Rect,
    cut: f32,
    zoom: f32,
    tint: Color32,
) {
    let size = texture.resolution_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y) * zoom;
    let uv = vec2(
        rect.width() / (size.x * scale),
        rect.height() / (size.y * scale),
    );
    let origin = pos2(0.5 - uv.x / 2.0, 0.5 - uv.y / 2.0);
    let mut mesh = Mesh::with_texture(texture.id());
    for p in clipped(rect, cut) {
        let rel = (p - rect.min) / rect.size();
        mesh.vertices.push(eframe::egui::epaint::Vertex {
            pos: p,
            uv: origin + rel * uv,
            color: tint,
        });
    }
    for i in 1..4 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// Vertical fade between two colours.
pub fn fade(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (p, c) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

pub fn hover(ui: &Ui, response: &Response) -> f32 {
    let on = response.hovered() || response.has_focus();
    ui.ctx()
        .animate_bool_with_time(response.id.with("hover"), on, 0.14)
}

/// Keyboard focus is always visible.
pub fn focus_ring(painter: &Painter, response: &Response, rect: Rect) {
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same(RADIUS + 2),
            Stroke::new(2.0, theme::GOLD_HIGH),
            StrokeKind::Middle,
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Plain,
    Danger,
}

pub struct Btn<'a> {
    pub label: &'a str,
    pub kind: Kind,
    pub icon: Icon,
    pub height: f32,
    pub min_width: f32,
}

pub fn btn(label: &str, kind: Kind) -> Btn<'_> {
    Btn {
        label,
        kind,
        icon: Icon::None,
        height: 36.0,
        min_width: 0.0,
    }
}

impl Btn<'_> {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    pub fn size(mut self, min_width: f32, height: f32) -> Self {
        self.min_width = min_width;
        self.height = height;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let size = if self.height > 44.0 { 17.0 } else { 14.0 };
        let label = text(self.label, Face::Semi, size, theme::TEXT).track(0.4);
        let text_w = label.galley(ui.painter()).size().x;
        let icon_w = if self.icon == Icon::None { 0.0 } else { 24.0 };
        let width = (text_w + icon_w + 30.0).max(self.min_width);
        let (rect, response) = ui.allocate_exact_size(vec2(width, self.height), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label)
        });
        let h = hover(ui, &response);
        let (fill, line, ink) = match self.kind {
            Kind::Primary => (
                mix(theme::GOLD, theme::GOLD_HIGH, h),
                mix(theme::GOLD, theme::GOLD_HIGH, h),
                theme::INK,
            ),
            Kind::Plain => (
                mix(theme::PLATE, theme::PLATE_HIGH, h),
                mix(theme::LINE, theme::LINE_HIGH, h),
                theme::TEXT,
            ),
            Kind::Danger => (
                mix(theme::PLATE, theme::RED, h),
                mix(theme::LINE, theme::RED, h),
                mix(theme::RED, theme::INK, h),
            ),
        };
        let rect = if response.is_pointer_button_down_on() {
            rect.shrink(1.0)
        } else {
            rect
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(RADIUS),
            fill,
            Stroke::new(1.0, line),
            StrokeKind::Inside,
        );
        let x = rect.center().x - (text_w + icon_w) / 2.0;
        icon(painter, self.icon, pos2(x + 7.0, rect.center().y), ink);
        Text { color: ink, ..label }.mid(painter, x + icon_w, rect.center().y);
        focus_ring(painter, &response, rect);
        response
    }
}

/// HUD tab: boxed, with the white underline on the open one.
pub fn tab(ui: &mut Ui, label: &str, count: Option<usize>, open: bool) -> Response {
    let name = text(label, Face::Semi, 15.0, theme::TEXT).track(0.3);
    let count = count.map(|n| n.to_string());
    let name_w = name.galley(ui.painter()).size().x;
    let count_w = count.as_deref().map_or(0.0, |c| {
        8.0 + text(c, Face::Medium, 14.0, theme::MUTED)
            .galley(ui.painter())
            .size()
            .x
    });
    let (rect, response) =
        ui.allocate_exact_size(vec2(name_w + count_w + 32.0, 40.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, label));
    let h = hover(ui, &response);
    let on = ui
        .ctx()
        .animate_bool_with_time(response.id.with("open"), open, 0.2);
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(RADIUS),
        mix(theme::PLATE, theme::PLATE_HIGH, h.max(on)),
        Stroke::new(1.0, mix(theme::LINE, theme::LINE_HIGH, h.max(on))),
        StrokeKind::Inside,
    );
    let color = mix(theme::MUTED, theme::TEXT, h.max(on));
    Text { color, ..name }.mid(painter, rect.left() + 16.0, rect.center().y);
    if let Some(c) = &count {
        text(c, Face::Medium, 14.0, theme::DIM).mid(
            painter,
            rect.left() + 24.0 + name_w,
            rect.center().y,
        );
    }
    let half = (rect.width() / 2.0 - 12.0) * on;
    painter.line_segment(
        [
            pos2(rect.center().x - half, rect.bottom() - 2.0),
            pos2(rect.center().x + half, rect.bottom() - 2.0),
        ],
        Stroke::new(2.5 * on, theme::TEXT),
    );
    focus_ring(painter, &response, rect);
    response
}

/// Filter or sort choice: plain text that turns gold and boxed when active.
pub fn chip(ui: &mut Ui, label: &str, on: bool) -> Response {
    let t = text(label, Face::Medium, 14.0, theme::TEXT);
    let w = t.galley(ui.painter()).size().x;
    let (rect, response) = ui.allocate_exact_size(vec2(w + 22.0, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
    let h = hover(ui, &response);
    let color = if on {
        theme::GOLD
    } else {
        mix(theme::MUTED, theme::TEXT, h)
    };
    let line = if on {
        theme::GOLD
    } else {
        mix(Color32::TRANSPARENT, theme::LINE_HIGH, h)
    };
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(RADIUS),
        Stroke::new(1.0, line),
        StrokeKind::Inside,
    );
    Text { color, ..t }.mid(ui.painter(), rect.left() + 11.0, rect.center().y);
    focus_ring(ui.painter(), &response, rect);
    response
}

pub fn field(ui: &mut Ui, hint: &str, value: &mut String, width: f32, secret: bool) -> Response {
    ui.scope(|ui| {
        // The frame is painted here so that it can react to focus.
        let (rect, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
        let slot = ui.painter().add(Shape::Noop);
        let response = ui.put(
            rect,
            TextEdit::singleline(value)
                .password(secret)
                .hint_text(RichText::new(hint).font(Face::Body.at(15.0)).color(theme::DIM))
                .font(Face::Medium.at(15.0))
                .text_color(theme::TEXT)
                .desired_width(width)
                .align(eframe::egui::Align2::LEFT_CENTER)
                .frame(Frame::new().inner_margin(Margin::symmetric(12, 9))),
        );
        let line = if response.has_focus() {
            theme::GOLD
        } else if response.hovered() {
            theme::LINE_HIGH
        } else {
            theme::LINE
        };
        ui.painter().set(
            slot,
            Shape::Rect(eframe::egui::epaint::RectShape::new(
                rect,
                CornerRadius::same(RADIUS),
                theme::PLATE,
                Stroke::new(1.0, line),
                StrokeKind::Inside,
            )),
        );
        response
    })
    .inner
}
