use eframe::egui::{
    self, pos2, vec2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, LayerId, Margin,
    Response, RichText, Sense, Stroke, TextEdit, Ui,
};
use eframe::egui::style::WidgetVisuals;

use crate::theme::{self, HEADING_HEIGHT, SPACE_2, SPACE_3};

const SWEEP_PERIOD: f64 = 12.0;
const GRID_STEP: f32 = 32.0;
const GRID_INK: Color32 = Color32::from_rgba_unmultiplied_const(0x9d, 0xb0, 0x5c, 28);
const TICK_INK: Color32 = Color32::from_rgba_unmultiplied_const(0x6f, 0x81, 0x52, 230);
const SWEEP_INK: Color32 = Color32::from_rgba_unmultiplied_const(0x9d, 0xb0, 0x5c, 217);

pub fn panel(ui: &mut Ui, heading: &str, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(SPACE_3 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(heading.to_uppercase())
                    .font(FontId::new(13.0, FontFamily::Proportional))
                    .strong()
                    .extra_letter_spacing(0.8)
                    .color(theme::TEXT),
            );
            ui.add_space(SPACE_2);
            body(ui);
        });
}

struct ButtonPalette {
    base: (Color32, Color32, Color32),
    hover: (Color32, Color32, Color32),
    pressed: (Color32, Color32, Color32),
}

fn paint_widget(w: &mut WidgetVisuals, (bg, fg, border): (Color32, Color32, Color32)) {
    w.bg_fill = bg;
    w.weak_bg_fill = bg;
    w.fg_stroke = Stroke::new(1.0, fg);
    w.bg_stroke = Stroke::new(1.0, border);
    w.corner_radius = CornerRadius::same(3);
    w.expansion = 0.0;
}

fn styled_button(ui: &mut Ui, label: &str, palette: ButtonPalette) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        paint_widget(&mut widgets.inactive, palette.base);
        paint_widget(&mut widgets.hovered, palette.hover);
        paint_widget(&mut widgets.active, palette.pressed);
        paint_widget(&mut widgets.open, palette.base);
        ui.add(
            Button::new(
                RichText::new(label)
                    .font(FontId::new(12.0, FontFamily::Proportional))
                    .color(palette.base.1),
            )
            .min_size(vec2(0.0, 28.0)),
        )
    })
    .inner
}

pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    styled_button(
        ui,
        label,
        ButtonPalette {
            base: (theme::OLIVE_BG, theme::OLIVE, theme::OLIVE_DIM),
            hover: (
                Color32::from_rgb(0x3d, 0x4d, 0x28),
                theme::OLIVE,
                theme::OLIVE,
            ),
            pressed: (
                Color32::from_rgb(0x24, 0x30, 0x16),
                theme::OLIVE,
                theme::OLIVE_DIM,
            ),
        },
    )
}

pub fn neutral_button(ui: &mut Ui, label: &str) -> Response {
    styled_button(
        ui,
        label,
        ButtonPalette {
            base: (theme::PANEL_HIGH, theme::TEXT, theme::LINE),
            hover: (theme::PANEL_HIGH, theme::TEXT, theme::LINE_MUTED),
            pressed: (
                Color32::from_rgb(0x16, 0x17, 0x1a),
                theme::TEXT,
                theme::LINE,
            ),
        },
    )
}

pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    styled_button(
        ui,
        label,
        ButtonPalette {
            base: (theme::DANGER_BG, theme::DANGER, theme::DANGER),
            hover: (
                Color32::from_rgb(0x4d, 0x24, 0x1f),
                theme::DANGER,
                theme::DANGER,
            ),
            pressed: (
                Color32::from_rgb(0x2b, 0x14, 0x11),
                theme::DANGER,
                theme::DANGER,
            ),
        },
    )
}

pub fn text_field(ui: &mut Ui, label: &str, value: &mut String) -> Response {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(RichText::new(label).color(theme::LINE_MUTED))
            .font(FontId::new(12.5, FontFamily::Proportional))
            .text_color(theme::TEXT)
            .desired_width(f32::INFINITY)
            .frame(
                Frame::new()
                    .fill(theme::GROUND)
                    .stroke(Stroke::new(1.0, theme::LINE))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(Margin::symmetric(8, 6)),
            ),
    )
}

fn sweep_x(rect: egui::Rect, time: f64) -> f32 {
    let phase = (time.rem_euclid(SWEEP_PERIOD)) / SWEEP_PERIOD;
    rect.left() + phase as f32 * rect.width()
}

pub fn backdrop(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let rect = ctx.content_rect();
    let time = ui.input(|i| i.time);
    let painter = ctx.layer_painter(LayerId::background());

    painter.rect_filled(rect, 0.0, theme::GROUND);

    let mut x = rect.left();
    while x <= rect.right() {
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0, GRID_INK),
        );
        x += GRID_STEP;
    }
    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0, GRID_INK),
        );
        y += GRID_STEP;
    }

    let sx = sweep_x(rect, time);
    painter.line_segment(
        [pos2(sx, rect.top()), pos2(sx, rect.bottom())],
        Stroke::new(1.0, SWEEP_INK),
    );

    // Command-table corner ticks.
    let tick = Stroke::new(1.0, TICK_INK);
    let (inset, len) = (12.0, 30.0);
    let (l, r, t, b) = (
        rect.left() + inset,
        rect.right() - inset,
        rect.top() + inset,
        rect.bottom() - inset,
    );
    for (corner, dx, dy) in [
        (pos2(l, t), 1.0, 1.0),
        (pos2(r, t), -1.0, 1.0),
        (pos2(l, b), 1.0, -1.0),
        (pos2(r, b), -1.0, -1.0),
    ] {
        painter.line_segment([corner, pos2(corner.x + dx * len, corner.y)], tick);
        painter.line_segment([corner, pos2(corner.x, corner.y + dy * len)], tick);
    }

    ctx.request_repaint();
}

pub fn header_sweep(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEADING_HEIGHT), Sense::hover());
    let time = ui.input(|i| i.time);
    let painter = ui.painter();

    let ink = Color32::from_rgba_unmultiplied_const(0x2e, 0x3a, 0x1e, 230);
    let mut gx = rect.left();
    while gx <= rect.right() {
        painter.line_segment(
            [pos2(gx, rect.top()), pos2(gx, rect.bottom())],
            Stroke::new(1.0, ink),
        );
        gx += GRID_STEP;
    }
    painter.line_segment(
        [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0, ink),
    );
    let sx = sweep_x(rect, time);
    painter.line_segment(
        [pos2(sx, rect.top()), pos2(sx, rect.bottom())],
        Stroke::new(1.0, SWEEP_INK),
    );
    ui.ctx().request_repaint();
}

pub fn fade_in(ui: &mut Ui, key: &str, body: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(key);
    let alpha = ui.ctx().animate_bool_with_time(id, true, 0.25);
    ui.scope(|ui| {
        ui.set_opacity(alpha);
        body(ui);
    });
}
