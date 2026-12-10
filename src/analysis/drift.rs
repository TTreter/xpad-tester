//! Teste de drift em repouso: com o controle solto, mede o quanto cada analógico
//! se afasta do centro e com que estabilidade.

use std::collections::VecDeque;

use crate::input::Sample;

/// Intervalo de reamostragem do teste (5 ms).
pub const DRIFT_STEP: f64 = 0.005;

/// Resultado de um analógico em repouso (valores normalizados, 1.0 = borda).
#[derive(Clone, Copy, Debug)]
pub struct StickRest {
    /// Posição média.
    pub mean: (f32, f32),
    /// Distância da posição média ao centro.
    pub mean_mag: f32,
    /// Maior distância do centro durante o teste.
    pub max_mag: f32,
    /// Desvio padrão da posição (instabilidade).
    pub noise: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DriftResult {
    pub left: StickRest,
    pub right: StickRest,
    /// Maior valor visto em cada gatilho (deveria ser 0 em repouso).
    pub lt_max: u8,
    pub rt_max: u8,
    pub samples: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Good,
    Warn,
    Bad,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Good => "Bom",
            Verdict::Warn => "Atenção",
            Verdict::Bad => "Drift provável",
        }
    }
}

/// Classificação pelo desvio máximo em repouso.
///
/// - até 6%: normal para um controle saudável;
/// - até 15%: aparece em jogos com zona morta pequena, mas uma zona morta resolve;
/// - acima disso: drift que tende a aparecer mesmo com a zona morta padrão de alguns jogos.
pub fn verdict(r: &StickRest) -> Verdict {
    if r.max_mag <= 0.06 {
        Verdict::Good
    } else if r.max_mag <= 0.15 {
        Verdict::Warn
    } else {
        Verdict::Bad
    }
}

/// Zona morta interna sugerida (%) para esconder o desvio medido, com 3% de folga.
pub fn suggested_deadzone(r: &StickRest) -> u32 {
    ((r.max_mag + 0.03) * 100.0).ceil() as u32
}

fn rest_of(pts: &[Sample], f: impl Fn(&Sample) -> (f32, f32)) -> StickRest {
    let n = pts.len() as f32;
    let (mut sx, mut sy, mut max_mag) = (0.0f32, 0.0f32, 0.0f32);
    for p in pts {
        let (x, y) = f(p);
        sx += x;
        sy += y;
        max_mag = max_mag.max((x * x + y * y).sqrt());
    }
    let (mx, my) = (sx / n, sy / n);
    let var = pts
        .iter()
        .map(|p| {
            let (x, y) = f(p);
            (x - mx).powi(2) + (y - my).powi(2)
        })
        .sum::<f32>()
        / n;
    StickRest { mean: (mx, my), mean_mag: (mx * mx + my * my).sqrt(), max_mag, noise: var.sqrt() }
}

/// Calcula o resultado para a janela `[from, until]` (segundos desde o início do app).
///
/// O histórico só guarda *mudanças* de estado, então ele é reamostrado a cada
/// [`DRIFT_STEP`]: assim cada instante tem o mesmo peso, mesmo que o stick fique
/// parado (sem gerar amostras novas) a maior parte do tempo.
pub fn compute_drift(
    hist: &VecDeque<Sample>,
    current: Option<Sample>,
    from: f64,
    until: f64,
) -> Option<DriftResult> {
    // Estado no início da janela = última amostra até `from`.
    let mut i = hist.partition_point(|s| s.t <= from);
    let mut state = if i > 0 { hist[i - 1] } else { hist.get(i).copied().or(current)? };
    let mut pts: Vec<Sample> = Vec::new();
    let mut t = from;
    while t <= until {
        while i < hist.len() && hist[i].t <= t {
            state = hist[i];
            i += 1;
        }
        pts.push(state);
        t += DRIFT_STEP;
    }
    if pts.is_empty() {
        pts.push(state);
    }
    Some(DriftResult {
        left: rest_of(&pts, Sample::left),
        right: rest_of(&pts, Sample::right),
        lt_max: pts.iter().map(|s| s.lt).max().unwrap_or(0),
        rt_max: pts.iter().map(|s| s.rt).max().unwrap_or(0),
        samples: pts.len(),
    })
}
