mod apps;
mod begonia;
mod controls;
mod metrics;

use aether_proto::{
    default_socket_path, AppKind, DaemonRequest, DaemonResponse, NotificationItem, PerfProfile,
    RadioState, SystemSnapshot,
};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use begonia::BegoniaInfo;
use metrics::CpuSample;

struct DaemonState {
    begonia: BegoniaInfo,
    prev_cpu: Option<CpuSample>,
    snapshot: SystemSnapshot,
}

impl DaemonState {
    fn new() -> Self {
        let info = begonia::detect_begonia();
        let prev_cpu = CpuSample::read();
        let (time_hhmm, date_ru) = format_local_clock();
        let mut apps = apps::scan_applications();
        if apps.len() <= 2 {
            apps = aether_proto::demo_apps();
        }
        let waydroid_running = controls::is_waydroid_running();
        let wifi_ssid = controls::read_wifi_ssid();
        let snapshot = SystemSnapshot {
            hostname: metrics::read_hostname(),
            os_name: "AetherOS".to_string(),
            os_version: env!("CARGO_PKG_VERSION").to_string(),
            kernel: metrics::read_kernel_summary(),
            time_hhmm,
            date_ru,
            brightness: metrics::read_brightness_percent().unwrap_or(70),
            volume: 60,
            perf_profile: PerfProfile::Balanced,
            battery: metrics::read_battery(),
            metrics: metrics::read_hardware_metrics(&info, 0.0),
            radios: RadioState {
                wifi_enabled: wifi_ssid.is_some(),
                wifi_ssid,
                bluetooth_enabled: true,
                cellular_signal: 4,
                cellular_label: if info.is_begonia { "4G" } else { "LTE" }.to_string(),
                airplane_mode: false,
                torch_enabled: false,
                rotation_locked: false,
                waydroid_running,
            },
            apps,
            notifications: vec![NotificationItem {
                id: 1,
                app: "AetherOS".into(),
                title: "Система готова".into(),
                body: if info.is_begonia {
                    "Режим MT6785 (begonia) активен".into()
                } else {
                    "Демон aetherd запущен".into()
                },
                time_label: "сейчас".into(),
                kind: AppKind::System,
            }],
        };

        Self {
            begonia: info,
            prev_cpu,
            snapshot,
        }
    }

    fn refresh_fast(&mut self) {
        let now_cpu = CpuSample::read();
        let cpu_pct = match (now_cpu, self.prev_cpu) {
            (Some(n), Some(p)) => n.usage_since(p),
            _ => 0.0,
        };
        self.prev_cpu = now_cpu;
        let (hhmm, date_ru) = format_local_clock();
        self.snapshot.time_hhmm = hhmm;
        self.snapshot.date_ru = date_ru;
        self.snapshot.battery = metrics::read_battery();
        self.snapshot.metrics = metrics::read_hardware_metrics(&self.begonia, cpu_pct);
        if let Some(bl) = metrics::read_brightness_percent() {
            self.snapshot.brightness = bl;
        }
    }

    fn refresh_slow(&mut self) {
        let scanned = apps::scan_applications();
        if scanned.len() > 2 {
            self.snapshot.apps = scanned;
        }
        self.snapshot.radios.waydroid_running = controls::is_waydroid_running();
        self.snapshot.radios.wifi_ssid = controls::read_wifi_ssid();
    }

