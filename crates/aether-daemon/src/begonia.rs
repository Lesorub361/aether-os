use std::fs;
use std::path::Path;

/// Real sysfs paths verified on Xiaomi Redmi Note 8 Pro (`begonia`, MT6785, Halium 10).
pub const PPM_MIN_FREQ_PATH: &str = "/proc/ppm/policy/userlimit_min_cpu_freq";
pub const PPM_MAX_FREQ_PATH: &str = "/proc/ppm/policy/userlimit_max_cpu_freq";
pub const CPUFREQ_POLICY0_MAX: &str = "/sys/devices/system/cpu/cpufreq/policy0/cpuinfo_max_freq";
pub const CPUFREQ_POLICY6_MAX: &str = "/sys/devices/system/cpu/cpufreq/policy6/cpuinfo_max_freq";
pub const CPUFREQ_POLICY0_CUR: &str = "/sys/devices/system/cpu/cpufreq/policy0/scaling_cur_freq";
pub const CPUFREQ_POLICY6_CUR: &str = "/sys/devices/system/cpu/cpufreq/policy6/scaling_cur_freq";

#[derive(Debug, Clone)]
pub struct BegoniaInfo {
    pub is_begonia: bool,
    pub ppm_available: bool,
    pub little_max_khz: Option<u32>,
    pub big_max_khz: Option<u32>,
}

pub fn detect_begonia() -> BegoniaInfo {
    let dt_compat = fs::read_to_string("/proc/device-tree/compatible")
        .or_else(|_| fs::read_to_string("/sys/firmware/devicetree/base/compatible"))
        .unwrap_or_default()
        .to_lowercase();
    let hostname = fs::read_to_string("/etc/hostname")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let cmdline = fs::read_to_string("/proc/cmdline")
        .unwrap_or_default()
        .to_lowercase();

    let is_begonia = dt_compat.contains("mt6785")
        || dt_compat.contains("begonia")
        || hostname.contains("begonia")
        || cmdline.contains("begonia")
        || Path::new(PPM_MIN_FREQ_PATH).exists();

    let ppm_available = Path::new(PPM_MIN_FREQ_PATH).exists();
    let little_max_khz = read_u32(CPUFREQ_POLICY0_MAX);
    let big_max_khz = read_u32(CPUFREQ_POLICY6_MAX);

    BegoniaInfo {
        is_begonia,
        ppm_available,
        little_max_khz,
        big_max_khz,
    }
}

pub fn read_cluster_freqs_mhz() -> (Option<u32>, Option<u32>) {
    let little = read_u32(CPUFREQ_POLICY0_CUR).map(|khz| khz / 1000);
    let big = read_u32(CPUFREQ_POLICY6_CUR).map(|khz| khz / 1000);
    (little, big)
}

/// Apply MediaTek Helio G90T PPM frequency limits (`<cluster> <kHz>`, `-1` = no limit).
pub fn apply_perf_profile(info: &BegoniaInfo, profile: aether_proto::PerfProfile) -> Result<String, String> {
    if !info.ppm_available {
        return Ok(format!(
            "Профиль «{}» сохранён (PPM недоступен на этом устройстве)",
            profile.label_ru()
        ));
    }

    let (min_cmd_0, min_cmd_1, max_cmd_0, max_cmd_1) = match profile {
        aether_proto::PerfProfile::Eco => {
            let cap0 = info.little_max_khz.map(|f| (f * 7 / 10) as i64).unwrap_or(-1);
            let cap1 = info.big_max_khz.map(|f| (f * 6 / 10) as i64).unwrap_or(-1);
            (-1i64, -1i64, cap0, cap1)
        }
        aether_proto::PerfProfile::Balanced => (-1, -1, -1, -1),
        aether_proto::PerfProfile::Performance => {
            let floor0 = info.little_max_khz.map(|f| f as i64).unwrap_or(-1);
            let floor1 = info.big_max_khz.map(|f| f as i64).unwrap_or(-1);
            (floor0, floor1, -1, -1)
        }
    };

    write_ppm(PPM_MIN_FREQ_PATH, 0, min_cmd_0)?;
    write_ppm(PPM_MIN_FREQ_PATH, 1, min_cmd_1)?;
    if Path::new(PPM_MAX_FREQ_PATH).exists() {
        write_ppm(PPM_MAX_FREQ_PATH, 0, max_cmd_0)?;
        write_ppm(PPM_MAX_FREQ_PATH, 1, max_cmd_1)?;
    }

    Ok(format!("Профиль MT6785 PPM: {}", profile.label_ru()))
}

fn write_ppm(path: &str, cluster: u8, khz: i64) -> Result<(), String> {
    fs::write(path, format!("{} {}", cluster, khz))
        .map_err(|e| format!("Не удалось записать {} {}: {}", path, cluster, e))
}

fn read_u32(path: &str) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse::<u32>().ok()
}
