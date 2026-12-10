//! Desenhos e widgets, todos feitos com o `Painter` do egui (sem imagens).
//!
//! - [`controller`]: o controle em formato Xbox One, com destaque animado dos botões.
//! - [`radar`]: radar de precisão de cada analógico.
//! - [`triggers`]: gatilhos vistos de perfil.
//! - [`scope`]: osciloscópio dos eixos e gatilhos.
//! - [`widgets`]: cards, barras, régua de drift, bússola, teclas.
//! - [`theme`]: paleta de cores.

pub mod controller;
pub mod radar;
pub mod scope;
pub mod theme;
pub mod triggers;
pub mod widgets;
