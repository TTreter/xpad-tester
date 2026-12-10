//! Estatísticas contínuas, atualizadas a cada leitura (~600 Hz) pela thread de leitura.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::time::Instant;

use crate::input::*;

/// Número de faixas de ângulo usadas para medir o alcance máximo (5° cada).
pub const REACH_BINS: usize = 72;

/// Um novo clique menos de `CHATTER_MS` depois de soltar conta como "chatter"
/// (repique de contato). Nenhum dedo humano clica tão rápido; é sinal de contato gasto.
pub const CHATTER_MS: f32 = 25.0;

/// Quantos pontos de "retorno ao centro" são guardados por analógico.
const MAX_SETTLES: usize = 12;

/// Todos os botões digitais, com o nome exibido na interface e no relatório.
pub const BUTTONS: [(u16, &str); 15] = [
    (BTN_A, "A"),
    (BTN_B, "B"),
    (BTN_X, "X"),
    (BTN_Y, "Y"),
    (BTN_LB, "LB"),
    (BTN_RB, "RB"),
    (BTN_VIEW, "View"),
    (BTN_MENU, "Menu"),
    (BTN_GUIDE, "Guide (Xbox)"),
    (BTN_LS, "LS (clique)"),
    (BTN_RS, "RS (clique)"),
    (BTN_DPAD_UP, "D-pad cima"),
    (BTN_DPAD_DOWN, "D-pad baixo"),
    (BTN_DPAD_LEFT, "D-pad esquerda"),
    (BTN_DPAD_RIGHT, "D-pad direita"),
];

/// Posição do bit de um botão (0..15), usada para indexar arrays por botão.
pub fn bit_index(mask: u16) -> usize {
    mask.trailing_zeros() as usize
}

/// Contadores de um botão.
#[derive(Clone, Default, Debug)]
pub struct ButtonStat {
    pub presses: u32,
    pub chatter: u32,
    pub down_since: Option<Instant>,
    pub last_release: Option<Instant>,
    /// Quanto tempo o último clique ficou pressionado.
    pub last_hold_ms: f32,
}

/// Estatísticas de um analógico.
#[derive(Clone, Debug)]
pub struct StickStats {
    pub min: (f32, f32),
    pub max: (f32, f32),
    /// Maior magnitude alcançada em cada faixa de ângulo (para a circularidade).
    pub reach: [f32; REACH_BINS],
    /// Pontos onde o stick parou depois de ser solto da borda.
    pub settles: VecDeque<(f32, f32)>,
    /// O stick foi à borda e ainda não voltou a parar.
    armed: bool,
    /// Candidato a ponto de parada: (desde quando, x, y).
    cand: Option<(Instant, f32, f32)>,
}

impl Default for StickStats {
    fn default() -> Self {
        Self {
            min: (0.0, 0.0),
            max: (0.0, 0.0),
            reach: [0.0; REACH_BINS],
            settles: VecDeque::new(),
            armed: false,
            cand: None,
        }
    }
}

/// Faixa de ângulo (0..REACH_BINS) de uma posição.
pub fn bin(x: f32, y: f32) -> usize {
    let a = y.atan2(x);
    (((a + PI) / TAU) * REACH_BINS as f32) as usize % REACH_BINS
}

/// Ângulo (rad) do centro de uma faixa.
pub fn bin_angle(i: usize) -> f32 {
    (i as f32 + 0.5) / REACH_BINS as f32 * TAU - PI
}

impl StickStats {
    fn update(&mut self, (x, y): (f32, f32), now: Instant) {
        self.min.0 = self.min.0.min(x);
        self.min.1 = self.min.1.min(y);
        self.max.0 = self.max.0.max(x);
        self.max.1 = self.max.1.max(y);

        let mag = (x * x + y * y).sqrt();
        if mag > 0.5 {
            let b = bin(x, y);
            self.reach[b] = self.reach[b].max(mag);
        }

        // Detector de retorno ao centro: "arma" quando o stick passa de 80% e registra
        // o ponto onde ele fica parado (variação < 1% por 250 ms) depois de solto.
        if mag > 0.8 {
            self.armed = true;
            self.cand = None;
        } else if self.armed && mag < 0.35 {
            match self.cand {
                Some((t0, cx, cy)) if ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() < 0.01 => {
                    if now.duration_since(t0).as_millis() >= 250 {
                        self.settles.push_back((x, y));
                        if self.settles.len() > MAX_SETTLES {
                            self.settles.pop_front();
                        }
                        self.armed = false;
                        self.cand = None;
                    }
                }
                _ => self.cand = Some((now, x, y)),
            }
        }
    }

