use aether_proto::{BatteryState, HardwareMetrics};
use std::fs;
use std::path::Path;

use crate::begonia::{self, BegoniaInfo};

#[derive(Debug, Default, Clone, Copy)]
pub struct CpuSample {
    pub total: u64,
    pub idle: u64,
}

impl CpuSample {
    pub fn read() -> Option<Self> {
        let stat = fs::read_to_string("/proc/stat").ok()?;
        let line = stat.lines().next()?;
        let mut parts = line.split_whitespace();
        if parts.next()? != "cpu" {
            return None;
        }
        let nums: Vec<u64> = parts.filter_map(|p| p.parse().ok()).collect();
        if nums.len() < 4 {
            return None;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        Some(Self { total, idle })
    }

    pub fn usage_since(&self, prev: CpuSample) -> f32 {
        let d_total = self.total.saturating_sub(prev.total);
        let d_idle = self.idle.saturating_sub(prev.idle);
        if d_total == 0 {
            return 0.0;
        }
        let busy = d_total.saturating_sub(d_idle);
        ((busy as f32 / d_total as f32) * 100.0).clamp(0.0, 100.0)
    }
}

pub fn read_hardware_metrics(info: &BegoniaInfo, cpu_percent: f32) -> HardwareMetrics {
    let (ram_total_mb, ram_used_mb, zram_used_mb) = read_meminfo();
    let (little_freq_mhz, big_freq_mhz) = begonia::read_cluster_freqs_mhz();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let uptime_secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v as u64)
        .unwrap_or(0);

    HardwareMetrics {
        cpu_percent,
        cpu_cores,
        little_freq_mhz,
        big_freq_mhz,
        ram_used_mb,
        ram_total_mb,
        zram_used_mb,
        soc_temp_c: read_soc_temp(),
        uptime_secs,
        is_begonia: info.is_begonia,
        ppm_available: info.ppm_available,
    }
}

fn read_meminfo() -> (u64, u64, u64) {
    let text = match fs::read_to_string("/proc/meminfo") {
        Ok(t) => t,
        Err(_) => return (0, 0, 0),
    };
    let mut mem_total_kb = 0u64;
    let mut mem_avail_kb = 0u64;
    let mut swap_total_kb = 0u64;
    let mut swap_free_kb = 0u64;

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val = parts.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        match key {
            "MemTotal:" => mem_total_kb = val,
            "MemAvailable:" => mem_avail_kb = val,
            "SwapTotal:" => swap_total_kb = val,
            "SwapFree:" => swap_free_kb = val,
            _ => {}
        }
    }

    let used_kb = mem_total_kb.saturating_sub(mem_avail_kb);
    let zram_kb = swap_total_kb.saturating_sub(swap_free_kb);
    (mem_total_kb / 1024, used_kb / 1024, zram_kb / 1024)
}

fn read_soc_temp() -> Option<f32> {
    let entries = fs::read_dir("/sys/class/thermal").ok()?;
    let mut best: Option<f32> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let kind = fs::read_to_string(path.join("type"))
            .unwrap_or_default()
            .to_lowercase();
        let temp_raw = fs::read_to_string(path.join("temp"))
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        let Some(raw) = temp_raw else { continue };
        let c = if raw > 200.0 { raw / 1000.0 } else { raw };
        if c <= 0.0 || c > 125.0 {
            continue;
        }
        if kind.contains("cpu") || kind.contains("soc") || kind.contains("mtktscpu") {
            return Some(c);
        }
        best = Some(best.map_or(c, |prev| prev.max(c)));
    }
    best
}

pub fn read_battery() -> BatteryState {
    let root = Path::new("/sys/class/power_supply");
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            let kind = fs::read_to_string(p.join("type"))
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            if kind != "battery" {
                continue;
            }
            let percent = fs::read_to_string(p.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .unwrap_or(100)
                .min(100);
            let status = fs::read_to_string(p.join("status"))
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let charging = status == "charging" || status == "full";
            let temp_c = fs::read_to_string(p.join("temp"))
                .ok()
                .and_then(|s| s.trim().parse::<f32>().ok())
                .map(|raw| if raw > 200.0 { raw / 10.0 } else { raw })
                .unwrap_or(30.0);
            let voltage_mv = fs::read_to_string(p.join("voltage_now"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|uv| (uv / 1000) as u32);
            return BatteryState {
                percent,
                charging,
                temp_c,
                voltage_mv,
            };
        }
    }

    BatteryState {
        percent: 100,
        charging: true,
        temp_c: 29.0,
        voltage_mv: None,
    }
}

pub fn read_brightness_percent() -> Option<u8> {
    let bl_dir = find_backlight_dir()?;
    let cur = fs::read_to_string(bl_dir.join("brightness"))
        .ok()?
        .trim()
        .parse::<f32>()
        .ok()?;
    let max = fs::read_to_string(bl_dir.join("max_brightness"))
        .ok()?
        .trim()
        .parse::<f32>()
        .ok()?;
    if max <= 0.0 {
        return None;
    }
    Some(((cur / max) * 100.0).round().clamp(1.0, 100.0) as u8)
}

pub fn find_backlight_dir() -> Option<std::path::PathBuf> {
    // Redmi Note 8 Pro (`begonia`, lm36273) exposes backlight under /sys/class/leds/lcd-backlight.
    let begonia_bl = Path::new("/sys/class/leds/lcd-backlight");
    if begonia_bl.join("brightness").exists() {
        return Some(begonia_bl.to_path_buf());
    }
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    let mut dirs: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.into_iter().next()
}

pub fn read_hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "begonia".to_string())
}

pub fn read_kernel_summary() -> String {
    let rel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let short_rel = rel.split('-').next().unwrap_or(&rel);
    if Path::new("/android/vendor").exists() {
        format!("Linux {} • Halium • Droidian", short_rel)
    } else {
        format!("Linux {}", short_rel)
    }
}
