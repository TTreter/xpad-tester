//! Acesso direto ao XInput via carregamento dinâmico da DLL.
//! Usa a função não documentada `XInputGetStateEx` (ordinal 100) para ler o botão Guide.

use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct XGamepad {
    pub buttons: u16,
    pub lt: u8,
    pub rt: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XState {
    packet: u32,
    pad: XGamepad,
    // XINPUT_STATE_EX tem um DWORD extra; sobra espaço para os dois formatos.
    _reserved: u32,
}

#[repr(C)]
struct XVibration {
    left: u16,
    right: u16,
}

#[repr(C)]
#[derive(Default)]
struct XBattery {
    kind: u8,
    level: u8,
}

type GetStateFn = unsafe extern "system" fn(u32, *mut XState) -> u32;
type SetStateFn = unsafe extern "system" fn(u32, *mut XVibration) -> u32;
type BatteryFn = unsafe extern "system" fn(u32, u8, *mut XBattery) -> u32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

pub const BATTERY_TYPE_WIRED: u8 = 1;

pub struct XInput {
    get_state: GetStateFn,
    get_state_ex: Option<GetStateFn>,
    set_state: SetStateFn,
    battery: Option<BatteryFn>,
    pub dll: &'static str,
}

impl XInput {
    pub fn load() -> Option<Self> {
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            let wide: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
            unsafe {
                let h = LoadLibraryW(wide.as_ptr());
                if h.is_null() {
                    continue;
                }
                let gs = GetProcAddress(h, c"XInputGetState".as_ptr() as *const u8);
                let ss = GetProcAddress(h, c"XInputSetState".as_ptr() as *const u8);
                if gs.is_null() || ss.is_null() {
                    continue;
                }
                let gsx = GetProcAddress(h, 100usize as *const u8);
                let bat = GetProcAddress(h, c"XInputGetBatteryInformation".as_ptr() as *const u8);
                return Some(Self {
                    get_state: std::mem::transmute::<*mut c_void, GetStateFn>(gs),
                    get_state_ex: (!gsx.is_null())
                        .then(|| std::mem::transmute::<*mut c_void, GetStateFn>(gsx)),
                    set_state: std::mem::transmute::<*mut c_void, SetStateFn>(ss),
                    battery: (!bat.is_null())
                        .then(|| std::mem::transmute::<*mut c_void, BatteryFn>(bat)),
                    dll,
                });
            }
        }
        None
    }

    pub fn has_guide(&self) -> bool {
        self.get_state_ex.is_some()
    }

    /// Retorna (número do pacote, estado) ou None se o slot estiver vazio.
    pub fn state(&self, idx: u32) -> Option<(u32, XGamepad)> {
        let mut s = XState::default();
        let f = self.get_state_ex.unwrap_or(self.get_state);
        let r = unsafe { f(idx, &mut s) };
        (r == 0).then_some((s.packet, s.pad))
    }

    pub fn set_vibration(&self, idx: u32, left: f32, right: f32) {
        let mut v = XVibration {
            left: (left.clamp(0.0, 1.0) * 65535.0) as u16,
            right: (right.clamp(0.0, 1.0) * 65535.0) as u16,
        };
        unsafe {
            (self.set_state)(idx, &mut v);
        }
    }

    /// (tipo, nível) — tipo: 1 cabo, 2 alcalina, 3 NiMH, 0xFF desconhecido; nível 0..3.
    pub fn battery(&self, idx: u32) -> Option<(u8, u8)> {
        let f = self.battery?;
        let mut b = XBattery::default();
        let r = unsafe { f(idx, 0, &mut b) };
        (r == 0 && b.kind != 0).then_some((b.kind, b.level))
    }
}
