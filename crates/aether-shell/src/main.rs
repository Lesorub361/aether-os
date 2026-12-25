mod canvas;
mod font;
mod icons;
mod ipc;
mod render;
mod state;
mod theme;

#[cfg(feature = "wayland")]
mod wayland;

use aether_proto::{DaemonRequest, DaemonResponse, SystemSnapshot};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use tiny_skia::Pixmap;

use font::FontPack;
use ipc::DaemonClient;
use state::{HitAction, Screen, ShellState};
use theme::{SCREEN_H, SCREEN_W};

pub fn apply_action(state: &mut ShellState, daemon: &DaemonClient, action: HitAction) {
    match action {
        HitAction::Unlock => {
            state.toast = None;
            state.set_screen(Screen::Home);
        }
        HitAction::OpenScreen(scr) => {
            state.toast = None;
            state.set_screen(scr);
        }
        HitAction::LaunchApp(id) => {
            let resp = daemon.send(&DaemonRequest::LaunchApp { id });
            state.set_toast(format_resp(resp, "Запуск приложения"));
        }
        HitAction::ToggleWifi => {
            let next = !state.snapshot.radios.wifi_enabled;
            state.snapshot.radios.wifi_enabled = next;
            let resp = daemon.send(&DaemonRequest::SetWifi { enabled: next });
            state.set_toast(format_resp(resp, if next { "Wi-Fi включён" } else { "Wi-Fi выключен" }));
        }
        HitAction::ToggleBluetooth => {
            let next = !state.snapshot.radios.bluetooth_enabled;
            state.snapshot.radios.bluetooth_enabled = next;
            let resp = daemon.send(&DaemonRequest::SetBluetooth { enabled: next });
            state.set_toast(format_resp(resp, if next { "Bluetooth включён" } else { "Bluetooth выключен" }));
        }
        HitAction::ToggleTorch => {
            let next = !state.snapshot.radios.torch_enabled;
            state.snapshot.radios.torch_enabled = next;
            let resp = daemon.send(&DaemonRequest::SetTorch { enabled: next });
            state.set_toast(format_resp(resp, if next { "Фонарик включён" } else { "Фонарик выключен" }));
        }
        HitAction::ToggleAirplane => {
            let next = !state.snapshot.radios.airplane_mode;
            state.snapshot.radios.airplane_mode = next;
            let resp = daemon.send(&DaemonRequest::SetAirplane { enabled: next });
            state.set_toast(format_resp(resp, if next { "Авиарежим включён" } else { "Авиарежим выключен" }));
        }
        HitAction::ToggleRotationLock => {
            let next = !state.snapshot.radios.rotation_locked;
            state.snapshot.radios.rotation_locked = next;
            let resp = daemon.send(&DaemonRequest::SetRotationLock { locked: next });
            state.set_toast(format_resp(resp, if next { "Поворот заблокирован" } else { "Автоповорот включён" }));
        }
        HitAction::ToggleWaydroid => {
            let next = !state.snapshot.radios.waydroid_running;
            state.snapshot.radios.waydroid_running = next;
            let resp = daemon.send(&DaemonRequest::SetWaydroid { running: next });
            state.set_toast(format_resp(resp, if next { "Waydroid запускается" } else { "Waydroid остановлен" }));
        }
        HitAction::CyclePerfProfile => {
            let next = state.snapshot.perf_profile.next();
            state.snapshot.perf_profile = next;
            let resp = daemon.send(&DaemonRequest::SetPerfProfile { profile: next });
            state.set_toast(format_resp(resp, next.label_ru()));
        }
        HitAction::SetPerfProfile(profile) => {
            state.snapshot.perf_profile = profile;
            let resp = daemon.send(&DaemonRequest::SetPerfProfile { profile });
            state.set_toast(format_resp(resp, profile.label_ru()));
        }
        HitAction::SetBrightness(value) => {
            state.snapshot.brightness = value;
            let _ = daemon.send(&DaemonRequest::SetBrightness { value });
            state.set_toast(format!("Яркость: {}%", value));
        }
        HitAction::SetVolume(value) => {
            state.snapshot.volume = value;
            let _ = daemon.send(&DaemonRequest::SetVolume { value });
            state.set_toast(format!("Громкость: {}%", value));
        }
        HitAction::DismissNotification(id) => {
            state.snapshot.notifications.retain(|n| n.id != id);
            let _ = daemon.send(&DaemonRequest::DismissNotification { id });
            state.dirty = true;
        }
        HitAction::Power(action) => {
            let resp = daemon.send(&DaemonRequest::PowerAction { action });
            state.set_toast(format_resp(resp, "Команда питания отправлена"));
        }
    }
}

fn format_resp(resp: Option<DaemonResponse>, fallback: &str) -> String {
    match resp {
        Some(DaemonResponse::Ok { message }) => message,
        Some(DaemonResponse::Error { message }) => format!("Ошибка: {}", message),
        _ => fallback.to_string(),
    }
}

fn save_png(pixmap: &Pixmap, path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("create {:?}: {}", path, e))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), pixmap.width(), pixmap.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| format!("png header: {}", e))?;

    // Un-premultiply RGBA for crisp PNG output.
    let src = pixmap.data();
    let mut out = vec![0u8; src.len()];
    for (d, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = s[3];
        if a == 0 {
            continue;
        }
        let af = a as f32 / 255.0;
        d[0] = ((s[0] as f32 / af).clamp(0.0, 255.0)) as u8;
        d[1] = ((s[1] as f32 / af).clamp(0.0, 255.0)) as u8;
        d[2] = ((s[2] as f32 / af).clamp(0.0, 255.0)) as u8;
        d[3] = a;
    }
    writer.write_image_data(&out).map_err(|e| format!("png write: {}", e))
}

fn render_previews(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {:?}: {}", out_dir, e))?;
    let fonts = FontPack::load_system()?;
    let daemon = DaemonClient::new();
    let snap = daemon
        .send(&DaemonRequest::GetSnapshot)
        .and_then(|r| match r {
            DaemonResponse::Snapshot { data } => Some(data),
            _ => None,
        })
        .unwrap_or_else(SystemSnapshot::demo_begonia);

    let screens = [
        ("lock.png", Screen::Lock),
        ("home.png", Screen::Home),
        ("control_center.png", Screen::ControlCenter),
        ("settings.png", Screen::Settings),
    ];

    for (name, screen) in screens {
        let mut pixmap = Pixmap::new(SCREEN_W, SCREEN_H).ok_or("pixmap alloc failed")?;
        let mut st = ShellState::new(snap.clone(), screen);
        render::render_shell(&mut pixmap, &fonts, &mut st);
        let dest = out_dir.join(name);
        save_png(&pixmap, &dest)?;
        println!("rendered {:?}", dest);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--preview") {
        let dir = args.get(pos + 1).map(String::as_str).unwrap_or("previews");
        if let Err(e) = render_previews(Path::new(dir)) {
            eprintln!("[aether-shell] preview error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    let initial_screen = if args.iter().any(|a| a == "--home") {
        Screen::Home
    } else {
        Screen::Lock
    };

    #[cfg(feature = "wayland")]
    {
        if let Err(e) = wayland::run_wayland(initial_screen) {
            eprintln!("[aether-shell] wayland error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    #[cfg(not(feature = "wayland"))]
    {
        eprintln!(
            "[aether-shell] compiled without `wayland` feature.\n\
             Use `--preview <dir>` to render 1080x2340 PNG previews, or build with `--features wayland`."
        );
        let _ = initial_screen;
        std::process::exit(2);
    }
}
