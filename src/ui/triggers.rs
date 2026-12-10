//! Gatilhos em perfil: a lâmina gira em torno do pivô conforme o curso, com barra 0..255.

use eframe::egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke};

use super::theme::*;

pub struct TriggerData {
    pub lt: f32,
    pub rt: f32,
    pub lt_raw: u8,
    pub rt_raw: u8,
    pub lt_max: u8,
    pub rt_max: u8,
    pub lb: f32,
    pub rb: f32,
}

/// Contorno da lâmina (sentido horário, pivô na origem, comprimento ~80).
const BLADE: [(f32, f32); 8] = [
    (-8.0, -6.0),
    (8.0, -9.0),
    (20.0, 4.0),
    (24.0, 40.0),
    (18.0, 70.0),
    (6.0, 80.0),
    (-4.0, 74.0),
    (-8.0, 40.0),
];
const MAX_ANGLE: f32 = 0.55;

pub fn draw(p: &Painter, rect: Rect, d: &TriggerData) {
    p.rect_filled(rect, CornerRadius::same(10), PANEL_DARK);
    p.text(
        rect.min + vec2(10.0, 8.0),
        Align2::LEFT_TOP,
        "Gatilhos (perfil)",
        FontId::proportional(13.0),
        TEXT_DIM,
    );
    let half = Rect::from_min_size(rect.min, vec2(rect.width() / 2.0, rect.height()));
    one(p, half, "LT", d.lt, d.lt_raw, d.lt_max, d.lb, true);
    one(p, half.translate(vec2(rect.width() / 2.0, 0.0)), "RT", d.rt, d.rt_raw, d.rt_max, d.rb, false);
}

fn blade(pivot: Pos2, k: f32, ang: f32, mirror: bool) -> Vec<Pos2> {
    let (sn, cs) = ang.sin_cos();
    let mut pts: Vec<Pos2> = BLADE
        .iter()
        .map(|&(x, y)| {
            let x = if mirror { -x } else { x };
            pivot + vec2((x * cs - y * sn) * k, (x * sn + y * cs) * k)
        })
        .collect();
    if mirror {
        pts.reverse();
    }
    pts
}

#[allow(clippy::too_many_arguments)]
fn one(p: &Painter, r: Rect, name: &str, v: f32, raw: u8, max: u8, bumper: f32, mirror: bool) {
    let top = r.min.y + 34.0;
    let bottom = r.max.y - 26.0;
    let k = ((bottom - top) / 100.0).min(r.width() / 120.0).max(0.2);

    let pivot = pos2(r.min.x + r.width() * 0.40, top + 14.0 * k);
    // Carcaça + bumper.
    let bump = Rect::from_center_size(pivot + vec2(0.0, -16.0 * k), vec2(60.0 * k, 8.0 * k));
    p.rect_filled(bump, CornerRadius::same((3.0 * k) as u8), lerp(IDLE, ACCENT, bumper));
    let shell = Rect::from_center_size(pivot + vec2(0.0, -4.0 * k), vec2(76.0 * k, 18.0 * k));
    p.rect_filled(shell, CornerRadius::same((8.0 * k) as u8), BODY);

    // Posição de repouso (fantasma) e lâmina atual.
    let dir = if mirror { -1.0 } else { 1.0 };
    p.add(Shape::closed_line(blade(pivot, k, 0.0, mirror), Stroke::new(1.0, alpha(TEXT_DIM, 0.25))));
    p.add(Shape::convex_polygon(
        blade(pivot, k, v * MAX_ANGLE * dir, mirror),
        lerp(IDLE, ACCENT, v),
        Stroke::new(1.0, alpha(Color32::WHITE, 0.15)),
    ));
    p.circle_filled(pivot, 4.0 * k, WELL);
    p.circle_stroke(pivot, 4.0 * k, Stroke::new(1.0, BODY_EDGE));

    // Barra 0..255 com marca do máximo atingido.
    let bar = Rect::from_min_max(pos2(r.max.x - 38.0, top), pos2(r.max.x - 24.0, bottom));
    p.rect_filled(bar, CornerRadius::same(4), WELL);
    let fill = Rect::from_min_max(pos2(bar.min.x, bar.max.y - bar.height() * v), bar.max);
    p.rect_filled(fill, CornerRadius::same(4), lerp(IDLE, ACCENT, v));
    if max > 0 {
        let y = bar.max.y - bar.height() * max as f32 / 255.0;
        let col = if max >= 250 { GOOD } else { WARN };
        p.line_segment([pos2(bar.min.x - 4.0, y), pos2(bar.max.x + 4.0, y)], Stroke::new(2.0, col));
    }
    p.text(pos2(bar.center().x, top - 4.0), Align2::CENTER_BOTTOM, name, FontId::proportional(13.0), TEXT);
    p.text(
        pos2(r.center().x, r.max.y - 6.0),
        Align2::CENTER_BOTTOM,
        format!("{name} {raw:3}/255  {:5.1}%", raw as f32 / 2.55),
        FontId::monospace(12.0),
        TEXT,
    );
}
