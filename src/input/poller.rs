//! Thread de leitura: consulta o controle em ~1 kHz e alimenta o [`Shared`].

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Gaming::Input::Gamepad;

use super::{wgi, xinput, Sample, Shared, SlotStatus, HISTORY_SECS};
use crate::analysis::Stats;

/// Intervalo das tarefas lentas (slots conectados, bateria, WGI).
const SLOW_EVERY: Duration = Duration::from_millis(500);

pub fn spawn(shared: Arc<Mutex<Shared>>) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("xpad-poller".into())
        .spawn(move || run(shared))
        .expect("falha ao criar thread de leitura")
}

fn stop_vibration(xi: &xinput::XInput, mapped: &Option<Gamepad>, slot: usize) {
    if let Some(p) = mapped {
        wgi::vibrate(p, [0.0; 4]);
    }
    if slot < 4 {
        xi.set_vibration(slot as u32, 0.0, 0.0);
    }
}

fn run(shared: Arc<Mutex<Shared>>) {
    wgi::init();
    let Some(xi) = xinput::XInput::load() else {
        shared.lock().unwrap().xinput_failed = true;
        return;
    };
    let start = {
        let mut s = shared.lock().unwrap();
        s.xinput_dll = Some(xi.dll);
        s.has_guide = xi.has_guide();
        s.start
    };

    let mut selected = usize::MAX;
    let mut last_slow = Instant::now() - Duration::from_secs(10);
    let mut last_packet: Option<u32> = None;
    // Gamepad do WGI que corresponde ao slot XInput selecionado (se houver).
    let mut mapped: Option<Gamepad> = None;
    // Último comando de vibração enviado (-1 força reenviar).
    let mut applied_vib = [-1.0f32; 4];
    let mut rate_t0 = Instant::now();
    let (mut changes, mut polls) = (0u32, 0u32);

    loop {
        let now = Instant::now();

        // 1. Comandos vindos da interface.
        let (sel, vib, reset, quit) = {
            let mut s = shared.lock().unwrap();
            let r = s.reset_stats;
            s.reset_stats = false;
            (s.selected.min(3), s.vibration, r, s.quit)
        };
        if quit {
            stop_vibration(&xi, &mapped, selected);
            break;
        }
        if sel != selected || reset {
            if sel != selected {
                stop_vibration(&xi, &mapped, selected);
                selected = sel;
                last_slow = now - Duration::from_secs(10);
            }
            last_packet = None;
            applied_vib = [-1.0; 4];
            let mut s = shared.lock().unwrap();
            s.history.clear();
            s.stats = Stats::default();
            s.current = None;
        }

        // 2. Tarefas lentas: slots conectados, bateria e informações do WGI.
        if now.duration_since(last_slow) >= SLOW_EVERY {
            last_slow = now;
            let mut slots = [SlotStatus::default(); 4];
            for (i, slot) in slots.iter_mut().enumerate() {
                slot.connected = xi.state(i as u32).is_some();
                if slot.connected {
                    slot.battery = xi.battery(i as u32);
                }
            }
            let pads = wgi::gamepads();
            // Heurística: o k-ésimo slot XInput conectado corresponde ao k-ésimo gamepad do WGI
            // (os dois seguem a ordem de conexão). Pode errar com vários controles ligados.
            let k = (0..selected).filter(|&i| slots[i].connected).count();
            mapped = if slots[selected].connected { pads.get(k).cloned() } else { None };
            let info = mapped.as_ref().map(wgi::info);
            applied_vib = [-1.0; 4];
            let mut s = shared.lock().unwrap();
            s.slots = slots;
            s.wgi = info;
            s.wgi_count = pads.len();
            s.vib_trigger_supported = mapped.is_some();
        }

        // 3. Leitura do slot selecionado.
        polls += 1;
        let state = xi.state(selected as u32);
        {
            let mut s = shared.lock().unwrap();
            match state {
                Some((packet, pad)) => {
                    let t = now.duration_since(start).as_secs_f64();
                    let sample = Sample::from_pad(t, &pad);
                    // O número do pacote só muda quando o estado muda: grava só as mudanças.
                    if last_packet != Some(packet) {
                        last_packet = Some(packet);
                        changes += 1;
                        s.history.push_back(sample);
                        while s.history.front().is_some_and(|f| f.t < t - HISTORY_SECS) {
                            s.history.pop_front();
                        }
                    }
                    s.current = Some(sample);
                    s.stats.update(&sample, now);
                }
                None => {
                    s.current = None;
                    last_packet = None;
                }
            }
            let el = now.duration_since(rate_t0).as_secs_f32();
            if el >= 1.0 {
                s.updates_per_sec = changes as f32 / el;
                s.poll_hz = polls as f32 / el;
                changes = 0;
                polls = 0;
                rate_t0 = now;
            }
        }

        // 4. Vibração: só envia quando muda.
        if vib != applied_vib {
            match &mapped {
                Some(p) => wgi::vibrate(p, vib),
                None => xi.set_vibration(selected as u32, vib[0], vib[1]),
            }
            applied_vib = vib;
        }

        std::thread::sleep(Duration::from_millis(1));
    }
}
