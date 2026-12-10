//! Desenho vetorial do controle no formato Xbox One (vista frontal), com destaque animado.
//!
//! O contorno é feito de curvas de Bézier (metade direita espelhada), triangulado uma única vez
//! por "ear clipping" e pintado como malha com degradê por vértice.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use eframe::egui::{
    epaint::Mesh, pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape,
    Stroke, Vec2,
};

use super::theme::*;
use crate::analysis::bit_index;
use crate::input::*;

pub struct ControllerView<'a> {
    pub connected: bool,
    /// Nível de destaque (0..1) por bit de botão.
    pub hl: &'a [f32; 16],
    /// Posições suavizadas (normalizadas, Y para cima).
    pub left: Vec2,
    pub right: Vec2,
    pub lt: f32,
    pub rt: f32,
    pub has_guide: bool,
}

// Área útil do desenho em coordenadas do "canvas" (x 0..600, y 55..390).
const W: f32 = 600.0;
const Y0: f32 = 55.0;
const H: f32 = 335.0;

const BODY_TOP: Color32 = Color32::from_rgb(64, 67, 77);
const BODY_BOTTOM: Color32 = Color32::from_rgb(30, 32, 38);
const BODY_SIDE: Color32 = Color32::from_rgb(24, 25, 30);
const PLATE: Color32 = Color32::from_rgb(72, 76, 88);
const RECESS: Color32 = Color32::from_rgb(18, 19, 23);

struct Tf {
    o: Pos2,
    s: f32,
}

impl Tf {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.o.x + x * self.s, self.o.y + (y - Y0) * self.s)
    }
    fn pp(&self, p: Pos2) -> Pos2 {
        self.p(p.x, p.y)
    }
    fn l(&self, v: f32) -> f32 {
        v * self.s
    }
}

fn cr(v: f32) -> CornerRadius {
    CornerRadius::same(v.clamp(0.0, 255.0) as u8)
}

// ---------------- Geometria (calculada uma vez) ----------------

type Seg = [(f32, f32); 4];

/// Metade direita do contorno, em sentido horário, do topo central à base central.
const RIGHT_SEGS: [Seg; 7] = [
    [(300.0, 90.0), (350.0, 89.0), (390.0, 86.0), (420.0, 88.0)],
    [(420.0, 88.0), (455.0, 90.0), (485.0, 104.0), (500.0, 128.0)],
    [(500.0, 128.0), (522.0, 165.0), (540.0, 215.0), (546.0, 262.0)],
    [(546.0, 262.0), (553.0, 320.0), (537.0, 374.0), (501.0, 377.0)],
    [(501.0, 377.0), (472.0, 379.0), (456.0, 358.0), (445.0, 335.0)],
    [(445.0, 335.0), (430.0, 312.0), (410.0, 300.0), (385.0, 298.0)],
    [(385.0, 298.0), (355.0, 296.0), (325.0, 292.0), (300.0, 292.0)],
];
const SEG_STEPS: usize = 14;

struct Band {
    inner: Vec<Pos2>,
    outer: Vec<Pos2>,
    label: Pos2,
}

struct Geo {
    outline: Vec<Pos2>,
    tris: Vec<u32>,
    plate: Vec<Pos2>,
    plate_tris: Vec<u32>,
    bumper: Band,
    trigger: Band,
}

fn cubic(s: &Seg, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let (a, b, c, d) = (s[0], s[1], s[2], s[3]);
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    pos2(
        w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0,
        w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1,
    )
}

fn mirror(p: Pos2) -> Pos2 {
    pos2(W - p.x, p.y)
}

