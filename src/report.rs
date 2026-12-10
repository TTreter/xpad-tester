//! Relatório em Markdown com o estado e os resultados dos testes.

use std::fmt::Write;
use std::path::PathBuf;

use crate::analysis::{self, DriftResult, StickStats, Verdict, BUTTONS, CHATTER_MS};
use crate::app::{battery_text, connection_text, Snap};
use crate::input::BTN_GUIDE;

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    dow: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(st: *mut SystemTime);
}

fn local_time() -> SystemTime {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    st
}

fn pct(v: f32) -> String {
    format!("{:.1}%", v * 100.0)
}

fn circ(s: &StickStats) -> String {
    s.circularity_error().map_or("não medido".into(), pct)
}

fn settle(s: &StickStats) -> String {
    match s.settle_worst() {
        Some(w) => format!(
            "{} soltas, pior {}, dispersão {}",
            s.settles.len(),
            pct(w),
            s.settle_spread().map_or("-".into(), pct)
        ),
        None => "não medido".into(),
    }
}

pub fn build(s: &Snap, drift: Option<&DriftResult>) -> String {
    let t = local_time();
    let mut o = String::new();
    let _ = writeln!(o, "# Relatório do controle - Xpad Tester\n");
    let _ = writeln!(
        o,
        "Data: {:04}-{:02}-{:02} {:02}:{:02}:{:02}\n",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    );

    let _ = writeln!(o, "## Dispositivo\n");
    if let Some(w) = &s.wgi {
        let _ = writeln!(o, "- Nome: {}", if w.name.is_empty() { "-" } else { &w.name });
        let _ = writeln!(o, "- VID:PID: {:04X}:{:04X}", w.vid, w.pid);
    }
    let _ = writeln!(o, "- Conexão: {}", connection_text(s));
    let _ = writeln!(o, "- Bateria: {}", battery_text(s));
    let _ = writeln!(o, "- Slot XInput: {} ({})", s.selected + 1, s.dll.unwrap_or("-"));
    let _ = writeln!(o, "- Mudanças de estado: {:.0}/s · leitura {:.0} Hz\n", s.ups, s.poll_hz);

    let (l, r) = (&s.stats.left, &s.stats.right);
    let _ = writeln!(o, "## Analógicos\n");
    let _ = writeln!(o, "| | Esquerdo | Direito |\n|---|---|---|");
    if let Some(c) = s.current {
        let (a, b) = (c.left(), c.right());
        let _ = writeln!(o, "| Posição atual | {:+.4} / {:+.4} | {:+.4} / {:+.4} |", a.0, a.1, b.0, b.1);
    }
    let _ = writeln!(o, "| Faixa X | {:+.3} .. {:+.3} | {:+.3} .. {:+.3} |", l.min.0, l.max.0, r.min.0, r.max.0);
    let _ = writeln!(o, "| Faixa Y | {:+.3} .. {:+.3} | {:+.3} .. {:+.3} |", l.min.1, l.max.1, r.min.1, r.max.1);
    let _ = writeln!(o, "| Circularidade (erro médio) | {} | {} |", circ(l), circ(r));
    let _ = writeln!(o, "| Retorno ao centro | {} | {} |\n", settle(l), settle(r));

    let _ = writeln!(o, "## Teste de drift em repouso\n");
    match drift {
        Some(d) => {
            let _ = writeln!(o, "| | Esquerdo | Direito |\n|---|---|---|");
            let (vl, vr) = (analysis::verdict(&d.left), analysis::verdict(&d.right));
            let _ = writeln!(o, "| Veredito | **{}** | **{}** |", vl.label(), vr.label());
            let _ = writeln!(o, "| Desvio médio | {} | {} |", pct(d.left.mean_mag), pct(d.right.mean_mag));
            let _ = writeln!(o, "| Desvio máximo | {} | {} |", pct(d.left.max_mag), pct(d.right.max_mag));
            let _ = writeln!(o, "| Ruído | {:.3}% | {:.3}% |", d.left.noise * 100.0, d.right.noise * 100.0);
            let _ = writeln!(
                o,
                "| Zona morta sugerida | >= {}% | >= {}% |",
                analysis::suggested_deadzone(&d.left),
                analysis::suggested_deadzone(&d.right)
            );
            let _ = writeln!(o, "\nGatilhos em repouso: LT {} · RT {} ({} amostras)\n", d.lt_max, d.rt_max, d.samples);
        }
        None => {
            let _ = writeln!(o, "Não executado.\n");
        }
    }

    let _ = writeln!(o, "## Gatilhos\n");
    let _ = writeln!(o, "| | LT | RT |\n|---|---|---|");
    let fmt_min = |m: u8, mx: u8| if mx == 0 && m == 255 { "-".to_string() } else { m.to_string() };
    let _ = writeln!(o, "| Mínimo visto | {} | {} |", fmt_min(s.stats.lt.min, s.stats.lt.max), fmt_min(s.stats.rt.min, s.stats.rt.max));
    let _ = writeln!(o, "| Máximo visto | {} | {} |\n", s.stats.lt.max, s.stats.rt.max);

    let _ = writeln!(o, "## Botões\n");
    let (done, total) = s.stats.coverage(s.has_guide);
    let _ = writeln!(o, "Cobertura: {done}/{total}\n");
    let _ = writeln!(o, "| Botão | Vezes | Chatter |\n|---|---|---|");
    for (mask, name) in BUTTONS {
        if mask == BTN_GUIDE && !s.has_guide {
            continue;
        }
        let b = s.stats.button(mask);
        let _ = writeln!(o, "| {} | {} | {} |", name, b.presses, b.chatter);
    }

    // Observações automáticas.
    let mut notes: Vec<String> = Vec::new();
    if let Some(d) = drift {
        for (name, r) in [("esquerdo", &d.left), ("direito", &d.right)] {
            match analysis::verdict(r) {
                Verdict::Bad => notes.push(format!(
                    "Analógico {name}: drift provável (desvio máximo em repouso {}). Uma zona morta >= {}% esconde o problema; a solução definitiva é limpeza ou troca do módulo.",
                    pct(r.max_mag),
                    analysis::suggested_deadzone(r)
                )),
                Verdict::Warn => notes.push(format!(
                    "Analógico {name}: desvio leve em repouso ({}). Pode aparecer em jogos com zona morta pequena.",
                    pct(r.max_mag)
                )),
                Verdict::Good => {}
            }
        }
    } else {
        notes.push("O teste de drift em repouso não foi executado.".into());
    }
    for (name, st) in [("esquerdo", l), ("direito", r)] {
        if st.settle_worst().is_some_and(|w| w > 0.12) {
            notes.push(format!("Analógico {name}: retorno ao centro irregular (parou longe do centro após soltar)."));
        }
        if st.circularity_error().is_some_and(|e| e > 0.10) {
            notes.push(format!("Analógico {name}: alcance irregular nas bordas (circularidade {}).", circ(st)));
        }
    }
    for (name, st) in [("LT", &s.stats.lt), ("RT", &s.stats.rt)] {
        if st.max > 0 && st.max < 250 {
            notes.push(format!("{name} não chegou ao fim do curso (máximo {}/255).", st.max));
        }
        if st.max > 0 && st.min > 5 {
            notes.push(format!("{name} não voltou a zero (mínimo {}).", st.min));
        }
    }
    for (mask, name) in BUTTONS {
        let b = s.stats.button(mask);
        if b.chatter > 0 {
            notes.push(format!(
                "Botão {name}: {} repetições em menos de {:.0} ms (possível contato gasto).",
                b.chatter, CHATTER_MS
            ));
        }
    }
    let untested: Vec<&str> = BUTTONS
        .iter()
        .filter(|(m, _)| (*m != BTN_GUIDE || s.has_guide) && s.stats.button(*m).presses == 0)
        .map(|(_, n)| *n)
        .collect();
    if !untested.is_empty() {
        notes.push(format!("Não testados: {}.", untested.join(", ")));
    }

    let _ = writeln!(o, "\n## Observações\n");
    if notes.is_empty() {
        let _ = writeln!(o, "- Nenhum problema detectado.");
    }
    for n in notes {
        let _ = writeln!(o, "- {n}");
    }
    o
}

pub fn save(text: &str) -> std::io::Result<PathBuf> {
    let t = local_time();
    let dir = std::env::current_exe()?
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let path = dir.join(format!(
        "xpad-relatorio-{:04}{:02}{:02}-{:02}{:02}{:02}.md",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    ));
    std::fs::write(&path, text)?;
    Ok(path)
}
