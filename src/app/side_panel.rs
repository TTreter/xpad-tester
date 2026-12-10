//! Painel lateral: card "Saúde do controle" fixo no topo e as abas
//! Ao vivo, Diagnóstico, Botões, Vibração e Relatório.

use eframe::egui::{self, vec2, RichText};

use super::health::{battery_frac, battery_text, connection_text, health_rows, verdict_status};
use super::vibration::{Preset, MOTOR_NAMES};
use super::{DriftPhase, Snap, Tab, XpadApp, PREP_S, REC_S};
use crate::analysis::{self, StickStats, Verdict};
use crate::input::{self, *};
use crate::report;
use crate::ui::theme::*;
use crate::ui::widgets::{self, card, row, row_colored, status_chip, Status};

/// Layout da grade de botões (4 por linha).
const KEY_ROWS: [&[(u16, &str)]; 4] = [
    &[(BTN_A, "A"), (BTN_B, "B"), (BTN_X, "X"), (BTN_Y, "Y")],
    &[(BTN_LB, "LB"), (BTN_RB, "RB"), (BTN_LS, "LS"), (BTN_RS, "RS")],
    &[(BTN_VIEW, "View"), (BTN_MENU, "Menu"), (BTN_GUIDE, "Guide")],
    &[(BTN_DPAD_UP, "Cima"), (BTN_DPAD_DOWN, "Baixo"), (BTN_DPAD_LEFT, "Esq."), (BTN_DPAD_RIGHT, "Dir.")],
];

impl XpadApp {
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        ui.add_space(8.0);
        if snap.xinput_failed {
            ui.colored_label(BAD, "Não foi possível carregar o XInput neste sistema.");
        }
        self.health_card(ui, snap);

        ui.horizontal(|ui| {
            for (t, name) in [
                (Tab::Live, "Ao vivo"),
                (Tab::Diag, "Diagnóstico"),
                (Tab::Buttons, "Botões"),
                (Tab::Vib, "Vibração"),
                (Tab::Report, "Relatório"),
            ] {
                if ui.selectable_label(self.tab == t, RichText::new(name).size(13.5)).clicked() {
                    self.tab = t;
                }
            }
        });
        ui.add_space(6.0);

