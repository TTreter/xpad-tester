//! Barra superior e área central: controle, radares, gatilhos e osciloscópio.

use eframe::egui::{self, pos2, vec2, Rect, RichText};

use super::{DriftPhase, Snap, XpadApp};
use crate::input::{self, Sample, BTN_LS, BTN_RS};
use crate::ui::{controller, radar, scope, theme::*, triggers};

impl XpadApp {
    /// Logo, seleção do slot (1 a 4), nome do controle e taxas de leitura.
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("XPAD TESTER").strong().size(18.0).color(ACCENT));
                ui.separator();
                for i in 0..4 {
                    let st = snap.slots[i];
                    let txt = RichText::new(format!("Controle {}", i + 1))
                        .color(if st.connected { GOOD } else { TEXT_DIM });
                    if ui.selectable_label(snap.selected == i, txt).clicked() && snap.selected != i {
                        self.shared.lock().unwrap().selected = i;
                        self.drift_phase = DriftPhase::Idle;
                        self.drift_result = None;
                    }
                }
                ui.separator();
                let name = match &snap.wgi {
                    Some(w) if !w.name.is_empty() => w.name.clone(),
                    _ if snap.current.is_some() => "Controle XInput".to_string(),
                    _ => "Slot vazio".to_string(),
                };
                ui.label(RichText::new(name).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "leitura {:.0} Hz  ·  {:.0} mudanças/s",
                            snap.poll_hz, snap.ups
                        ))
                        .color(TEXT_DIM)
                        .monospace(),
                    );
                });
            });
            ui.add_space(4.0);
        });
    }

    /// Área central, de cima para baixo:
    /// desenho do controle | radar E · gatilhos · radar D | osciloscópio.
    pub(super) fn central(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let avail = ui.available_rect_before_wrap();
        let gap = 8.0;
        let h = avail.height();
        let ctrl_h = (h * 0.47).max(200.0);
        let row_h = (h * 0.29).max(160.0);
        let ctrl = Rect::from_min_size(avail.min, vec2(avail.width(), ctrl_h));
        let row_r = Rect::from_min_size(pos2(avail.min.x, ctrl.max.y + gap), vec2(avail.width(), row_h));
        let scope_r = Rect::from_min_max(pos2(avail.min.x, row_r.max.y + gap), avail.max);
        let painter = ui.painter_at(avail);

        // Destaque animado de cada botão (0..1, com fade de 120 ms).
        let buttons = snap.current.map_or(0, |c| c.buttons);
        let mut hl = [0f32; 16];
        for (bit, h) in hl.iter_mut().enumerate() {
            *h = ui
                .ctx()
                .animate_bool_with_time(egui::Id::unique(("xpad-hl", bit)), buttons & (1 << bit) != 0, 0.12);
        }
        controller::draw(
            &painter,
            ctrl,
            &controller::ControllerView {
                connected: snap.current.is_some(),
                hl: &hl,
                left: self.smooth_l,
                right: self.smooth_r,
                lt: self.smooth_lt,
                rt: self.smooth_rt,
                has_guide: snap.has_guide,
            },
        );

        // Linha do meio: radar esquerdo | gatilhos | radar direito.
        let w3 = (row_r.width() - 2.0 * gap) / 3.0;
        let rl = Rect::from_min_size(row_r.min, vec2(w3, row_r.height()));
        let rm = rl.translate(vec2(w3 + gap, 0.0));
        let rr = rm.translate(vec2(w3 + gap, 0.0));
        let trail_from = snap.now - 0.6;
        let recent: Vec<&Sample> = snap.history.iter().filter(|s| s.t >= trail_from).collect();
        let trail_l: Vec<(f32, f32)> = recent.iter().map(|s| s.left()).collect();
        let trail_r: Vec<(f32, f32)> = recent.iter().map(|s| s.right()).collect();
        let settles_l: Vec<(f32, f32)> = snap.stats.left.settles.iter().copied().collect();
        let settles_r: Vec<(f32, f32)> = snap.stats.right.settles.iter().copied().collect();
        let zoom = if self.radar_zoom { 4.0 } else { 1.0 };
        radar::draw(
            &painter,
            rl,
            &radar::RadarData {
                title: "Analógico esquerdo",
                pos: snap.current.map_or((0.0, 0.0), |c| c.left()),
                trail: &trail_l,
                reach: &snap.stats.left.reach,
                settles: &settles_l,
                deadzone: input::LEFT_DEADZONE,
                pressed: buttons & BTN_LS != 0,
                zoom,
            },
        );
        radar::draw(
            &painter,
            rr,
            &radar::RadarData {
                title: "Analógico direito",
                pos: snap.current.map_or((0.0, 0.0), |c| c.right()),
                trail: &trail_r,
                reach: &snap.stats.right.reach,
                settles: &settles_r,
                deadzone: input::RIGHT_DEADZONE,
                pressed: buttons & BTN_RS != 0,
                zoom,
            },
        );
        triggers::draw(
            &painter,
            rm,
            &triggers::TriggerData {
                lt: self.smooth_lt,
                rt: self.smooth_rt,
                lt_raw: snap.current.map_or(0, |c| c.lt),
                rt_raw: snap.current.map_or(0, |c| c.rt),
                lt_max: snap.stats.lt.max,
                rt_max: snap.stats.rt.max,
                lb: hl[8],
                rb: hl[9],
            },
        );

        // Osciloscópio: legenda com checkboxes, janela de tempo e zoom dos radares.
        let legend_h = 22.0;
        let mut x = scope_r.min.x;
        for (i, (name, col)) in scope::SERIES.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, scope_r.min.y), vec2(54.0, legend_h));
            ui.put(r, egui::Checkbox::new(&mut self.scope_show[i], RichText::new(*name).color(*col)));
            x += 58.0;
        }
        ui.put(
            Rect::from_min_size(pos2(x + 10.0, scope_r.min.y), vec2(220.0, legend_h)),
            egui::Slider::new(&mut self.scope_secs, 1.0..=10.0).suffix(" s").text("janela"),
        );
        ui.put(
            Rect::from_min_size(pos2(x + 245.0, scope_r.min.y), vec2(190.0, legend_h)),
            egui::Checkbox::new(&mut self.radar_zoom, "Zoom 4x nos radares"),
        );
        let plot = Rect::from_min_max(pos2(scope_r.min.x, scope_r.min.y + legend_h + 4.0), scope_r.max);
        if plot.height() > 30.0 {
            scope::draw(
                &painter,
                plot,
                &snap.history,
                snap.current,
                snap.now,
                self.scope_secs as f64,
                &self.scope_show,
            );
        }
    }
}
