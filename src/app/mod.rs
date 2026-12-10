//! A aplicação egui: estado da interface e o laço de cada frame.
//!
//! - [`central`]: desenho do controle, radares, gatilhos e osciloscópio.
//! - [`side_panel`]: painel lateral com o card de saúde e as abas.
//! - [`health`]: resumo da saúde do controle, bateria e conexão.
//! - [`vibration`]: sequências automáticas de teste dos motores.

mod central;
mod health;
mod side_panel;
mod vibration;

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use eframe::egui::{self, vec2, Color32, Vec2};

use crate::analysis::{self, DriftResult, Stats};
use crate::input::{self, wgi::WgiInfo, Sample, Shared, SlotStatus};

pub use health::{battery_text, connection_text};
use vibration::Preset;

/// Cópia do estado compartilhado, tirada uma vez por frame (o lock fica preso
/// só durante a cópia, nunca durante o desenho).
pub struct Snap {
    /// Segundos desde o início do app.
    pub now: f64,
    pub current: Option<Sample>,
    /// Histórico da janela do osciloscópio (+ a amostra anterior a ela).
    pub history: Vec<Sample>,
    pub slots: [SlotStatus; 4],
    pub selected: usize,
    pub wgi: Option<WgiInfo>,
    pub wgi_count: usize,
    pub stats: Stats,
    /// Mudanças de estado por segundo.
    pub ups: f32,
    /// Leituras por segundo da thread de leitura.
    pub poll_hz: f32,
    pub has_guide: bool,
    pub dll: Option<&'static str>,
    pub xinput_failed: bool,
    pub trig_vib: bool,
}

/// Fases do teste de drift.
enum DriftPhase {
    Idle,
    /// Contagem regressiva para o usuário soltar o controle (início em segundos).
    Prep(f64),
    /// Gravando (início em segundos).
    Rec(f64),
}

const PREP_S: f64 = 3.0;
const REC_S: f64 = 5.0;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Live,
    Diag,
    Buttons,
    Vib,
    Report,
}

pub struct XpadApp {
    shared: Arc<Mutex<Shared>>,
    poller: Option<JoinHandle<()>>,
    // Valores suavizados, usados só na animação (os números exibidos são sempre brutos).
    smooth_l: Vec2,
    smooth_r: Vec2,
    smooth_lt: f32,
    smooth_rt: f32,
    last_frame: Option<f64>,
    // Osciloscópio e radares.
    scope_show: [bool; 6],
    scope_secs: f32,
    radar_zoom: bool,
    // Vibração: valores dos sliders, valores efetivamente enviados e sequência ativa.
    vib: [f32; 4],
    vib_out: [f32; 4],
    preset: Option<(Preset, f64)>,
    preset_label: &'static str,
    drift_phase: DriftPhase,
    drift_result: Option<DriftResult>,
    tab: Tab,
    /// Mensagem da aba Relatório (copiado/salvo).
    status: String,
}

impl XpadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(18, 19, 23);
        visuals.window_fill = Color32::from_rgb(18, 19, 23);
        cc.egui_ctx.set_visuals(visuals);

        let shared = Arc::new(Mutex::new(Shared::new()));
        let poller = Some(input::spawn(shared.clone()));
        Self {
            shared,
            poller,
            smooth_l: Vec2::ZERO,
            smooth_r: Vec2::ZERO,
            smooth_lt: 0.0,
            smooth_rt: 0.0,
            last_frame: None,
            scope_show: [true; 6],
            scope_secs: 5.0,
            radar_zoom: false,
            vib: [0.0; 4],
            vib_out: [0.0; 4],
            preset: None,
            preset_label: "",
            drift_phase: DriftPhase::Idle,
            drift_result: None,
            tab: Tab::Live,
            status: String::new(),
        }
    }

    fn snapshot(&self) -> Snap {
        let s = self.shared.lock().unwrap();
        let now = s.start.elapsed().as_secs_f64();
        let from = now - self.scope_secs as f64 - 0.2;
        // Inclui a última amostra antes da janela, para o gráfico começar no valor certo.
        let i = s.history.partition_point(|x| x.t < from).saturating_sub(1);
        Snap {
            now,
            current: s.current,
            history: s.history.range(i..).copied().collect(),
            slots: s.slots,
            selected: s.selected,
            wgi: s.wgi.clone(),
            wgi_count: s.wgi_count,
            stats: s.stats.clone(),
            ups: s.updates_per_sec,
            poll_hz: s.poll_hz,
            has_guide: s.has_guide,
            dll: s.xinput_dll,
            xinput_failed: s.xinput_failed,
            trig_vib: s.vib_trigger_supported,
        }
    }

    /// Suavização exponencial (independente do FPS) para a animação do desenho.
    fn tick_smoothing(&mut self, snap: &Snap) {
        let dt = match self.last_frame {
            Some(t) => (snap.now - t).clamp(0.0, 0.1) as f32,
            None => 1.0,
        };
        self.last_frame = Some(snap.now);
        let k = 1.0 - (-dt * 28.0).exp();
        let (l, r, lt, rt) = match snap.current {
            Some(c) => (vec2(c.left().0, c.left().1), vec2(c.right().0, c.right().1), c.ltf(), c.rtf()),
            None => (Vec2::ZERO, Vec2::ZERO, 0.0, 0.0),
        };
        self.smooth_l += (l - self.smooth_l) * k;
        self.smooth_r += (r - self.smooth_r) * k;
        self.smooth_lt += (lt - self.smooth_lt) * k;
        self.smooth_rt += (rt - self.smooth_rt) * k;
    }

    /// Decide a vibração do frame (sequência ativa ou sliders) e repassa à thread de leitura.
    fn tick_vibration(&mut self, now: f64) {
        let mut v = self.vib;
        if let Some((p, t0)) = self.preset {
            match p.value(now - t0) {
                Some((pv, label)) => {
                    v = pv;
                    self.preset_label = label;
                }
                None => self.preset = None,
            }
        }
        self.vib_out = v;
        self.shared.lock().unwrap().vibration = v;
    }

    /// Avança as fases do teste de drift e calcula o resultado ao fim da gravação.
    fn tick_drift(&mut self, now: f64) {
        match self.drift_phase {
            DriftPhase::Prep(t0) if now - t0 >= PREP_S => self.drift_phase = DriftPhase::Rec(now),
            DriftPhase::Rec(t0) if now - t0 >= REC_S => {
                let s = self.shared.lock().unwrap();
                self.drift_result = analysis::compute_drift(&s.history, s.current, t0, now);
                drop(s);
                self.drift_phase = DriftPhase::Idle;
            }
            _ => {}
        }
    }
}

impl eframe::App for XpadApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Redesenha continuamente (limitado pelo vsync) para acompanhar o controle.
        ui.ctx().request_repaint();
        let snap = self.snapshot();
        self.tick_smoothing(&snap);
        self.tick_vibration(snap.now);
        self.tick_drift(snap.now);

        self.top_bar(ui, &snap);
        egui::Panel::right("info")
            .resizable(true)
            .default_size(410.0)
            .min_size(360.0)
            .show(ui, |ui| self.side_panel(ui, &snap));
        egui::CentralPanel::default().show(ui, |ui| self.central(ui, &snap));
    }
}

impl Drop for XpadApp {
    /// Ao fechar: para a vibração e espera a thread de leitura terminar.
    fn drop(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.quit = true;
            s.vibration = [0.0; 4];
        }
        if let Some(h) = self.poller.take() {
            let _ = h.join();
        }
    }
}