        // Só o conteúdo da aba rola; o card de saúde e as abas ficam fixos.
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
            Tab::Live => self.live_tab(ui, snap),
            Tab::Diag => self.diag_tab(ui, snap),
            Tab::Buttons => self.buttons_tab(ui, snap),
            Tab::Vib => self.vibration_tab(ui, snap),
            Tab::Report => self.report_tab(ui, snap),
        });
    }

    fn health_card(&self, ui: &mut egui::Ui, snap: &Snap) {
        card(ui, "SAÚDE DO CONTROLE", |ui| {
            egui::Grid::new("health").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
                for (name, st, label, detail) in health_rows(snap, self.drift_result.as_ref()) {
                    ui.label(RichText::new(name).color(TEXT));
                    status_chip(ui, st, &label);
                    ui.label(RichText::new(detail).small().color(TEXT_DIM));
                    ui.end_row();
                }
                ui.label(RichText::new("Bateria").color(TEXT));
                match battery_frac(snap) {
                    Some(f) => widgets::battery(ui, f),
                    None => status_chip(ui, Status::Unknown, "-"),
                }
                ui.label(RichText::new(battery_text(snap)).small().color(TEXT_DIM));
                ui.end_row();
            });
        });
    }

    // ---------------- Aba "Ao vivo" ----------------

    fn live_tab(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let cur = snap.current;
        card(ui, "ANALÓGICOS", |ui| {
            stick_live(ui, "Esquerdo", cur.map(|c| (c.left(), (c.lx, c.ly))), &snap.stats.left, LEFT_DEADZONE);
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            stick_live(ui, "Direito", cur.map(|c| (c.right(), (c.rx, c.ry))), &snap.stats.right, RIGHT_DEADZONE);
        });

        card(ui, "GATILHOS", |ui| {
            for (name, raw, st) in [
                ("LT", cur.map_or(0, |c| c.lt), &snap.stats.lt),
                ("RT", cur.map_or(0, |c| c.rt), &snap.stats.rt),
            ] {
                row(ui, name, format!("{raw:3}/255  {:5.1}", raw as f32 / 2.55), "%");
                // Marca do máximo atingido: verde se chegou ao fim do curso.
                let mut markers = Vec::new();
                if st.max > 0 {
                    markers.push((st.max as f32 / 255.0, if st.max >= 250 { GOOD } else { WARN }));
                }
                widgets::bar(ui, raw as f32 / 255.0, ACCENT, &markers, 8.0);
                let range = if st.max == 0 {
                    "ainda não pressionado".to_string()
                } else {
                    format!(
                        "mín {} · máx {}{}",
                        st.min,
                        st.max,
                        if st.max >= 250 { " · curso completo" } else { "" }
                    )
                };
                ui.label(RichText::new(range).small().color(TEXT_DIM));
                ui.add_space(4.0);
            }
        });

        card(ui, "DISPOSITIVO", |ui| {
            let w = snap.wgi.as_ref();
            row(ui, "Nome", w.map(|w| w.name.clone()).filter(|n| !n.is_empty()).unwrap_or("-".into()), "");
            row(ui, "VID:PID", w.map(|w| format!("{:04X}:{:04X}", w.vid, w.pid)).unwrap_or("-".into()), "");
            row(ui, "Conexão", connection_text(snap), "");
            row(ui, "Slot XInput", format!("{}", snap.selected + 1), "");
            row(ui, "API", snap.dll.unwrap_or("-"), "");
            row(ui, "Botão Guide", if snap.has_guide { "suportado" } else { "não suportado" }, "");
            row(ui, "Gamepads WGI", snap.wgi_count.to_string(), "");
            row(ui, "Leitura", format!("{:.0}", snap.poll_hz), "Hz");
            row(ui, "Mudanças de estado", format!("{:.0}", snap.ups), "/s");
        });
    }

    // ---------------- Aba "Diagnóstico" ----------------

    fn diag_tab(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        card(ui, "TESTE DE DRIFT EM REPOUSO", |ui| {
            match self.drift_phase {
                DriftPhase::Idle => {
                    ui.label(
                        RichText::new(
                            "Apoie o controle na mesa, sem tocar nos analógicos nem nos gatilhos. \
                             São 3 s de preparo e 5 s de gravação.",
                        )
                        .color(TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    let label = if self.drift_result.is_some() { "Refazer teste" } else { "Iniciar teste" };
                    let btn = egui::Button::new(RichText::new(label).strong()).min_size(vec2(140.0, 28.0));
                    if ui.add_enabled(snap.current.is_some(), btn).clicked() {
                        self.drift_phase = DriftPhase::Prep(snap.now);
                    }
                }
                DriftPhase::Prep(t0) => {
                    ui.label(
                        RichText::new(format!("Solte o controle... {:.1} s", PREP_S - (snap.now - t0)))
                            .size(18.0)
                            .color(WARN),
                    );
                }
                DriftPhase::Rec(t0) => {
                    let f = ((snap.now - t0) / REC_S) as f32;
                    ui.label(RichText::new("Gravando - não toque no controle").size(16.0).color(ACCENT));
                    ui.add(egui::ProgressBar::new(f).show_percentage());
                }
            }

            let Some(r) = &self.drift_result else { return };
            for (name, s) in [("Analógico esquerdo", &r.left), ("Analógico direito", &r.right)] {
                ui.add_space(10.0);
                let v = analysis::verdict(s);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).strong().color(TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        status_chip(ui, verdict_status(v), v.label());
                    });
                });
                ui.add_space(2.0);
                let dz = (v != Verdict::Good).then(|| analysis::suggested_deadzone(s) as f32 / 100.0);
                widgets::drift_gauge(ui, s.max_mag, dz);
                row(ui, "Desvio médio", format!("{:.2}", s.mean_mag * 100.0), "%");
                row(ui, "Desvio máximo", format!("{:.2}", s.max_mag * 100.0), "%");
                row(ui, "Direção", format!("{:.0}", input::angle_deg(s.mean.0, s.mean.1)), "°");
                row(ui, "Ruído (desvio padrão)", format!("{:.3}", s.noise * 100.0), "%");
                if let Some(dz) = dz {
                    row_colored(ui, "Zona morta sugerida", format!(">= {:.0}", dz * 100.0), "%", WARN);
                }
            }
            ui.add_space(8.0);
            let worst = r.lt_max.max(r.rt_max);
            row_colored(
                ui,
                "Gatilhos em repouso",
                format!("LT {} · RT {}", r.lt_max, r.rt_max),
                "",
                if worst > 5 { WARN } else { GOOD },
            );
            ui.label(
                RichText::new(format!(
                    "{} amostras, uma a cada {:.0} ms",
                    r.samples,
                    analysis::DRIFT_STEP * 1000.0
                ))
                .small()
                .color(TEXT_DIM),
            );
        });

        card(ui, "CIRCULARIDADE E RETORNO AO CENTRO", |ui| {
            for (name, st) in [("Esquerdo", &snap.stats.left), ("Direito", &snap.stats.right)] {
                ui.label(RichText::new(name).strong().color(TEXT));
                match st.circularity_error() {
                    Some(e) => {
                        let c = if e <= 0.08 { GOOD } else if e <= 0.15 { WARN } else { BAD };
                        row_colored(ui, "Erro de circularidade", format!("{:.1}", e * 100.0), "%", c);
                    }
                    None => {
                        row(ui, "Cobertura da borda", format!("{:.0}", st.coverage() * 100.0), "%");
                        widgets::bar(ui, st.coverage() / 0.8, TRAIL, &[], 6.0);
                    }
                }
                match st.settle_worst() {
                    Some(w) => {
                        let c = if w <= 0.06 { GOOD } else if w <= 0.12 { WARN } else { BAD };
                        row(ui, "Soltas registradas", st.settles.len().to_string(), "");
                        row_colored(ui, "Pior parada", format!("{:.1}", w * 100.0), "%", c);
                        row(
                            ui,
                            "Dispersão do centro",
                            st.settle_spread().map_or("-".into(), |s| format!("{:.1}", s * 100.0)),
                            "%",
                        );
                    }
                    None => row(ui, "Retorno ao centro", "empurre até a borda e solte", ""),
                }
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new(
                    "Gire cada analógico encostado na borda para medir a circularidade. \
                     Nos radares: azul = rastro, verde = alcance por ângulo, laranja = onde o stick parou \
                     após ser solto, amarelo = zona morta padrão.",
                )
                .small()
                .color(TEXT_DIM),
            );
        });
    }

    // ---------------- Aba "Botões" ----------------

    fn buttons_tab(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        card(ui, "BOTÕES", |ui| {
            let (done, total) = snap.stats.coverage(snap.has_guide);
            row(ui, "Testados", format!("{done}/{total}"), "");
            widgets::bar(ui, done as f32 / total as f32, if done == total { GOOD } else { TRAIL }, &[], 6.0);
            ui.add_space(8.0);

            let pressed = snap.current.map_or(0, |c| c.buttons);
            let gap = 6.0;
            let w = ((ui.available_width() - 3.0 * gap) / 4.0).floor();
            let size = vec2(w, 44.0);
            for keys in KEY_ROWS {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(mask, label) in keys {
                        let st = snap.stats.button(mask);
                        let disabled = mask == BTN_GUIDE && !snap.has_guide;
                        let anim = ui.ctx().animate_bool_with_time(
                            egui::Id::unique(("xpad-key", mask)),
                            pressed & mask != 0,
                            0.1,
                        );
                        let sub = if disabled { "N/D".to_string() } else { format!("{}x", st.presses) };
                        let state = widgets::KeyState {
                            pressed: anim,
                            tested: st.presses > 0,
                            chatter: st.chatter > 0,
                            disabled,
                        };
                        widgets::key(ui, size, label, &sub, state).on_hover_text(format!(
                            "Pressionado {} vez(es)\nÚltimo clique: {}\nChatter: {}",
                            st.presses,
                            if st.last_hold_ms > 0.0 { format!("{:.0} ms", st.last_hold_ms) } else { "-".into() },
                            st.chatter
                        ));
                    }
                });
                ui.add_space(gap - ui.spacing().item_spacing.y);
            }

            // Gatilhos como teclas largas: "testado" = chegou ao fim do curso.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (name, raw, st) in [
                    ("LT", snap.current.map_or(0, |c| c.lt), &snap.stats.lt),
                    ("RT", snap.current.map_or(0, |c| c.rt), &snap.stats.rt),
                ] {
                    let anim = ui.ctx().animate_bool_with_time(
                        egui::Id::unique(("xpad-key-trig", name)),
                        raw > 30,
                        0.1,
                    );
                    widgets::key(
                        ui,
                        vec2(w * 2.0 + gap, 44.0),
                        name,
                        &format!("máx {:.0}%", st.max as f32 / 2.55),
                        widgets::KeyState { pressed: anim, tested: st.max >= 250, chatter: false, disabled: false },
                    );
                }
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                widgets::legend_dot(ui, KEY_IDLE, "não testado");
                widgets::legend_dot(ui, lerp(CARD, GOOD, 0.6), "testado");
                widgets::legend_dot(ui, BAD, "chatter");
                widgets::legend_dot(ui, ACCENT, "pressionado");
            });
            ui.label(
                RichText::new(format!(
                    "Chatter = novo clique menos de {:.0} ms após soltar, sinal de contato gasto. \
                     Os gatilhos contam como testados ao chegar no fim do curso. \
                     Passe o mouse numa tecla para ver detalhes. O botão Guide pode abrir a Game Bar.",
                    analysis::CHATTER_MS
                ))
                .small()
                .color(TEXT_DIM),
            );
            ui.add_space(4.0);
            if ui.button("Zerar estatísticas").clicked() {
                self.shared.lock().unwrap().reset_stats = true;
            }
        });
    }

    // ---------------- Aba "Vibração" ----------------

    fn vibration_tab(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        card(ui, "VIBRAÇÃO", |ui| {
            ui.label(
                RichText::new(if snap.trig_vib {
                    "Via Windows.Gaming.Input (4 motores)"
                } else {
                    "Via XInput (só os 2 motores principais)"
                })
                .color(TEXT_DIM),
            );
            ui.add_space(4.0);
            let busy = self.preset.is_some();
            for i in 0..4 {
                let supported = i < 2 || snap.trig_vib;
                ui.horizontal(|ui| {
                    widgets::motor_icon(ui, if supported { self.vib_out[i] } else { 0.0 }, snap.now);
                    ui.add_enabled(
                        !busy && supported,
                        egui::Slider::new(&mut self.vib[i], 0.0..=1.0).text(MOTOR_NAMES[i]).fixed_decimals(2),
                    );
                });
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (p, label) in [
                    (Preset::EachMotor, "Testar cada motor"),
                    (Preset::Pulse, "Pulsos"),
                    (Preset::Ramp, "Rampa"),
                ] {
                    if ui.add_enabled(snap.current.is_some(), egui::Button::new(label)).clicked() {
                        self.preset = Some((p, snap.now));
                    }
                }
                if ui.button(RichText::new("Parar tudo").color(BAD)).clicked() {
                    self.preset = None;
                    self.vib = [0.0; 4];
                }
            });
            if self.preset.is_some() {
                ui.label(RichText::new(format!("Agora: {}", self.preset_label)).color(ACCENT));
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "O app só envia o comando: não há como ler se o motor girou. Confirme pelo tato e pelo som. \
                     Pelo WGI a vibração costuma exigir a janela em foco.",
                )
                .small()
                .color(TEXT_DIM),
            );
        });
    }

    // ---------------- Aba "Relatório" ----------------

    fn report_tab(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        card(ui, "RELATÓRIO", |ui| {
            ui.label(
                RichText::new(
                    "Gera um Markdown com dispositivo, analógicos, teste de drift, gatilhos, botões \
                     e observações automáticas.",
                )
                .color(TEXT_DIM),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Copiar relatório").clicked() {
                    ui.ctx().copy_text(report::build(snap, self.drift_result.as_ref()));
                    self.status = "Relatório copiado para a área de transferência.".into();
                }
                if ui.button("Salvar .md").clicked() {
                    let text = report::build(snap, self.drift_result.as_ref());
                    self.status = match report::save(&text) {
                        Ok(p) => format!("Salvo em {}", p.display()),
                        Err(e) => format!("Erro ao salvar: {e}"),
                    };
                }
            });
            if !self.status.is_empty() {
                ui.label(RichText::new(&self.status).small().color(TEXT_DIM));
            }
        });
    }
}

