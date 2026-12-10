//! Widgets desenhados à mão para o painel lateral.

use std::f32::consts::PI;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use super::theme::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Good,
    Warn,
    Bad,
    Unknown,
}

impl Status {
    pub fn color(self) -> Color32 {
        match self {
            Status::Good => GOOD,
            Status::Warn => WARN,
            Status::Bad => BAD,
            Status::Unknown => UNKNOWN,
        }
    }
}

/// Bloco com fundo, borda arredondada e título.
pub fn card<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_STROKE))
        .corner_radius(10)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(11.0).strong().color(TEXT_DIM));
            ui.add_space(4.0);
            add(ui)
        })
        .inner;
    ui.add_space(8.0);
    r
}

/// Linha "rótulo .......... valor unidade", com o valor alinhado à direita.
pub fn row(ui: &mut Ui, label: &str, value: impl Into<String>, unit: &str) {
    row_colored(ui, label, value, unit, TEXT);
}

pub fn row_colored(ui: &mut Ui, label: &str, value: impl Into<String>, unit: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(TEXT_DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if !unit.is_empty() {
                ui.label(RichText::new(unit).color(TEXT_DIM).small());
            }
            ui.label(RichText::new(value.into()).monospace().color(color));
        });
    });
}

pub fn status_chip(ui: &mut Ui, st: Status, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.5, st.color());
        ui.label(RichText::new(label).strong().color(st.color()));
    });
}

/// Barra horizontal 0..1 com marcadores verticais opcionais.
pub fn bar(ui: &mut Ui, frac: f32, col: Color32, markers: &[(f32, Color32)], h: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + 4.0), Sense::hover());
    let rect = rect.shrink2(vec2(0.0, 2.0));
    let p = ui.painter();
    let rad = CornerRadius::same((h / 2.0) as u8);
    p.rect_filled(rect, rad, WELL);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let w = (rect.width() * f).max(h);
        p.rect_filled(Rect::from_min_size(rect.min, vec2(w, h)), rad, col);
    }
    for &(m, c) in markers {
        let x = rect.min.x + rect.width() * m.clamp(0.0, 1.0);
        p.line_segment([pos2(x, rect.min.y - 2.0), pos2(x, rect.max.y + 2.0)], Stroke::new(2.0, c));
    }
    rect
}

const GAUGE_MAX: f32 = 0.25;

/// Régua do drift: faixas verde/amarela/vermelha, marcador do valor e linha da zona morta sugerida.
pub fn drift_gauge(ui: &mut Ui, value: f32, deadzone: Option<f32>) {
    let h = 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + 34.0), Sense::hover());
    let p = ui.painter();
    let bar = Rect::from_min_size(rect.min + vec2(0.0, 16.0), vec2(rect.width(), h));
    let x = |v: f32| bar.min.x + bar.width() * (v / GAUGE_MAX).clamp(0.0, 1.0);
    for (a, b, c) in [(0.0, 0.06, GOOD), (0.06, 0.15, WARN), (0.15, GAUGE_MAX, BAD)] {
        let r = Rect::from_min_max(pos2(x(a), bar.min.y), pos2(x(b), bar.max.y));
        p.rect_filled(r, CornerRadius::ZERO, lerp(CARD, c, 0.35));
    }
    p.rect_stroke(bar, CornerRadius::same(3), Stroke::new(1.0, CARD_STROKE), StrokeKind::Outside);
    for (v, label, align) in [
        (0.0, "0%", Align2::LEFT_TOP),
        (0.06, "6%", Align2::CENTER_TOP),
        (0.15, "15%", Align2::CENTER_TOP),
        (GAUGE_MAX, "25%+", Align2::RIGHT_TOP),
    ] {
        p.text(pos2(x(v), bar.max.y + 3.0), align, label, FontId::proportional(10.0), TEXT_DIM);
    }
    if let Some(dz) = deadzone {
        let xd = x(dz);
        let mut y = bar.min.y - 4.0;
        while y < bar.max.y + 4.0 {
            p.line_segment([pos2(xd, y), pos2(xd, (y + 3.0).min(bar.max.y + 4.0))], Stroke::new(1.5, TEXT));
            y += 5.0;
        }
        p.text(pos2(xd, bar.max.y + 15.0), Align2::CENTER_TOP, "zona morta", FontId::proportional(9.0), TEXT_DIM);
    }
    let xv = x(value);
    let col = if value <= 0.06 { GOOD } else if value <= 0.15 { WARN } else { BAD };
    p.line_segment([pos2(xv, bar.min.y), pos2(xv, bar.max.y)], Stroke::new(2.5, Color32::WHITE));
    p.add(Shape::convex_polygon(
        vec![pos2(xv - 5.0, bar.min.y - 7.0), pos2(xv + 5.0, bar.min.y - 7.0), pos2(xv, bar.min.y - 1.0)],
        col,
        Stroke::NONE,
    ));
    let align = if xv < rect.min.x + 30.0 {
        Align2::LEFT_BOTTOM
    } else if xv > rect.max.x - 30.0 {
        Align2::RIGHT_BOTTOM
    } else {
        Align2::CENTER_BOTTOM
    };
    p.text(pos2(xv, bar.min.y - 7.0), align, format!("{:.1}%", value * 100.0), FontId::monospace(11.0), col);
}

