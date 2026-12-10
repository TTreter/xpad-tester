//! Windows.Gaming.Input (WinRT): nome, VID/PID, bateria em % e os 4 motores,
//! incluindo os motores dos gatilhos ("impulse triggers"), que o XInput não expõe.

use windows::Gaming::Input::{Gamepad, GamepadVibration, RawGameController};
use windows::System::Power::BatteryStatus;

#[derive(Clone, Debug, Default)]
pub struct WgiInfo {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub wireless: bool,
    pub battery_pct: Option<f32>,
    pub battery_status: Option<&'static str>,
}

/// Inicializa o WinRT na thread atual (necessário antes de usar o WGI).
pub fn init() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
}

/// Gamepads conhecidos pelo WGI. A lista começa vazia e é preenchida
/// de forma assíncrona logo após o primeiro acesso.
pub fn gamepads() -> Vec<Gamepad> {
    let Ok(list) = Gamepad::Gamepads() else {
        return Vec::new();
    };
    let n = list.Size().unwrap_or(0);
    (0..n).filter_map(|i| list.GetAt(i).ok()).collect()
}

/// Lê nome, VID/PID, tipo de conexão e bateria de um gamepad.
pub fn info(pad: &Gamepad) -> WgiInfo {
    let mut i = WgiInfo::default();
    if let Ok(raw) = RawGameController::FromGameController(pad) {
        i.name = raw.DisplayName().map(|h| h.to_string_lossy()).unwrap_or_default();
        i.vid = raw.HardwareVendorId().unwrap_or(0);
        i.pid = raw.HardwareProductId().unwrap_or(0);
    }
    i.wireless = pad.IsWireless().unwrap_or(false);
    if let Ok(rep) = pad.TryGetBatteryReport() {
        let rem = rep.RemainingCapacityInMilliwattHours().ok().and_then(|r| r.Value().ok());
        let full = rep.FullChargeCapacityInMilliwattHours().ok().and_then(|r| r.Value().ok());
        if let (Some(r), Some(f)) = (rem, full) {
            if f > 0 {
                i.battery_pct = Some((r as f32 / f as f32 * 100.0).clamp(0.0, 100.0));
            }
        }
        i.battery_status = rep.Status().ok().map(|s| match s {
            BatteryStatus::Charging => "carregando",
            BatteryStatus::Discharging => "descarregando",
            BatteryStatus::Idle => "ocioso/cheio",
            BatteryStatus::NotPresent => "sem bateria",
            _ => "desconhecido",
        });
    }
    i
}

/// Aciona os 4 motores (0..1): grave, agudo, gatilho esquerdo, gatilho direito.
/// Em apps desktop o Windows costuma só aplicar a vibração com a janela em foco.
pub fn vibrate(pad: &Gamepad, v: [f32; 4]) {
    let _ = pad.SetVibration(GamepadVibration {
        LeftMotor: v[0] as f64,
        RightMotor: v[1] as f64,
        LeftTrigger: v[2] as f64,
        RightTrigger: v[3] as f64,
    });
}