/// Bloco de um analógico na aba "Ao vivo": bússola à esquerda, números à direita.
fn stick_live(
    ui: &mut egui::Ui,
    name: &str,
    cur: Option<((f32, f32), (i16, i16))>,
    st: &StickStats,
    dz: f32,
) {
    let ((x, y), (rx, ry)) = cur.unwrap_or(((0.0, 0.0), (0, 0)));
    let mag = (x * x + y * y).sqrt();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(name).strong().color(TEXT));
            widgets::compass(ui, x, y, 72.0, dz);
        });
        ui.vertical(|ui| {
            row(ui, "X / Y", format!("{x:+.4} / {y:+.4}"), "");
            row(ui, "Bruto", format!("{rx} / {ry}"), "");
            row(ui, "Ângulo", format!("{:.1}", input::angle_deg(x, y)), "°");
            row(ui, "Magnitude", format!("{:.2}", mag * 100.0), "%");
            // Azul dentro da zona morta padrão, verde fora dela.
            widgets::bar(ui, mag, if mag < dz { TRAIL } else { ACCENT }, &[(dz, WARN)], 6.0);
            row(ui, "Faixa X", format!("{:+.3} .. {:+.3}", st.min.0, st.max.0), "");
            row(ui, "Faixa Y", format!("{:+.3} .. {:+.3}", st.min.1, st.max.1), "");
        });
    });
}