fn signed_area(p: &[Pos2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].x * p[(i + 1) % n].y - p[(i + 1) % n].x * p[i].y).sum::<f32>() / 2.0
}

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn in_tri(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Triangulação por ear clipping de um polígono simples.
fn triangulate(pts: &[Pos2]) -> Vec<u32> {
    let orient = signed_area(pts).signum();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let mut out = Vec::new();
    while idx.len() > 3 {
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
            let cr = cross(pa, pb, pc);
            if cr.abs() < 1e-6 || cr.signum() != orient {
                continue;
            }
            if idx
                .iter()
                .any(|&j| j != a && j != b && j != c && in_tri(pts[j], pa, pb, pc))
            {
                continue;
            }
            out.extend([a as u32, b as u32, c as u32]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        out.extend(idx.iter().map(|&i| i as u32));
    }
    out
}

/// Faixa que acompanha a borda superior (bumper/gatilho), com pontas afinadas.
fn band(top: &[Pos2], keep: impl Fn(Pos2) -> bool, a: f32, b: f32, label_at: f32) -> Band {
    let idx: Vec<usize> = (0..top.len()).filter(|&i| keep(top[i])).collect();
    let n = idx.len().max(2);
    let (mut inner, mut outer) = (Vec::new(), Vec::new());
    let mut label = pos2(0.0, 0.0);
    for (j, &i) in idx.iter().enumerate() {
        let prev = top[i.saturating_sub(1)];
        let next = top[(i + 1).min(top.len() - 1)];
        let t = (next - prev).normalized();
        let nrm = vec2(t.y, -t.x);
        let u = j as f32 / (n - 1) as f32;
        let taper = (u * PI).sin().max(0.0).powf(0.35);
        inner.push(top[i] + nrm * a);
        outer.push(top[i] + nrm * (a + (b - a) * taper));
        if j == (idx.len() as f32 * label_at) as usize {
            label = top[i] + nrm * ((a.max(0.0) + b) / 2.0);
        }
    }
    Band { inner, outer, label }
}

fn build_geo() -> Geo {
    let mut right = Vec::new();
    for (k, s) in RIGHT_SEGS.iter().enumerate() {
        let start = if k == 0 { 0 } else { 1 };
        for i in start..=SEG_STEPS {
            right.push(cubic(s, i as f32 / SEG_STEPS as f32));
        }
    }
    let m = right.len();
    let mut outline = right.clone();
    outline.extend(right[1..m - 1].iter().rev().map(|&p| mirror(p)));
    let tris = triangulate(&outline);

    // Borda superior + ombro + início da lateral (três primeiros segmentos).
    let top = &right[..=SEG_STEPS * 3];
    let bumper = band(top, |p| p.x >= 342.0 && p.y <= 172.0, -4.0, 16.0, 0.62);
    let trigger = band(top, |p| p.x >= 382.0 && p.y <= 128.0, 8.0, 36.0, 0.4);

    // Placa brilhante ao redor do botão Guide.
    let mut plate: Vec<Pos2> = Vec::new();
    let top_c: Vec<Pos2> = right[..SEG_STEPS]
        .iter()
        .filter(|p| p.x <= 352.0)
        .map(|p| *p + vec2(0.0, 2.5))
        .collect();
    plate.extend(top_c.iter().rev().skip(1).map(|&p| mirror(p)));
    plate.extend(top_c.iter().copied());
    let (cx, cy, rx, ry) = (300.0, 98.0, 52.0, 46.0);
    for i in 1..20 {
        let a = i as f32 / 20.0 * PI;
        plate.push(pos2(cx + rx * a.cos(), cy + ry * a.sin()));
    }
    let plate_tris = triangulate(&plate);

    Geo { outline, tris, plate, plate_tris, bumper, trigger }
}

fn geo() -> &'static Geo {
    static G: OnceLock<Geo> = OnceLock::new();
    G.get_or_init(build_geo)
}

// ---------------- Pintura ----------------

fn fill(p: &Painter, tf: &Tf, pts: &[Pos2], tris: &[u32], off: Vec2, color: impl Fn(Pos2) -> Color32) {
    let mut m = Mesh::default();
    for &q in pts {
        m.colored_vertex(tf.pp(q) + off, color(q));
    }
    m.indices.extend_from_slice(tris);
    p.add(Shape::mesh(m));
}

fn strip(p: &Painter, tf: &Tf, b: &Band, flip: bool, c_in: Color32, c_out: Color32) {
    let mut m = Mesh::default();
    let f = |q: Pos2| tf.pp(if flip { mirror(q) } else { q });
    for (i, o) in b.inner.iter().zip(&b.outer) {
        m.colored_vertex(f(*i), c_in);
        m.colored_vertex(f(*o), c_out);
    }
    for k in 0..b.inner.len().saturating_sub(1) as u32 {
        let v = k * 2;
        m.add_triangle(v, v + 1, v + 2);
        m.add_triangle(v + 1, v + 3, v + 2);
    }
    p.add(Shape::mesh(m));
    let mut edge: Vec<Pos2> = b.outer.iter().map(|q| f(*q)).collect();
    edge.dedup();
    p.add(Shape::line(edge, Stroke::new(tf.l(1.2), alpha(Color32::WHITE, 0.10))));
}

fn shoulder(p: &Painter, tf: &Tf, b: &Band, flip: bool, h: f32, label: &str, dark: bool) {
    let base_in = if dark { Color32::from_rgb(28, 29, 35) } else { Color32::from_rgb(44, 46, 54) };
    let base_out = if dark { Color32::from_rgb(60, 63, 72) } else { Color32::from_rgb(96, 100, 114) };
    strip(p, tf, b, flip, lerp(base_in, ACCENT_DARK, h), lerp(base_out, ACCENT, h));
    let pos = if flip { mirror(b.label) } else { b.label };
    p.text(
        tf.pp(pos),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(tf.l(9.5)),
        lerp(alpha(TEXT_DIM, 0.8), Color32::WHITE, h),
    );
}

fn body_color(q: Pos2) -> Color32 {
    let t = ((q.y - 88.0) / 290.0).clamp(0.0, 1.0);
    let c = lerp(BODY_TOP, BODY_BOTTOM, t.powf(0.8));
    let side = ((q.x - 300.0).abs() / 250.0).clamp(0.0, 1.0);
    lerp(c, BODY_SIDE, side.powi(3) * 0.6)
}

fn stick(p: &Painter, tf: &Tf, c: (f32, f32), pos: Vec2, h: f32) {
    let cc = tf.p(c.0, c.1);
    p.circle_filled(cc, tf.l(42.0), RECESS);
    p.circle_stroke(cc, tf.l(42.0), Stroke::new(tf.l(1.5), alpha(Color32::WHITE, 0.10)));
    p.circle_stroke(cc, tf.l(39.0), Stroke::new(tf.l(3.0), alpha(Color32::BLACK, 0.35)));
    let mut v = vec2(pos.x, -pos.y);
    if v.length() > 1.0 {
        v = v.normalized();
    }
    let cap = cc + v * tf.l(14.0);
    if h > 0.01 {
        p.circle_filled(cap, tf.l(34.0), alpha(ACCENT, 0.35 * h));
    }
    p.circle_filled(cap + vec2(tf.l(1.0), tf.l(4.0)), tf.l(27.0), alpha(Color32::BLACK, 0.6));
    p.circle_filled(cap, tf.l(27.0), lerp(Color32::from_rgb(52, 55, 64), ACCENT, h));
    // Textura de borracha na borda.
    let tick = Stroke::new(tf.l(1.2), alpha(Color32::BLACK, 0.45));
    for i in 0..32 {
        let a = i as f32 / 32.0 * TAU;
        let d = vec2(a.cos(), a.sin());
        p.line_segment([cap + d * tf.l(22.5), cap + d * tf.l(26.5)], tick);
    }
    // Centro côncavo.
    p.circle_filled(cap, tf.l(20.0), lerp(Color32::from_rgb(34, 36, 42), ACCENT_DARK, h));
    p.circle_filled(cap + vec2(tf.l(3.0), tf.l(4.0)), tf.l(14.0), alpha(Color32::WHITE, 0.035));
    p.circle_stroke(cap, tf.l(20.0), Stroke::new(tf.l(1.0), alpha(Color32::BLACK, 0.5)));
    p.circle_stroke(cap, tf.l(27.0), Stroke::new(tf.l(1.0), alpha(Color32::WHITE, 0.12)));
}

fn face(p: &Painter, tf: &Tf, c: (f32, f32), label: &str, col: Color32, h: f32) {
    let cc = tf.p(c.0, c.1);
    let r = tf.l(15.5);
    if h > 0.01 {
        p.circle_filled(cc, r * 1.6, alpha(col, 0.38 * h));
    }
    p.circle_filled(cc + vec2(0.0, tf.l(2.5)), r, alpha(Color32::BLACK, 0.7));
    p.circle_filled(cc, r, lerp(Color32::from_rgb(24, 25, 30), col, h));
    // Brilho do botão "translúcido".
    p.circle_filled(cc - vec2(0.0, r * 0.38), r * 0.55, alpha(Color32::WHITE, 0.07 * (1.0 - h)));
    p.circle_stroke(cc, r, Stroke::new(tf.l(1.0), alpha(col, 0.45 + 0.4 * h)));
    p.text(
        cc + vec2(0.0, tf.l(0.5)),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(tf.l(15.0)),
        lerp(col, Color32::WHITE, h),
    );
}

fn small(p: &Painter, tf: &Tf, c: (f32, f32), h: f32, label: &str, menu: bool) {
    let cc = tf.p(c.0, c.1);
    let r = tf.l(9.0);
    if h > 0.01 {
        p.circle_filled(cc, r * 1.8, alpha(ACCENT, 0.38 * h));
    }
    p.circle_filled(cc + vec2(0.0, tf.l(1.5)), r, alpha(Color32::BLACK, 0.7));
    p.circle_filled(cc, r, lerp(Color32::from_rgb(26, 27, 32), ACCENT, h));
    p.circle_stroke(cc, r, Stroke::new(tf.l(1.0), alpha(Color32::WHITE, 0.10)));
    let ic = Stroke::new(tf.l(1.0), lerp(TEXT_DIM, Color32::WHITE, h));
    if menu {
        for dy in [-2.5, 0.0, 2.5] {
            p.line_segment([cc + vec2(-tf.l(3.5), tf.l(dy)), cc + vec2(tf.l(3.5), tf.l(dy))], ic);
        }
    } else {
        let a = Rect::from_center_size(cc + vec2(-tf.l(1.2), -tf.l(1.2)), vec2(tf.l(5.0), tf.l(4.0)));
        let b = a.translate(vec2(tf.l(2.4), tf.l(2.4)));
        p.rect_stroke(a, cr(0.0), ic, eframe::egui::StrokeKind::Middle);
        p.rect_stroke(b, cr(0.0), ic, eframe::egui::StrokeKind::Middle);
    }
    p.text(
        cc + vec2(0.0, r + tf.l(8.0)),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(tf.l(8.0)),
        alpha(TEXT_DIM, 0.8),
    );
}

fn guide(p: &Painter, tf: &Tf, c: (f32, f32), h: f32, enabled: bool) {
    let cc = tf.p(c.0, c.1);
    let r = tf.l(17.0);
    // Luz de fundo branca, como o botão real.
    let glow = if enabled { 0.18 + 0.6 * h } else { 0.05 };
    p.circle_filled(cc, r * 1.45, alpha(Color32::WHITE, glow * 0.35));
    p.circle_filled(cc + vec2(0.0, tf.l(2.0)), r, alpha(Color32::BLACK, 0.6));
    p.circle_filled(cc, r, lerp(Color32::from_rgb(28, 29, 34), Color32::from_rgb(235, 240, 245), h * 0.85));
    p.circle_stroke(cc, r, Stroke::new(tf.l(1.5), alpha(Color32::WHITE, 0.15 + 0.6 * h)));
    p.circle_stroke(cc, r * 0.55, Stroke::new(tf.l(2.0), lerp(alpha(Color32::WHITE, glow + 0.2), ACCENT, h)));
    p.circle_filled(cc - vec2(0.0, r * 0.4), r * 0.5, alpha(Color32::WHITE, 0.05));
}

fn dpad(p: &Painter, tf: &Tf, c: (f32, f32), hl: [f32; 4]) {
    let cc = tf.p(c.0, c.1);
    p.circle_filled(cc, tf.l(37.0), RECESS);
    p.circle_stroke(cc, tf.l(37.0), Stroke::new(tf.l(1.5), alpha(Color32::WHITE, 0.08)));
    let w = tf.l(18.0);
    let l = tf.l(21.0);
    let hw = w / 2.0;
    let arms = [
        Rect::from_min_max(cc + vec2(-hw, -hw - l), cc + vec2(hw, hw)),
        Rect::from_min_max(cc + vec2(-hw, -hw), cc + vec2(hw, hw + l)),
        Rect::from_min_max(cc + vec2(-hw - l, -hw), cc + vec2(hw, hw)),
        Rect::from_min_max(cc + vec2(-hw, -hw), cc + vec2(hw + l, hw)),
    ];
    for (r, h) in arms.iter().zip(hl) {
        if h > 0.01 {
            p.rect_filled(r.expand(tf.l(4.0)), cr(tf.l(6.0)), alpha(ACCENT, 0.35 * h));
        }
    }
    let base = Color32::from_rgb(44, 47, 55);
    for r in &arms {
        p.rect_filled(r.translate(vec2(0.0, tf.l(3.0))), cr(tf.l(4.0)), alpha(Color32::BLACK, 0.7));
    }
    for r in &arms {
        p.rect_filled(*r, cr(tf.l(4.0)), base);
    }
    for (r, h) in arms.iter().zip(hl) {
        if h > 0.01 {
            p.rect_filled(*r, cr(tf.l(4.0)), alpha(ACCENT, h));
        }
    }
    // Setas e centro côncavo.
    let tri = |dir: Vec2, h: f32| {
        let tip = cc + dir * tf.l(25.0);
        let back = cc + dir * tf.l(19.0);
        let side = vec2(-dir.y, dir.x) * tf.l(3.5);
        p.add(Shape::convex_polygon(
            vec![tip, back + side, back - side],
            lerp(alpha(Color32::WHITE, 0.25), Color32::WHITE, h),
            Stroke::NONE,
        ));
    };
    tri(vec2(0.0, -1.0), hl[0]);
    tri(vec2(0.0, 1.0), hl[1]);
    tri(vec2(-1.0, 0.0), hl[2]);
    tri(vec2(1.0, 0.0), hl[3]);
    p.circle_filled(cc, tf.l(6.0), alpha(Color32::BLACK, 0.25));
}

pub fn draw(p: &Painter, rect: Rect, v: &ControllerView) {
    let g = geo();
    let s = (rect.width() / W).min(rect.height() / H);
    let size = vec2(W * s, H * s);
    let tf = Tf { o: rect.center() - size / 2.0, s };
    let hl = |mask: u16| v.hl[bit_index(mask)];

    // Ordem de pintura (de trás para frente): gatilhos, sombra, bumpers, corpo, detalhes.
    shoulder(p, &tf, &g.trigger, true, v.lt, "LT", true);
    shoulder(p, &tf, &g.trigger, false, v.rt, "RT", true);
    fill(p, &tf, &g.outline, &g.tris, vec2(tf.l(4.0), tf.l(14.0)), |_| alpha(Color32::BLACK, 0.25));
    fill(p, &tf, &g.outline, &g.tris, vec2(tf.l(2.0), tf.l(7.0)), |_| alpha(Color32::BLACK, 0.45));
    shoulder(p, &tf, &g.bumper, true, hl(BTN_LB), "LB", false);
    shoulder(p, &tf, &g.bumper, false, hl(BTN_RB), "RB", false);
    fill(p, &tf, &g.outline, &g.tris, Vec2::ZERO, body_color);
    let edge: Vec<Pos2> = g.outline.iter().map(|q| tf.pp(*q)).collect();
    p.add(Shape::closed_line(edge, Stroke::new(tf.l(1.3), alpha(Color32::WHITE, 0.09))));

    // Placa superior brilhante.
    fill(p, &tf, &g.plate, &g.plate_tris, Vec2::ZERO, |q| {
        let t = ((q.y - 90.0) / 50.0).clamp(0.0, 1.0);
        lerp(PLATE, BODY_TOP, t)
    });
    let arc: Vec<Pos2> = (1..20)
        .map(|i| {
            let a = i as f32 / 20.0 * PI;
            tf.p(300.0 + 52.0 * a.cos(), 98.0 + 46.0 * a.sin())
        })
        .collect();
    p.add(Shape::line(arc, Stroke::new(tf.l(1.0), alpha(Color32::BLACK, 0.35))));

    stick(p, &tf, (205.0, 168.0), v.left, hl(BTN_LS));
    stick(p, &tf, (365.0, 247.0), v.right, hl(BTN_RS));
    dpad(
        p,
        &tf,
        (235.0, 247.0),
        [hl(BTN_DPAD_UP), hl(BTN_DPAD_DOWN), hl(BTN_DPAD_LEFT), hl(BTN_DPAD_RIGHT)],
    );

    // ABXY em losango, espelhando a posição do analógico esquerdo.
    face(p, &tf, (397.0, 197.0), "A", COL_A, hl(BTN_A));
    face(p, &tf, (429.0, 166.0), "B", COL_B, hl(BTN_B));
    face(p, &tf, (365.0, 166.0), "X", COL_X, hl(BTN_X));
    face(p, &tf, (397.0, 135.0), "Y", COL_Y, hl(BTN_Y));

    small(p, &tf, (268.0, 172.0), hl(BTN_VIEW), "View", false);
    small(p, &tf, (332.0, 172.0), hl(BTN_MENU), "Menu", true);
    guide(p, &tf, (300.0, 114.0), hl(BTN_GUIDE), v.has_guide);

    // Porta de expansão na base.
    p.rect_filled(
        Rect::from_center_size(tf.p(300.0, 284.0), vec2(tf.l(30.0), tf.l(5.0))),
        cr(tf.l(2.0)),
        RECESS,
    );

    if !v.connected {
        let msg = "Nenhum controle neste slot - conecte por USB, Bluetooth ou adaptador";
        let pos = rect.center();
        let bg = Rect::from_center_size(pos, vec2(rect.width().min(560.0), 34.0));
        p.rect_filled(bg, cr(8.0), alpha(Color32::BLACK, 0.75));
        p.text(pos, Align2::CENTER_CENTER, msg, FontId::proportional(15.0), WARN);
    }
}
