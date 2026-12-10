//! Sequências automáticas de teste dos motores de vibração.

pub const MOTOR_NAMES: [&str; 4] =
    ["Motor grave (esquerdo)", "Motor agudo (direito)", "Gatilho LT (impulse)", "Gatilho RT (impulse)"];

#[derive(Clone, Copy, PartialEq)]
pub enum Preset {
    /// Liga um motor de cada vez por 1,2 s (pausa de 0,3 s entre eles).
    EachMotor,
    /// Pulsos de 250 ms nos dois motores principais, por 5 s.
    Pulse,
    /// Intensidade subindo de 0 a 100% em 4 s.
    Ramp,
}

impl Preset {
    /// Intensidades dos 4 motores `e` segundos após o início, e o que está acontecendo.
    /// `None` quando a sequência terminou.
    pub fn value(self, e: f64) -> Option<([f32; 4], &'static str)> {
        match self {
            Preset::EachMotor => {
                let idx = (e / 1.5) as usize;
                if idx >= 4 {
                    return None;
                }
                let mut v = [0.0; 4];
                if e % 1.5 < 1.2 {
                    v[idx] = 0.8;
                }
                Some((v, MOTOR_NAMES[idx]))
            }
            Preset::Pulse => {
                if e > 5.0 {
                    return None;
                }
                let a = if (e * 4.0) as u64 % 2 == 0 { 0.7 } else { 0.0 };
                Some(([a, a, 0.0, 0.0], "Pulsos nos dois motores"))
            }
            Preset::Ramp => {
                if e > 4.0 {
                    return None;
                }
                let a = (e / 4.0) as f32;
                Some(([a, a, 0.0, 0.0], "Rampa de 0 a 100%"))
            }
        }
    }
}