    fn handle(&mut self, req: DaemonRequest) -> DaemonResponse {
        match req {
            DaemonRequest::Ping => DaemonResponse::Pong,
            DaemonRequest::GetSnapshot => {
                self.refresh_fast();
                DaemonResponse::Snapshot {
                    data: self.snapshot.clone(),
                }
            }
            DaemonRequest::SetBrightness { value } => {
                self.snapshot.brightness = value.clamp(1, 100);
                to_resp(controls::set_brightness(self.snapshot.brightness))
            }
            DaemonRequest::SetVolume { value } => {
                self.snapshot.volume = value.min(100);
                to_resp(controls::set_volume(self.snapshot.volume))
            }
            DaemonRequest::SetWifi { enabled } => {
                self.snapshot.radios.wifi_enabled = enabled;
                to_resp(controls::set_wifi(enabled))
            }
            DaemonRequest::SetBluetooth { enabled } => {
                self.snapshot.radios.bluetooth_enabled = enabled;
                to_resp(controls::set_bluetooth(enabled))
            }
            DaemonRequest::SetTorch { enabled } => {
                self.snapshot.radios.torch_enabled = enabled;
                to_resp(controls::set_torch(enabled))
            }
            DaemonRequest::SetAirplane { enabled } => {
                self.snapshot.radios.airplane_mode = enabled;
                if enabled {
                    let _ = controls::set_wifi(false);
                    let _ = controls::set_bluetooth(false);
                    self.snapshot.radios.wifi_enabled = false;
                    self.snapshot.radios.bluetooth_enabled = false;
                }
                DaemonResponse::Ok {
                    message: format!("Авиарежим: {}", if enabled { "вкл" } else { "выкл" }),
                }
            }
            DaemonRequest::SetRotationLock { locked } => {
                self.snapshot.radios.rotation_locked = locked;
                DaemonResponse::Ok {
                    message: format!("Поворот: {}", if locked { "блок" } else { "авто" }),
                }
            }
            DaemonRequest::SetPerfProfile { profile } => {
                self.snapshot.perf_profile = profile;
                to_resp(begonia::apply_perf_profile(&self.begonia, profile))
            }
            DaemonRequest::SetWaydroid { running } => {
                self.snapshot.radios.waydroid_running = running;
                to_resp(controls::set_waydroid(running))
            }
            DaemonRequest::LaunchApp { id } => {
                if let Some(app) = self.snapshot.apps.iter().find(|a| a.id == id) {
                    if app.exec.starts_with(':') {
                        return DaemonResponse::Ok {
                            message: format!("Встроенное приложение: {}", app.name),
                        };
                    }
                    to_resp(
                        controls::spawn_detached(&app.exec)
                            .map(|_| format!("Запуск: {}", app.name)),
                    )
                } else {
                    DaemonResponse::Error {
                        message: format!("Приложение не найдено: {}", id),
                    }
                }
            }
            DaemonRequest::DismissNotification { id } => {
                self.snapshot.notifications.retain(|n| n.id != id);
                DaemonResponse::Ok {
                    message: "Уведомление скрыто".into(),
                }
            }
            DaemonRequest::PowerAction { action } => to_resp(controls::power_action(action)),
        }
    }
}

fn to_resp(res: Result<String, String>) -> DaemonResponse {
    match res {
        Ok(message) => DaemonResponse::Ok { message },
        Err(message) => DaemonResponse::Error { message },
    }
}

fn handle_client(stream: UnixStream, state: Arc<Mutex<DaemonState>>) {
    let reader_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut writer = stream;
    for line in BufReader::new(reader_stream).lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<DaemonRequest>(&line) {
            Ok(req) => match state.lock() {
                Ok(mut guard) => guard.handle(req),
                Err(_) => DaemonResponse::Error {
                    message: "state lock poisoned".into(),
                },
            },
            Err(e) => DaemonResponse::Error {
                message: format!("invalid json: {}", e),
            },
        };
        if let Ok(mut json) = serde_json::to_string(&resp) {
            json.push('\n');
            if writer.write_all(json.as_bytes()).is_err() {
                break;
            }
        }
    }
}

/// Simple UTC/local clock formatter without adding `chrono` bloat.
fn format_local_clock() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let (year, month, day) = civil_from_days(days);
    let month_ru = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ][(month.saturating_sub(1) as usize).min(11)];
    let weekday_ru = ["Четверг", "Пятница", "Суббота", "Воскресенье", "Понедельник", "Вторник", "Среда"]
        [(days.rem_euclid(7)) as usize];
    (
        format!("{:02}:{:02}", hour, min),
        format!("{}, {} {} {}", weekday_ru, day, month_ru, year),
    )
}

/// Howard Hinnant's days-since-epoch -> civil calendar date.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--once") {
        let mut st = DaemonState::new();
        st.refresh_fast();
        println!(
            "{}",
            serde_json::to_string_pretty(&st.snapshot).unwrap_or_default()
        );
        return;
    }

    let sock_path = default_socket_path();
    let _ = fs::remove_file(&sock_path);
    let listener = match UnixListener::bind(&sock_path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[aetherd] bind {} failed: {}", sock_path, e);
            std::process::exit(1);
        }
    };
    eprintln!("[aetherd] listening on {}", sock_path);

    let state = Arc::new(Mutex::new(DaemonState::new()));
    let poll_state = Arc::clone(&state);
    thread::spawn(move || {
        let mut ticks = 0u64;
        loop {
            thread::sleep(Duration::from_secs(2));
            ticks += 1;
            if let Ok(mut guard) = poll_state.lock() {
                guard.refresh_fast();
                if ticks % 15 == 0 {
                    guard.refresh_slow();
                }
            }
        }
    });

    for stream in listener.incoming().flatten() {
        let st = Arc::clone(&state);
        thread::spawn(move || handle_client(stream, st));
    }
}
