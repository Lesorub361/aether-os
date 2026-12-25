use aether_proto::PowerAction;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::metrics;

pub fn set_brightness(percent: u8) -> Result<String, String> {
    let pct = percent.clamp(1, 100);
    if let Some(dir) = metrics::find_backlight_dir() {
        let max = fs::read_to_string(dir.join("max_brightness"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(255)
            .max(1);
        let raw = ((pct as u32 * max) / 100).max(1);
        let bl_file = dir.join("brightness");
        // lm36273 on Redmi Note 8 Pro (`begonia`) sometimes skips BL_ENABLE if level stays non-zero.
        if fs::write(&bl_file, raw.to_string()).is_ok() {
            let readback = fs::read_to_string(&bl_file)
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok());
            if readback == Some(0) && raw > 0 {
                let _ = fs::write(&bl_file, "0");
                let _ = fs::write(&bl_file, raw.to_string());
            }
            return Ok(format!("Яркость: {}%", pct));
        }
    }
    if run_ok("brightnessctl", &["set", &format!("{}%", pct)]) {
        return Ok(format!("Яркость: {}%", pct));
    }
    Ok(format!("Яркость: {}% (сохранено)", pct))
}

pub fn set_volume(percent: u8) -> Result<String, String> {
    let pct = percent.min(100);
    let _ = run_ok("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", pct)])
        || run_ok("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", pct)]);
    Ok(format!("Громкость: {}%", pct))
}

pub fn set_wifi(enabled: bool) -> Result<String, String> {
    let arg = if enabled { "on" } else { "off" };
    let _ = run_ok("nmcli", &["radio", "wifi", arg]);
    Ok(format!("Wi-Fi: {}", if enabled { "вкл" } else { "выкл" }))
}

pub fn set_bluetooth(enabled: bool) -> Result<String, String> {
    let arg = if enabled { "on" } else { "off" };
    let _ = run_ok("bluetoothctl", &["power", arg]);
    Ok(format!("Bluetooth: {}", if enabled { "вкл" } else { "выкл" }))
}

pub fn set_torch(enabled: bool) -> Result<String, String> {
    let candidates = [
        "/sys/class/leds/flashlight/brightness",
        "/sys/class/leds/torch-light0/brightness",
        "/sys/class/leds/led:torch_0/brightness",
    ];
    for p in candidates {
        if Path::new(p).exists() {
            let _ = fs::write(p, if enabled { "1" } else { "0" });
            break;
        }
    }
    Ok(format!("Фонарик: {}", if enabled { "вкл" } else { "выкл" }))
}

pub fn set_waydroid(running: bool) -> Result<String, String> {
    if running {
        let _ = spawn_detached("waydroid session start");
        Ok("Waydroid запускается".into())
    } else {
        let _ = run_ok("waydroid", &["session", "stop"]);
        Ok("Waydroid остановлен".into())
    }
}

pub fn is_waydroid_running() -> bool {
    let output = Command::new("waydroid")
        .arg("status")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    if let Ok(out) = output {
        let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
        return text.contains("session:\trunning") || text.contains("session: running");
    }
    false
}

pub fn read_wifi_ssid() -> Option<String> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some(ssid) = line.strip_prefix("yes:") {
            if !ssid.is_empty() {
                return Some(ssid.to_string());
            }
        }
    }
    None
}

pub fn spawn_detached(cmd: &str) -> Result<(), String> {
    Command::new("sh")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Ошибка запуска '{}': {}", cmd, e))
}

pub fn power_action(action: PowerAction) -> Result<String, String> {
    match action {
        PowerAction::Suspend => {
            let _ = run_ok("systemctl", &["suspend"]);
            Ok("Переход в сон".into())
        }
        PowerAction::Reboot => {
            let _ = run_ok("systemctl", &["reboot"]);
            Ok("Перезагрузка".into())
        }
        PowerAction::PowerOff => {
            let _ = run_ok("systemctl", &["poweroff"]);
            Ok("Выключение".into())
        }
        PowerAction::RestartShell => {
            let _ = run_ok("systemctl", &["--user", "restart", "aether-session.service"]);
            Ok("Перезапуск оболочки".into())
        }
    }
}

fn run_ok(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
