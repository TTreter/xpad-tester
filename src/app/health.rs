//! Resumo da saúde do controle e textos de bateria/conexão (usados também no relatório).

use super::Snap;
use crate::analysis::{self, DriftResult, Verdict};
use crate::input::xinput;
use crate::ui::widgets::Status;

pub fn verdict_status(v: Verdict) -> Status {
    match v {
        Verdict::Good => Status::Good,
        Verdict::Warn => Status::Warn,
        Verdict::Bad => Status::Bad,
    }
}

/// Linhas do card "Saúde do controle": (nome, status, rótulo, detalhe).
pub fn health_rows(snap: &Snap, drift: Option<&DriftResult>) -> Vec<(&'static str, Status, String, String)> {
    let mut rows = Vec::new();

    // Analógicos: dependem do teste de drift.
    for (name, left) in [("Analógico E", true), ("Analógico D", false)] {
        match drift {
            Some(d) => {
                let s = if left { &d.left } else { &d.right };
                let v = analysis::verdict(s);
                rows.push((
                    name,
                    verdict_status(v),
                    v.label().to_string(),
                    format!("{:.1}% em repouso", s.max_mag * 100.0),
                ));
            }
            None => rows.push((name, Status::Unknown, "Não testado".into(), "rode o teste de drift".into())),
        }
    }

    // Gatilhos: curso completo e retorno a zero.
    let (lt, rt) = (&snap.stats.lt, &snap.stats.rt);
    let trig = if lt.max == 0 && rt.max == 0 {
        (Status::Unknown, "Não testado".to_string(), "aperte até o fim".to_string())
    } else if (lt.max > 0 && lt.min > 5) || (rt.max > 0 && rt.min > 5) {
        (Status::Warn, "Atenção".into(), "não volta a zero".into())
    } else if lt.max >= 250 && rt.max >= 250 {
        (Status::Good, "OK".into(), "curso completo".into())
    } else {
        (Status::Unknown, "Parcial".into(), format!("máx LT {} · RT {}", lt.max, rt.max))
    };
    rows.push(("Gatilhos", trig.0, trig.1, trig.2));

    // Botões: cobertura e chatter.
    let (done, total) = snap.stats.coverage(snap.has_guide);
    let chatter: u32 = snap.stats.buttons.iter().map(|b| b.chatter).sum();
    let btn = if chatter > 0 {
        (Status::Bad, format!("{done}/{total}"), format!("{chatter} chatter"))
    } else if done == total {
        (Status::Good, format!("{done}/{total}"), "sem chatter".into())
    } else {
        (Status::Unknown, format!("{done}/{total}"), "faltam botões".into())
    };
    rows.push(("Botões", btn.0, btn.1, btn.2));
    rows
}

/// Carga da bateria (0..1): % do WGI, ou o nível aproximado do XInput. `None` se for por cabo.
pub fn battery_frac(snap: &Snap) -> Option<f32> {
    if let Some(p) = snap.wgi.as_ref().and_then(|w| w.battery_pct) {
        return Some(p / 100.0);
    }
    match snap.slots[snap.selected].battery {
        Some((kind, lvl)) if kind != xinput::BATTERY_TYPE_WIRED => {
            Some([0.05, 0.3, 0.65, 1.0][(lvl as usize).min(3)])
        }
        _ => None,
    }
}

pub fn connection_text(snap: &Snap) -> String {
    if let Some(w) = &snap.wgi {
        return if w.wireless { "Sem fio".into() } else { "Com fio".into() };
    }
    match snap.slots[snap.selected].battery {
        Some((xinput::BATTERY_TYPE_WIRED, _)) => "Com fio".into(),
        Some((2 | 3, _)) => "Sem fio".into(),
        _ => "-".into(),
    }
}

pub fn battery_text(snap: &Snap) -> String {
    let levels = ["vazia", "baixa", "média", "cheia"];
    let xi = snap.slots[snap.selected].battery.map(|(kind, lvl)| {
        if kind == xinput::BATTERY_TYPE_WIRED {
            "alimentado pelo cabo".to_string()
        } else {
            format!("nível XInput: {}", levels.get(lvl as usize).unwrap_or(&"?"))
        }
    });
    let wgi = snap.wgi.as_ref().and_then(|w| {
        w.battery_pct.map(|p| format!("{:.0}% ({})", p, w.battery_status.unwrap_or("?")))
    });
    match (wgi, xi) {
        (Some(a), Some(b)) => format!("{a} · {b}"),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        _ => "-".into(),
    }
}
