//! Xpad Tester - testador visual de controles Xbox para Windows.
//!
//! Estrutura:
//! - [`input`]: leitura do controle (XInput + Windows.Gaming.Input) numa thread a ~1 kHz.
//! - [`analysis`]: estatísticas contínuas e o teste de drift.
//! - [`app`]: a interface (egui), organizada em área central e painel lateral.
//! - [`ui`]: desenhos e widgets (controle, radares, gatilhos, osciloscópio, cards).
//! - [`report`]: relatório em Markdown.

// Em release, não abre a janela de console junto com o app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analysis;
mod app;
mod input;
mod report;
mod ui;

use eframe::egui;

/// Ícone da janela: 128x128 RGBA gerado por `assets/make_icon.py`.
fn window_icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../assets/icon-128.rgba").to_vec(), width: 128, height: 128 }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Xpad Tester")
            .with_icon(window_icon())
            .with_inner_size([1380.0, 880.0])
            .with_min_inner_size([1000.0, 660.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Xpad Tester",
        options,
        Box::new(|cc| Ok(Box::new(app::XpadApp::new(cc)))),
    )
}