/// Bússola com ponteiro na direção do analógico (comprimento proporcional à magnitude).
pub fn compass(ui: &mut Ui, x: f32, y: f32, size: f32, deadzone: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size / 2.0 - 2.0;
    p.circle_filled(c, r, WELL);
    p.circle_stroke(c, r, Stroke::new(1.0, GRID));
    p.circle_stroke(c, r * deadzone, Stroke::new(1.0, alpha(WARN, 0.35)));
    for k in 0..8 {
        let a = k as f32 * PI / 4.0;
        let d = vec2(a.cos(), -a.sin());
        let l = if k % 2 == 0 { 6.0 } else { 3.0 };
        p.line_segment([c + d * (r - l), c + d * r], Stroke::new(1.0, TEXT_DIM));
    }
    let mag = (x * x + y * y).sqrt();
    if mag < 0.005 {
        p.circle_filled(c, 3.0, ACCENT);
        return;
    }
    let dir = vec2(x, -y) / mag;
    let col = if mag < deadzone { TRAIL } else { ACCENT };
    // Direção (linha até a borda) + ponteiro com comprimento mínimo legível.
    p.line_segment([c, c + dir * r], Stroke::new(1.0, alpha(col, 0.35)));
    let tip = c + dir * r * mag.clamp(0.45, 1.0);
    let side = vec2(-dir.y, dir.x) * 4.0;
    p.add(Shape::convex_polygon(vec![tip, c + side, c - side], col, Stroke::NONE));
    p.circle_filled(c + dir * r * mag.min(1.0), 3.0, Color32::WHITE);
    p.circle_filled(c, 2.5, GRID);
}

/// Bateria segmentada (10 blocos).
pub fn battery(ui: &mut Ui, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(84.0, 12.0), Sense::hover());
    let p = ui.painter();
    let n = 10;
    let filled = (frac.clamp(0.0, 1.0) * n as f32).round() as usize;
    let col = if frac > 0.3 { GOOD } else if frac > 0.15 { WARN } else { BAD };
    let w = (rect.width() - 6.0) / n as f32;
    for i in 0..n {
        let r = Rect::from_min_size(pos2(rect.min.x + i as f32 * w, rect.min.y), vec2(w - 2.0, rect.height()));
        p.rect_filled(r, CornerRadius::same(2), if i < filled { col } else { WELL });
    }
    let tip = Rect::from_min_size(pos2(rect.max.x - 4.0, rect.min.y + 3.0), vec2(3.0, rect.height() - 6.0));
    p.rect_filled(tip, CornerRadius::same(1), GRID);
}

pub struct KeyState {
    pub pressed: f32,
    pub tested: bool,
    pub chatter: bool,
    pub disabled: bool,
}

/// Tecla da grade de botões.
pub fn key(ui: &mut Ui, size: Vec2, label: &str, sub: &str, st: KeyState) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let (fill, stroke, text) = if st.disabled {
        (CARD, CARD_STROKE, alpha(TEXT_DIM, 0.5))
    } else if st.chatter {
        (lerp(CARD, BAD, 0.22), BAD, TEXT)
    } else if st.tested {
        (lerp(CARD, GOOD, 0.14), lerp(CARD, GOOD, 0.7), TEXT)
    } else {
        (KEY_IDLE, CARD_STROKE, TEXT_DIM)
    };
    let fill = lerp(fill, ACCENT, st.pressed);
    let rad = CornerRadius::same(7);
    if st.pressed > 0.01 {
        p.rect_filled(rect.expand(3.0), CornerRadius::same(9), alpha(ACCENT, 0.3 * st.pressed));
    }
    p.rect_filled(rect.translate(vec2(0.0, 2.0)), rad, alpha(Color32::BLACK, 0.5));
    p.rect_filled(rect, rad, fill);
    p.rect_stroke(rect, rad, Stroke::new(1.0, lerp(stroke, Color32::WHITE, st.pressed)), StrokeKind::Inside);
    p.text(
        rect.center() - vec2(0.0, 7.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        lerp(text, Color32::WHITE, st.pressed),
    );
    p.text(
        rect.center() + vec2(0.0, 10.0),
        Align2::CENTER_CENTER,
        sub,
        FontId::monospace(10.0),
        lerp(TEXT_DIM, Color32::WHITE, st.pressed),
    );
    resp
}

pub fn legend_dot(ui: &mut Ui, col: Color32, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(2), col);
        ui.label(RichText::new(label).small().color(TEXT_DIM));
    });
}

/// Ícone de motor que treme conforme a intensidade.
pub fn motor_icon(ui: &mut Ui, v: f32, t: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(26.0, 22.0), Sense::hover());
    let p = ui.painter();
    let t = t as f32;
    let jitter = vec2((t * 71.0).sin(), (t * 53.0).cos()) * v * 2.5;
    let c = rect.center() + jitter;
    if v > 0.01 {
        p.circle_stroke(c, 9.5, Stroke::new(1.5, alpha(ACCENT, 0.25 + 0.5 * v)));
    }
    p.circle_filled(c, 7.0, lerp(IDLE, ACCENT, v));
    p.circle_filled(c + vec2(2.0, -2.0), 2.0, alpha(Color32::BLACK, 0.4));
}
