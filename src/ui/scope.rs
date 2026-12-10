//! Osciloscópio: eixos e gatilhos ao longo do tempo (valores brutos, sem suavização).

use eframe::egui::{pos2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Shape, Stroke};

use super::theme::*;
use crate::input::Sample;

pub const SERIES: [(&str, Color32); 6] = [
    ("LX", Color32::from_rgb(90, 160, 255)),
    ("LY", Color32::from_rgb(80, 220, 230)),
    ("RX", Color32::from_rgb(255, 150, 60)),
    ("RY", Color32::from_rgb(250, 210, 70)),
    ("LT", Color32::from_rgb(110, 220, 120)),
    ("RT", Color32::from_rgb(240, 110, 170)),
];

fn val(s: &Sample, i: usize) -> f32 {
    match i {
        0 => s.left().0,
        1 => s.left().1,
        2 => s.right().0,
        3 => s.right().1,
        4 => s.ltf(),
        _ => s.rtf(),
    }
}

pub fn draw(
    p: &Painter,
    rect: Rect,
    hist: &[Sample],
    current: Option<Sample>,
    now: f64,
    secs: f64,
    show: &[bool; 6],
) {
    let p = p.with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(8), PANEL_DARK);
    let half = rect.height() / 2.0 - 8.0;
    let ymap = |v: f32| rect.center().y - v.clamp(-1.05, 1.05) * half;
    let xmap = |t: f64| rect.max.x - ((now - t) / secs) as f32 * rect.width();

    for v in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let col = if v == 0.0 { BODY_EDGE } else { GRID };
        p.line_segment([pos2(rect.min.x, ymap(v)), pos2(rect.max.x, ymap(v))], Stroke::new(1.0, col));
    }
    let mut t = now.floor();
    while t > now - secs {
        let x = xmap(t);
        p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], Stroke::new(1.0, alpha(GRID, 0.6)));
        t -= 1.0;
    }
    for (v, s) in [(1.0, "+1"), (0.0, "0"), (-1.0, "-1")] {
        p.text(pos2(rect.min.x + 4.0, ymap(v)), Align2::LEFT_CENTER, s, FontId::monospace(10.0), TEXT_DIM);
    }

    let t0 = now - secs;
    for (i, &(_, col)) in SERIES.iter().enumerate() {
        if !show[i] {
            continue;
        }
        let mut pts = Vec::with_capacity(hist.len() * 2 + 2);
        let mut prev: Option<f32> = None;
        for s in hist {
            let v = val(s, i);
            if s.t < t0 {
                prev = Some(v);
                continue;
            }
            let x = xmap(s.t);
            if let Some(pv) = prev {
                if pts.is_empty() {
                    pts.push(pos2(rect.min.x, ymap(pv)));
                }
                pts.push(pos2(x, ymap(pv)));
            }
            pts.push(pos2(x, ymap(v)));
            prev = Some(v);
        }
        if let Some(v) = prev.or(current.map(|c| val(&c, i))) {
            if pts.is_empty() {
                pts.push(pos2(rect.min.x, ymap(v)));
            }
            pts.push(pos2(rect.max.x, ymap(v)));
        }
        if pts.len() >= 2 {
            p.add(Shape::line(pts, Stroke::new(1.5, col)));
        }
    }
}
