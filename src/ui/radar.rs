//! Radar de precisão do analógico: posição bruta, rastro, zona morta, alcance e retorno ao centro.

use eframe::egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Stroke};

use super::theme::*;
use crate::analysis::bin_angle;
use crate::input::angle_deg;

pub struct RadarData<'a> {
    pub title: &'a str,
    pub pos: (f32, f32),
    pub trail: &'a [(f32, f32)],
    pub reach: &'a [f32],
    pub settles: &'a [(f32, f32)],
    pub deadzone: f32,
    pub pressed: bool,
    pub zoom: f32,
}

pub fn draw(p: &Painter, rect: Rect, d: &RadarData) {
    let p = p.with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(10), PANEL_DARK);
    p.text(rect.min + vec2(10.0, 8.0), Align2::LEFT_TOP, d.title, FontId::proportional(13.0), TEXT_DIM);
    if d.zoom > 1.0 {
        p.text(
            pos2(rect.max.x - 10.0, rect.min.y + 8.0),
            Align2::RIGHT_TOP,
            format!("zoom {:.0}x (borda = {:.0}%)", d.zoom, 100.0 / d.zoom),
            FontId::proportional(11.0),
            WARN,
        );
    }

    let c = rect.center() + vec2(0.0, 4.0);
    let r = (rect.width().min(rect.height()) / 2.0 - 24.0).max(10.0);
    let z = d.zoom;
    let to = |x: f32, y: f32| c + vec2(x * r * z, -y * r * z);

    p.circle_filled(c, r, WELL);
    for f in [0.25, 0.5, 0.75] {
        p.circle_stroke(c, r * f, Stroke::new(1.0, GRID));
    }
    p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], Stroke::new(1.0, GRID));
    p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], Stroke::new(1.0, GRID));

    let dz = (r * d.deadzone * z).min(r);
    p.circle_filled(c, dz, alpha(WARN, 0.07));
    p.circle_stroke(c, dz, Stroke::new(1.0, alpha(WARN, 0.35)));
    p.circle_stroke(c, r, Stroke::new(if d.pressed { 3.0 } else { 1.5 }, if d.pressed { ACCENT } else { GRID }));

    // Alcance máximo por ângulo (circularidade).
    let n = d.reach.len();
    for i in 0..n {
        let j = (i + 1) % n;
        if d.reach[i] > 0.0 && d.reach[j] > 0.0 {
            let (a, b) = (bin_angle(i), bin_angle(j));
            let (ra, rb) = (d.reach[i].min(1.2), d.reach[j].min(1.2));
            p.line_segment(
                [to(a.cos() * ra, a.sin() * ra), to(b.cos() * rb, b.sin() * rb)],
                Stroke::new(1.5, alpha(ACCENT, 0.6)),
            );
        }
    }

    // Rastro.
    let m = d.trail.len();
    for k in 1..m {
        let t = k as f32 / m as f32;
        let (a, b) = (d.trail[k - 1], d.trail[k]);
        p.line_segment([to(a.0, a.1), to(b.0, b.1)], Stroke::new(2.0, alpha(TRAIL, t * 0.8)));
    }

    for &(x, y) in d.settles {
        p.circle_filled(to(x, y), 3.5, SETTLE);
    }

    let pt = to(d.pos.0, d.pos.1);
    p.line_segment([c, pt], Stroke::new(1.0, alpha(Color32::WHITE, 0.35)));
    p.circle_stroke(pt, 7.0, Stroke::new(1.5, ACCENT));
    p.circle_filled(pt, 4.0, Color32::WHITE);

    let (x, y) = d.pos;
    let mag = (x * x + y * y).sqrt();
    p.text(
        pos2(c.x, rect.max.y - 5.0),
        Align2::CENTER_BOTTOM,
        format!("{:6.1}°   {:5.1}%", angle_deg(x, y), mag * 100.0),
        FontId::monospace(12.0),
        TEXT,
    );
}