    /// Fração dos ângulos em que o stick já foi levado à borda.
    pub fn coverage(&self) -> f32 {
        self.reach.iter().filter(|r| **r > 0.0).count() as f32 / REACH_BINS as f32
    }

    /// Erro médio em relação ao círculo perfeito (0 = perfeito). Exige 80% dos ângulos cobertos.
    pub fn circularity_error(&self) -> Option<f32> {
        if self.coverage() < 0.8 {
            return None;
        }
        let v: Vec<f32> = self.reach.iter().copied().filter(|r| *r > 0.0).collect();
        Some(v.iter().map(|r| (r - 1.0).abs()).sum::<f32>() / v.len() as f32)
    }

    /// Maior distância do centro entre os pontos de parada.
    pub fn settle_worst(&self) -> Option<f32> {
        self.settles
            .iter()
            .map(|(x, y)| (x * x + y * y).sqrt())
            .fold(None, |a, m| Some(a.map_or(m, |a: f32| a.max(m))))
    }

    /// Maior distância entre dois pontos de parada (repetibilidade do centro).
    pub fn settle_spread(&self) -> Option<f32> {
        if self.settles.len() < 2 {
            return None;
        }
        let mut best = 0.0f32;
        for (i, a) in self.settles.iter().enumerate() {
            for b in self.settles.iter().skip(i + 1) {
                best = best.max(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt());
            }
        }
        Some(best)
    }
}

/// Menor e maior valor (0..255) já vistos num gatilho.
#[derive(Clone, Debug)]
pub struct TriggerStats {
    pub min: u8,
    pub max: u8,
}

impl Default for TriggerStats {
    fn default() -> Self {
        Self { min: 255, max: 0 }
    }
}

impl TriggerStats {
    fn update(&mut self, v: u8) {
        self.min = self.min.min(v);
        self.max = self.max.max(v);
    }
}

/// Conjunto de todas as estatísticas de um controle.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// Indexado pela posição do bit do botão (ver [`bit_index`]).
    pub buttons: [ButtonStat; 16],
    pub left: StickStats,
    pub right: StickStats,
    pub lt: TriggerStats,
    pub rt: TriggerStats,
    prev_buttons: u16,
}

impl Stats {
    /// Atualiza tudo a partir de uma leitura. Chamado a cada ciclo da thread de leitura,
    /// mesmo sem mudança de estado (o detector de retorno ao centro depende do tempo).
    pub fn update(&mut self, s: &Sample, now: Instant) {
        let changed = s.buttons ^ self.prev_buttons;
        if changed != 0 {
            for bit in 0..16 {
                let m = 1u16 << bit;
                if changed & m == 0 {
                    continue;
                }
                let b = &mut self.buttons[bit];
                if s.buttons & m != 0 {
                    // Borda de descida (pressionou).
                    b.presses += 1;
                    if let Some(r) = b.last_release {
                        if now.duration_since(r).as_secs_f32() * 1000.0 < CHATTER_MS {
                            b.chatter += 1;
                        }
                    }
                    b.down_since = Some(now);
                } else {
                    // Borda de subida (soltou).
                    if let Some(d) = b.down_since.take() {
                        b.last_hold_ms = now.duration_since(d).as_secs_f32() * 1000.0;
                    }
                    b.last_release = Some(now);
                }
            }
        }
        self.prev_buttons = s.buttons;
        self.left.update(s.left(), now);
        self.right.update(s.right(), now);
        self.lt.update(s.lt);
        self.rt.update(s.rt);
    }

    pub fn button(&self, mask: u16) -> &ButtonStat {
        &self.buttons[bit_index(mask)]
    }

    /// (testados, total), contando também os dois gatilhos (quando chegam ao fim do curso).
    pub fn coverage(&self, has_guide: bool) -> (usize, usize) {
        let mut done = 0;
        let mut total = 0;
        for (mask, _) in BUTTONS {
            if mask == BTN_GUIDE && !has_guide {
                continue;
            }
            total += 1;
            if self.button(mask).presses > 0 {
                done += 1;
            }
        }
        total += 2;
        done += (self.lt.max >= 250) as usize + (self.rt.max >= 250) as usize;
        (done, total)
    }
}
