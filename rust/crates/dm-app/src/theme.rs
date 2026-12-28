use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    ThemePreference, Visuals,
};
use std::sync::Arc;

// Sampled from Defilade's own HUD: warm black plates, sand gold for what is
// active, a red diamond for trouble.
pub const GROUND: Color32 = Color32::from_rgb(0x0d, 0x0b, 0x0c);
pub const PLATE: Color32 = Color32::from_rgb(0x17, 0x14, 0x14);
pub const PLATE_HIGH: Color32 = Color32::from_rgb(0x26, 0x21, 0x20);
pub const LINE: Color32 = Color32::from_rgb(0x3a, 0x34, 0x32);
pub const LINE_HIGH: Color32 = Color32::from_rgb(0x7a, 0x70, 0x6b);
pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf1, 0xec);
pub const MUTED: Color32 = Color32::from_rgb(0xb8, 0xaf, 0xa7);
pub const DIM: Color32 = Color32::from_rgb(0x95, 0x8c, 0x84);
pub const GOLD: Color32 = Color32::from_rgb(0xe8, 0xbb, 0x66);
pub const GOLD_HIGH: Color32 = Color32::from_rgb(0xff, 0xd8, 0x8c);
pub const INK: Color32 = Color32::from_rgb(0x1b, 0x13, 0x07);
pub const RED: Color32 = Color32::from_rgb(0xee, 0x6c, 0x58);
pub const GREEN: Color32 = Color32::from_rgb(0x8f, 0xc7, 0x7c);

pub const RADIUS: u8 = 4;

#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Medium,
    Semi,
    Title,
}

impl Face {
    pub fn at(self, size: f32) -> FontId {
        let family = match self {
            Face::Body => FontFamily::Proportional,
            Face::Medium => FontFamily::Name("medium".into()),
            Face::Semi => FontFamily::Name("semi".into()),
            Face::Title => FontFamily::Name("title".into()),
        };
        FontId::new(size, family)
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let faces: [(&str, FontFamily, &'static [u8]); 4] = [
        (
            "barlow",
            FontFamily::Proportional,
            include_bytes!("../assets/fonts/Barlow-Regular.ttf"),
        ),
        (
            "barlow-medium",
            FontFamily::Name("medium".into()),
            include_bytes!("../assets/fonts/Barlow-Medium.ttf"),
        ),
        (
            "barlow-semi",
            FontFamily::Name("semi".into()),
            include_bytes!("../assets/fonts/Barlow-SemiBold.ttf"),
        ),
        (
            "barlow-title",
            FontFamily::Name("title".into()),
            include_bytes!("../assets/fonts/BarlowSemiCondensed-Bold.ttf"),
        ),
    ];
    for (name, family, bytes) in faces {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_string()];
        chain.extend(fallback.iter().cloned());
        fonts.families.insert(family, chain);
    }
    fonts
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::Dark);
    ctx.set_fonts(fonts());

    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = GROUND;
    visuals.window_fill = PLATE;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.extreme_bg_color = GROUND;
    visuals.selection.bg_fill = Color32::from_rgb(0x6b, 0x50, 0x20);
    visuals.selection.stroke = Stroke::new(1.0, GOLD_HIGH);
    visuals.text_cursor.stroke = Stroke::new(2.0, GOLD);
    let w = &mut visuals.widgets;
    for (state, fill) in [
        (&mut w.noninteractive, PLATE),
        (&mut w.inactive, LINE),
        (&mut w.hovered, LINE_HIGH),
        (&mut w.active, GOLD),
        (&mut w.open, PLATE_HIGH),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.corner_radius = CornerRadius::same(RADIUS);
    }
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.text_styles.insert(TextStyle::Body, Face::Body.at(15.0));
        style
            .text_styles
            .insert(TextStyle::Button, Face::Semi.at(14.0));
        style.text_styles.insert(TextStyle::Small, Face::Body.at(13.0));
    });
}
