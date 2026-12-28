use eframe::egui::{
    self, Color32, CornerRadius, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle,
    ThemePreference, Vec2, Visuals,
};

// Palette: Defilade tactical HUD.
pub const GROUND: Color32 = Color32::from_rgb(0x0a, 0x0b, 0x0d);
pub const PANEL: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x1a, 0x1c, 0x20);
pub const PANEL_HIGH: Color32 = Color32::from_rgb(0x22, 0x24, 0x2a);
pub const LINE: Color32 = Color32::from_rgb(0x45, 0x4a, 0x54);
pub const LINE_MUTED: Color32 = Color32::from_rgb(0x6b, 0x70, 0x79);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe6, 0xe1);
pub const MUTED: Color32 = Color32::from_rgb(0xc9, 0xc5, 0xbd);
pub const OLIVE: Color32 = Color32::from_rgb(0x9d, 0xb0, 0x5c);
pub const OLIVE_DIM: Color32 = Color32::from_rgb(0x6f, 0x81, 0x52);
pub const OLIVE_BG: Color32 = Color32::from_rgb(0x2e, 0x3a, 0x1e);
pub const AMBER: Color32 = Color32::from_rgb(0xe0, 0xb9, 0x3c);
pub const AMBER_BG: Color32 = Color32::from_rgb(0x2a, 0x24, 0x10);
pub const DANGER: Color32 = Color32::from_rgb(0xd8, 0x4a, 0x3a);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x3a, 0x1c, 0x18);

// Spacing scale: 8 / 12 / 16.
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const HEADING_HEIGHT: f32 = 26.0;

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::Dark);

    // Default bundled fonts; eframe's native system provider supplies fallback glyphs.
    ctx.set_fonts(FontDefinitions::default());

    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = GROUND;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.window_corner_radius = CornerRadius::same(3);
    visuals.menu_corner_radius = CornerRadius::same(3);
    visuals.extreme_bg_color = GROUND;
    visuals.text_edit_bg_color = Some(GROUND);
    visuals.faint_bg_color = PANEL_ALT;
    visuals.hyperlink_color = OLIVE;
    visuals.warn_fg_color = AMBER;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = OLIVE_BG;
    visuals.selection.stroke = Stroke::new(1.0, OLIVE);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = GROUND;
    widgets.noninteractive.weak_bg_fill = GROUND;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.noninteractive.corner_radius = CornerRadius::same(3);

    widgets.inactive.bg_fill = PANEL_ALT;
    widgets.inactive.weak_bg_fill = PANEL_HIGH;
    widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.inactive.corner_radius = CornerRadius::same(3);

    widgets.hovered.bg_fill = PANEL_HIGH;
    widgets.hovered.weak_bg_fill = PANEL_HIGH;
    widgets.hovered.bg_stroke = Stroke::new(1.0, LINE_MUTED);
    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.hovered.corner_radius = CornerRadius::same(3);

    widgets.active.bg_fill = PANEL;
    widgets.active.weak_bg_fill = PANEL;
    widgets.active.bg_stroke = Stroke::new(1.0, OLIVE_DIM);
    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.active.corner_radius = CornerRadius::same(3);

    widgets.open.bg_fill = PANEL_HIGH;
    widgets.open.weak_bg_fill = PANEL_HIGH;
    widgets.open.bg_stroke = Stroke::new(1.0, LINE_MUTED);
    widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.open.corner_radius = CornerRadius::same(3);

    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(SPACE_2, SPACE_2);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        style.spacing.window_margin = Margin::same(12);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.indent = SPACE_4;
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(15.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(11.5, FontFamily::Monospace),
        );
    });
}
