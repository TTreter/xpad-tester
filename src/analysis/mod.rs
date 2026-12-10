//! Análise dos dados do controle.
//!
//! - [`stats`]: estatísticas acumuladas continuamente pela thread de leitura
//!   (cliques, chatter, alcance dos analógicos, retorno ao centro, curso dos gatilhos).
//! - [`drift`]: o teste de drift em repouso, executado sob demanda pela interface.

mod drift;
mod stats;

pub use drift::*;
pub use stats::*;
