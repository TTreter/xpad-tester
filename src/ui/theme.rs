use eframe::egui::Color32;

pub const PANEL_DARK: Color32 = Color32::from_rgb(26, 27, 32);
pub const CARD: Color32 = Color32::from_rgb(27, 28, 34);
pub const CARD_STROKE: Color32 = Color32::from_rgb(42, 44, 52);
pub const KEY_IDLE: Color32 = Color32::from_rgb(36, 38, 45);
pub const UNKNOWN: Color32 = Color32::from_rgb(120, 125, 136);
pub const BODY: Color32 = Color32::from_rgb(46, 49, 57);
pub const BODY_EDGE: Color32 = Color32::from_rgb(62, 66, 76);
pub const WELL: Color32 = Color32::from_rgb(22, 23, 28);
pub const IDLE: Color32 = Color32::from_rgb(70, 74, 85);
pub const GRID: Color32 = Color32::from_rgb(48, 51, 59);
pub const TEXT: Color32 = Color32::from_rgb(222, 224, 230);
pub const TEXT_DIM: Color32 = Color32::from_rgb(140, 145, 156);

pub const ACCENT: Color32 = Color32::from_rgb(72, 205, 125);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(30, 110, 65);
pub const GOOD: Color32 = Color32::from_rgb(90, 210, 120);
pub const WARN: Color32 = Color32::from_rgb(240, 185, 60);
pub const BAD: Color32 = Color32::from_rgb(235, 85, 80);
pub const TRAIL: Color32 = Color32::from_rgb(90, 170, 255);
pub const SETTLE: Color32 = Color32::from_rgb(255, 150, 60);

pub const COL_A: Color32 = Color32::from_rgb(70, 190, 90);
pub const COL_B: Color32 = Color32::from_rgb(225, 70, 70);
pub const COL_X: Color32 = Color32::from_rgb(60, 130, 235);
pub const COL_Y: Color32 = Color32::from_rgb(235, 190, 50);

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r(), t),
        mix(a.g(), b.g(), t),
        mix(a.b(), b.b(), t),
        mix(a.a(), b.a(), t),
    )
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}
