//! Leitura do controle.
//!
//! Uma thread dedicada ([`poller`]) consulta o XInput em ~1 kHz e grava tudo num
//! estado compartilhado ([`Shared`]), que a interface copia uma vez por frame.
//! Assim nenhuma mudança se perde entre um frame e outro, e a interface nunca
//! bloqueia esperando o driver.
//!
//! - [`xinput`]: botões, eixos, botão Guide e os 2 motores principais.
//! - [`wgi`]: Windows.Gaming.Input, para nome, VID/PID, bateria em % e os 4 motores.

mod poller;
pub mod wgi;
pub mod xinput;

use std::collections::VecDeque;
use std::time::Instant;

use crate::analysis::Stats;

pub use poller::spawn;

// Máscaras de bits dos botões no formato do XInput (XINPUT_GAMEPAD_*).
// 0x0400 (Guide) só é preenchido pela função não documentada XInputGetStateEx.
pub const BTN_DPAD_UP: u16 = 0x0001;
pub const BTN_DPAD_DOWN: u16 = 0x0002;
pub const BTN_DPAD_LEFT: u16 = 0x0004;
pub const BTN_DPAD_RIGHT: u16 = 0x0008;
pub const BTN_MENU: u16 = 0x0010;
pub const BTN_VIEW: u16 = 0x0020;
pub const BTN_LS: u16 = 0x0040;
pub const BTN_RS: u16 = 0x0080;
pub const BTN_LB: u16 = 0x0100;
pub const BTN_RB: u16 = 0x0200;
pub const BTN_GUIDE: u16 = 0x0400;
pub const BTN_A: u16 = 0x1000;
pub const BTN_B: u16 = 0x2000;
pub const BTN_X: u16 = 0x4000;
pub const BTN_Y: u16 = 0x8000;

/// Zonas mortas padrão recomendadas pela Microsoft para XInput (fração da borda).
pub const LEFT_DEADZONE: f32 = 7849.0 / 32767.0;
pub const RIGHT_DEADZONE: f32 = 8689.0 / 32767.0;

/// Quantos segundos de histórico são mantidos.
pub const HISTORY_SECS: f64 = 12.0;

/// Uma leitura completa do controle, com os valores brutos do XInput.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Segundos desde o início do app.
    pub t: f64,
    pub buttons: u16,
    /// Gatilhos, 0..255.
    pub lt: u8,
    pub rt: u8,
    /// Analógicos, -32768..32767 (Y positivo = para cima).
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

/// Converte um eixo bruto para -1.0..1.0.
pub fn norm(v: i16) -> f32 {
    if v < 0 { v as f32 / 32768.0 } else { v as f32 / 32767.0 }
}

/// Ângulo em graus (0° = direita, sentido anti-horário, 0..360).
pub fn angle_deg(x: f32, y: f32) -> f32 {
    let a = y.atan2(x).to_degrees();
    if a < 0.0 { a + 360.0 } else { a }
}

impl Sample {
    fn from_pad(t: f64, p: &xinput::XGamepad) -> Self {
        Self { t, buttons: p.buttons, lt: p.lt, rt: p.rt, lx: p.lx, ly: p.ly, rx: p.rx, ry: p.ry }
    }
    /// Analógico esquerdo normalizado (x, y).
    pub fn left(&self) -> (f32, f32) {
        (norm(self.lx), norm(self.ly))
    }
    /// Analógico direito normalizado (x, y).
    pub fn right(&self) -> (f32, f32) {
        (norm(self.rx), norm(self.ry))
    }
    pub fn ltf(&self) -> f32 {
        self.lt as f32 / 255.0
    }
    pub fn rtf(&self) -> f32 {
        self.rt as f32 / 255.0
    }
}

/// Situação de um dos 4 slots do XInput.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlotStatus {
    pub connected: bool,
    /// (tipo, nível) da bateria segundo o XInput.
    pub battery: Option<(u8, u8)>,
}

/// Estado compartilhado entre a thread de leitura e a interface.
///
/// Campos escritos pela interface: `selected`, `vibration`, `reset_stats`, `quit`.
/// Todo o resto é escrito pela thread de leitura.
pub struct Shared {
    pub start: Instant,
    pub xinput_dll: Option<&'static str>,
    pub xinput_failed: bool,
    pub has_guide: bool,
    pub slots: [SlotStatus; 4],
    /// Slot XInput selecionado (0..3).
    pub selected: usize,
    pub current: Option<Sample>,
    /// Amostras gravadas a cada mudança de estado (últimos [`HISTORY_SECS`]).
    pub history: VecDeque<Sample>,
    pub updates_per_sec: f32,
    pub poll_hz: f32,
    pub wgi: Option<wgi::WgiInfo>,
    pub wgi_count: usize,
    /// Vibração desejada: grave, agudo, gatilho LT, gatilho RT (0..1).
    pub vibration: [f32; 4],
    /// Os motores dos gatilhos só existem via Windows.Gaming.Input.
    pub vib_trigger_supported: bool,
    pub stats: Stats,
    pub reset_stats: bool,
    pub quit: bool,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            xinput_dll: None,
            xinput_failed: false,
            has_guide: false,
            slots: [SlotStatus::default(); 4],
            selected: 0,
            current: None,
            history: VecDeque::with_capacity(16_000),
            updates_per_sec: 0.0,
            poll_hz: 0.0,
            wgi: None,
            wgi_count: 0,
            vibration: [0.0; 4],
            vib_trigger_supported: false,
            stats: Stats::default(),
            reset_stats: false,
            quit: false,
        }
    }
}
