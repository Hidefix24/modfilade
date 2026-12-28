//! The live battlefield at the top of the window: the game's own key art,
//! drifting, with burning wrecks, tracer salvos and falling snow.

use eframe::egui::epaint::Mesh;
use eframe::egui::{
    lerp, pos2, remap_clamp, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke,
    TextureHandle, Vec2,
};

use crate::theme::{self, Face};
use crate::widgets::text;

/// Key art size and the part of it that holds the fight on open snow.
const ART: Vec2 = Vec2::new(1920.0, 620.0);
const VIEW_LEFT: f32 = 672.0;
const VIEW_WIDTH: f32 = 1200.0;
const SNOW_TOP: f32 = 236.0;
/// Lettering inside Steam's 640x360 logo canvas.
const LOGO_UV: Rect = Rect {
    min: Pos2::new(48.0 / 640.0, 126.0 / 360.0),
    max: Pos2::new(597.0 / 640.0, 232.0 / 360.0),
};
const LOGO_RATIO: f32 = 549.0 / 106.0;

/// Deterministic pseudo-random value in 0..1.
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}

fn glow(painter: &Painter, c: Pos2, r: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, color);
    for i in 0..24 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        mesh.colored_vertex(c + r * Vec2::angled(a), Color32::TRANSPARENT);
        mesh.add_triangle(0, i + 1, (i + 1) % 24 + 1);
    }
    painter.add(Shape::mesh(mesh));
}

fn puff(painter: &Painter, c: Pos2, r: f32, alpha: f32) {
    let color = Color32::from_rgba_unmultiplied(38, 32, 30, (alpha * 255.0) as u8);
    glow(painter, c, r, color);
}

/// `open` goes from 1 (full banner) to 0 (collapsed strip).
pub fn paint(
    painter: &Painter,
    rect: Rect,
    art: Option<&TextureHandle>,
    logo: Option<&TextureHandle>,
    time: f64,
    open: f32,
) {
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, theme::PLATE);

    if let Some(art) = art {
        let t = time as f32;
        let left = VIEW_LEFT + 40.0 * (t * 0.05).sin();
        let scale = rect.width() / VIEW_WIDTH;
        // Folding the banner slides down to empty snow, where the logo stays readable.
        let top = 104.0 + 6.0 * (t * 0.037).cos() + SNOW_TOP * (1.0 - open);
        let uv = Rect::from_min_size(
            pos2(left / ART.x, top / ART.y),
            vec2(VIEW_WIDTH / ART.x, rect.height() / scale / ART.y),
        );
        painter.image(art.id(), rect, uv, Color32::WHITE);
        let on_art = |x: f32, y: f32| rect.min + vec2(x - left, y - top) * scale;
        battle(&painter, &on_art, scale, time);
        snow(&painter, rect, t);
    }

    let full = (rect.height() - 62.0).max(46.0) * LOGO_RATIO;
    let width = lerp(236.0..=full, open);
    let size = vec2(width, width / LOGO_RATIO);
    let y = lerp(
        rect.center().y..=(rect.bottom() - 28.0 - size.y / 2.0),
        open,
    );
    let place = Rect::from_min_size(pos2(rect.left() + 28.0, y - size.y / 2.0), size);
    match logo {
        Some(logo) => {
            painter.image(logo.id(), place, LOGO_UV, Color32::WHITE);
        }
        None => {
            let ink = if art.is_some() { theme::INK } else { theme::TEXT };
            text("DEFILADE", Face::Title, size.y * 0.9, ink)
                .track(4.0)
                .mid(&painter, place.left(), y);
        }
    }
}

fn battle(painter: &Painter, on_art: &impl Fn(f32, f32) -> Pos2, scale: f32, time: f64) {
    let t = time as f32;
    for (i, (x, y)) in [(1193.0, 66.0), (1268.0, 62.0), (1262.0, 150.0)]
        .into_iter()
        .enumerate()
    {
        let seed = i as f32 * 1.7;
        for n in 0..5 {
            let age = (t * 0.16 + n as f32 / 5.0 + seed).fract();
            let c = on_art(x + age * 46.0 + 5.0 * (t + n as f32).sin(), y - 14.0 - age * 95.0);
            let alpha = remap_clamp(age, 0.0..=0.15, 0.0..=0.42) * (1.0 - age);
            puff(painter, c, (16.0 + age * 58.0) * scale, alpha);
        }
        let flicker = 0.62 + 0.2 * (t * 11.0 + seed).sin() + 0.18 * (t * 17.3 + seed * 3.0).sin();
        glow(
            painter,
            on_art(x, y),
            62.0 * scale,
            Color32::from_rgba_premultiplied(
                (190.0 * flicker) as u8,
                (92.0 * flicker) as u8,
                (22.0 * flicker) as u8,
                0,
            ),
        );
    }

    // A three-round salvo every 3.4 s, trading sides.
    let cycle = time / 3.4;
    let turn = cycle as u32;
    let clock = cycle.fract() as f32 * 3.4;
    let (from, to) = if turn.is_multiple_of(2) {
        ((820.0, 40.0), (1236.0, 128.0))
    } else {
        ((1352.0, 212.0), (1010.0, 96.0))
    };
    for shot in 0..3u32 {
        let age = (clock - shot as f32 * 0.17) / 0.42;
        if !(0.0..=1.25).contains(&age) {
            continue;
        }
        let spread = (noise(turn * 3 + shot) - 0.5) * 34.0;
        let point = |k: f32| {
            on_art(
                lerp(from.0..=to.0, k),
                lerp(from.1..=(to.1 + spread), k),
            )
        };
        if age < 1.0 {
            let tail = point((age - 0.16).max(0.0));
            let head = point(age);
            painter.line_segment(
                [tail, head],
                Stroke::new(5.0 * scale, Color32::from_rgba_unmultiplied(255, 120, 20, 90)),
            );
            painter.line_segment(
                [tail, head],
                Stroke::new(2.0 * scale, Color32::from_rgb(255, 196, 70)),
            );
        } else {
            let k = 1.0 - (age - 1.0) / 0.25;
            glow(
                painter,
                point(1.0),
                44.0 * scale,
                Color32::from_rgba_premultiplied(
                    (255.0 * k) as u8,
                    (180.0 * k) as u8,
                    (80.0 * k) as u8,
                    0,
                ),
            );
        }
    }
}

fn snow(painter: &Painter, rect: Rect, t: f32) {
    for i in 0..110u32 {
        let depth = 0.4 + 0.6 * noise(i * 3 + 1);
        let x = (noise(i * 3) + t * 0.018 * depth + 0.008 * (t * 0.8 + i as f32).sin()).fract();
        let y = (noise(i * 3 + 2) + t * 0.075 * depth).fract();
        painter.circle_filled(
            rect.min + vec2(x, y) * rect.size(),
            1.0 + 1.5 * depth,
            Color32::from_white_alpha((120.0 + 110.0 * depth) as u8),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn noise_stays_in_range() {
        assert!((0..1000).all(|n| (0.0..=1.0).contains(&super::noise(n))));
    }
}
