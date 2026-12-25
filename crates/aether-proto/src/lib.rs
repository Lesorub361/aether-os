use serde::{Deserialize, Serialize};

/// Default Unix domain socket path for `aetherd`.
pub const DEFAULT_SOCKET_NAME: &str = "aetherd.sock";

/// Resolve runtime socket path (`$XDG_RUNTIME_DIR/aetherd.sock` or `/tmp/aetherd.sock`).
pub fn default_socket_path() -> String {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return format!("{}/{}", dir.trim_end_matches('/'), DEFAULT_SOCKET_NAME);
        }
    }
    format!("/tmp/{}", DEFAULT_SOCKET_NAME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    Linux,
    Android,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: Option<String>,
    pub category: String,
    pub kind: AppKind,
    /// Accent color in `0xRRGGBB` format for crisp glass icon badges.
    pub accent_rgb: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerfProfile {
    Eco,
    Balanced,
    Performance,
}

impl PerfProfile {
    pub fn label_ru(self) -> &'static str {
        match self {
            PerfProfile::Eco => "Эконом",
            PerfProfile::Balanced => "Баланс",
            PerfProfile::Performance => "Турбо",
        }
    }

    pub fn next(self) -> Self {
        match self {
            PerfProfile::Eco => PerfProfile::Balanced,
            PerfProfile::Balanced => PerfProfile::Performance,
            PerfProfile::Performance => PerfProfile::Eco,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryState {
    pub percent: u8,
    pub charging: bool,
    pub temp_c: f32,
    pub voltage_mv: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareMetrics {
    pub cpu_percent: f32,
    pub cpu_cores: usize,
    pub little_freq_mhz: Option<u32>,
    pub big_freq_mhz: Option<u32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub zram_used_mb: u64,
    pub soc_temp_c: Option<f32>,
    pub uptime_secs: u64,
    pub is_begonia: bool,
    pub ppm_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioState {
    pub wifi_enabled: bool,
    pub wifi_ssid: Option<String>,
    pub bluetooth_enabled: bool,
    pub cellular_signal: u8, // 0..=4
    pub cellular_label: String,
    pub airplane_mode: bool,
    pub torch_enabled: bool,
    pub rotation_locked: bool,
    pub waydroid_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub body: String,
    pub time_label: String,
    pub kind: AppKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub kernel: String,
    pub time_hhmm: String,
    pub date_ru: String,
    pub brightness: u8, // 0..=100
    pub volume: u8,     // 0..=100
    pub perf_profile: PerfProfile,
    pub battery: BatteryState,
    pub metrics: HardwareMetrics,
    pub radios: RadioState,
    pub apps: Vec<AppEntry>,
    pub notifications: Vec<NotificationItem>,
}

impl SystemSnapshot {
    /// Realistic demo snapshot for preview rendering & desktop testing when no daemon runs.
    pub fn demo_begonia() -> Self {
        Self {
            hostname: "begonia".to_string(),
            os_name: "AetherOS".to_string(),
            os_version: "0.1.0".to_string(),
            kernel: "Linux 4.14 • Halium 10 • Droidian Trixie".to_string(),
            time_hhmm: "15:08".to_string(),
            date_ru: "Пятница, 25 декабря".to_string(),
            brightness: 72,
            volume: 55,
            perf_profile: PerfProfile::Balanced,
            battery: BatteryState {
                percent: 84,
                charging: false,
                temp_c: 31.4,
                voltage_mv: Some(4120),
            },
            metrics: HardwareMetrics {
                cpu_percent: 14.2,
                cpu_cores: 8,
                little_freq_mhz: Some(1200),
                big_freq_mhz: Some(1650),
                ram_used_mb: 1180,
                ram_total_mb: 5760,
                zram_used_mb: 140,
                soc_temp_c: Some(36.8),
                uptime_secs: 4920,
                is_begonia: true,
                ppm_available: true,
            },
            radios: RadioState {
                wifi_enabled: true,
                wifi_ssid: Some("Home-5G".to_string()),
                bluetooth_enabled: true,
                cellular_signal: 4,
                cellular_label: "4G".to_string(),
                airplane_mode: false,
                torch_enabled: false,
                rotation_locked: false,
                waydroid_running: true,
            },
            apps: demo_apps(),
            notifications: vec![
                NotificationItem {
                    id: 1,
                    app: "Система".to_string(),
                    title: "AetherOS запущена".to_string(),
                    body: "Rust shell: 18 MB RAM • Waydroid готов".to_string(),
                    time_label: "сейчас".to_string(),
                    kind: AppKind::System,
                },
                NotificationItem {
                    id: 2,
                    app: "Telegram".to_string(),
                    title: "Сборка begonia-os".to_string(),
                    body: "Профиль MT6785 PPM активирован".to_string(),
                    time_label: "2 мин".to_string(),
                    kind: AppKind::Android,
                },
            ],
        }
    }
}

pub fn demo_apps() -> Vec<AppEntry> {
    vec![
        AppEntry {
            id: "aether-phone".into(),
            name: "Телефон".into(),
            exec: "gnome-calls".into(),
            icon: None,
            category: "Связь".into(),
            kind: AppKind::Linux,
            accent_rgb: 0x34D399,
        },
        AppEntry {
            id: "aether-messages".into(),
            name: "Сообщения".into(),
            exec: "chatty".into(),
            icon: None,
            category: "Связь".into(),
            kind: AppKind::Linux,
            accent_rgb: 0x38BDF8,
        },
        AppEntry {
            id: "aether-browser".into(),
            name: "Браузер".into(),
            exec: "firefox".into(),
            icon: None,
            category: "Интернет".into(),
            kind: AppKind::Linux,
            accent_rgb: 0xF97316,
        },
        AppEntry {
            id: "aether-camera".into(),
            name: "Камера".into(),
            exec: "droidian-camera".into(),
            icon: None,
            category: "Медиа".into(),
            kind: AppKind::Linux,
            accent_rgb: 0xA78BFA,
        },
        AppEntry {
            id: "aether-files".into(),
            name: "Файлы".into(),
            exec: "nautilus".into(),
            icon: None,
            category: "Система".into(),
            kind: AppKind::Linux,
            accent_rgb: 0x60A5FA,
        },
        AppEntry {
            id: "aether-term".into(),
            name: "Терминал".into(),
            exec: "kgx".into(),
            icon: None,
            category: "Разработка".into(),
            kind: AppKind::Linux,
            accent_rgb: 0x2DD4BF,
        },
        AppEntry {
            id: "aether-settings".into(),
            name: "Настройки".into(),
            exec: ":settings".into(),
            icon: None,
            category: "Система".into(),
            kind: AppKind::System,
            accent_rgb: 0x94A3B8,
        },
        AppEntry {
            id: "aether-taskmgr".into(),
            name: "Диспетчер".into(),
            exec: ":monitor".into(),
            icon: None,
            category: "Система".into(),
            kind: AppKind::System,
            accent_rgb: 0x22D3EE,
        },
        AppEntry {
            id: "waydroid.org.telegram.messenger".into(),
            name: "Telegram".into(),
            exec: "waydroid app launch org.telegram.messenger".into(),
            icon: None,
            category: "Android".into(),
            kind: AppKind::Android,
            accent_rgb: 0x0EA5E9,
        },
        AppEntry {
            id: "waydroid.com.example.quantum_ide".into(),
            name: "Quantum IDE".into(),
            exec: "waydroid app launch com.example.quantum_ide".into(),
            icon: None,
            category: "Android".into(),
            kind: AppKind::Android,
            accent_rgb: 0x8B5CF6,
        },
        AppEntry {
            id: "waydroid.app.revanced.android.youtube".into(),
            name: "YouTube".into(),
            exec: "waydroid app launch app.revanced.android.youtube".into(),
            icon: None,
            category: "Android".into(),
            kind: AppKind::Android,
            accent_rgb: 0xF43F5E,
        },
        AppEntry {
            id: "aether-waydroid".into(),
            name: "Waydroid".into(),
            exec: "waydroid show-full-ui".into(),
            icon: None,
            category: "Android".into(),
            kind: AppKind::Android,
            accent_rgb: 0x4ADE80,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DaemonRequest {
    GetSnapshot,
    SetBrightness { value: u8 },
    SetVolume { value: u8 },
    SetWifi { enabled: bool },
    SetBluetooth { enabled: bool },
    SetTorch { enabled: bool },
    SetAirplane { enabled: bool },
    SetRotationLock { locked: bool },
    SetPerfProfile { profile: PerfProfile },
    SetWaydroid { running: bool },
    LaunchApp { id: String },
    DismissNotification { id: u64 },
    PowerAction { action: PowerAction },
    Ping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Suspend,
    Reboot,
    PowerOff,
    RestartShell,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DaemonResponse {
    Snapshot { data: SystemSnapshot },
    Ok { message: String },
    Pong,
    Error { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_request_json() {
        let req = DaemonRequest::SetPerfProfile {
            profile: PerfProfile::Performance,
        };
        let encoded = serde_json::to_string(&req).unwrap();
        let decoded: DaemonRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(req, decoded);
    }

    #[test]
    fn roundtrip_snapshot_json() {
        let snap = SystemSnapshot::demo_begonia();
        let encoded = serde_json::to_string(&snap).unwrap();
        let decoded: SystemSnapshot = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.hostname, "begonia");
        assert!(decoded.apps.iter().any(|a| a.kind == AppKind::Android));
        assert!(decoded.apps.iter().any(|a| a.kind == AppKind::Linux));
    }
}
