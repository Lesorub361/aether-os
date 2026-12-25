//! Safe partition inspection, vendor API-level verification, backups, file scanner,
//! and reboot controls for Redmi Note 8 Pro (`begonia`).

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Install,
    Backup,
    Wipe,
    Mounts,
    Reboot,
}

#[derive(Debug, Clone)]
pub struct FlashableFile {
    pub name: String,
    pub path: PathBuf,
    pub size_mb: u64,
    pub is_image: bool,
}

#[derive(Debug, Clone)]
pub struct PartitionInfo {
    pub name: String,
    pub dev_path: String,
    pub size_mb: u64,
    pub mounted: bool,
}

#[derive(Debug, Clone)]
pub struct RecoveryState {
    pub screen: Screen,
    pub selected: usize,
    pub device_name: String,
    pub battery_pct: u8,
    pub temp_c: f32,
    pub vendor_sdk: Option<u32>,
    pub vendor_release: Option<String>,
    pub files: Vec<FlashableFile>,
    pub partitions: Vec<PartitionInfo>,
    pub logs: Vec<String>,
    pub wipe_armed: bool,
    pub dry_run: bool,
}

impl RecoveryState {
    pub fn probe(dry_run: bool) -> Self {
        let (vendor_sdk, vendor_release) = read_vendor_version();
        let mut st = Self {
            screen: Screen::Home,
            selected: 0,
            device_name: detect_device(),
            battery_pct: read_battery_pct(),
            temp_c: read_temp_c(),
            vendor_sdk,
            vendor_release,
            files: scan_flashable_files(),
            partitions: scan_partitions(),
            logs: vec![
                "Aether Recovery v0.1.0 готова (Rust / musl ARM64)".into(),
                "Управление: тачскрин или Громкость+/- и Питание".into(),
            ],
            wipe_armed: false,
            dry_run,
        };
        if let Some(sdk) = st.vendor_sdk {
            if sdk == 29 {
                st.push_log("Проверка vendor: Android 10 (API 29) — совместимо с Droidian!");
            } else {
                st.push_log(format!(
                    "ВНИМАНИЕ: vendor API {} (ожидается API 29 / Android 10)!",
                    sdk
                ));
            }
        }
        st
    }

    pub fn demo(screen: Screen) -> Self {
        Self {
            screen,
            selected: 0,
            device_name: "begonia (MT6785)".into(),
            battery_pct: 78,
            temp_c: 30.5,
            vendor_sdk: Some(36),
            vendor_release: Some("16".into()),
            files: vec![
                FlashableFile {
                    name: "aether-os_0.1.1_arm64.deb".into(),
                    path: PathBuf::from("/sdcard/Download/aether-os_0.1.1_arm64.deb"),
                    size_mb: 1,
                    is_image: false,
                },
                FlashableFile {
                    name: "droidian-begonia-api29-next.zip".into(),
                    path: PathBuf::from("/sdcard/Download/droidian-begonia-api29-next.zip"),
                    size_mb: 1539,
                    is_image: false,
                },
                FlashableFile {
                    name: "boot.img".into(),
                    path: PathBuf::from("/sdcard/Download/boot.img"),
                    size_mb: 64,
                    is_image: true,
                },
                FlashableFile {
                    name: "vendor-miui12-api29.img".into(),
                    path: PathBuf::from("/sdcard/Download/vendor-miui12-api29.img"),
                    size_mb: 1280,
                    is_image: true,
                },
            ],
            partitions: vec![
                PartitionInfo {
                    name: "boot".into(),
                    dev_path: "/dev/block/by-name/boot".into(),
                    size_mb: 64,
                    mounted: false,
                },
                PartitionInfo {
                    name: "dtbo".into(),
                    dev_path: "/dev/block/by-name/dtbo".into(),
                    size_mb: 32,
                    mounted: false,
                },
                PartitionInfo {
                    name: "vbmeta".into(),
                    dev_path: "/dev/block/by-name/vbmeta".into(),
                    size_mb: 8,
                    mounted: false,
                },
                PartitionInfo {
                    name: "vendor".into(),
                    dev_path: "/dev/block/by-name/vendor".into(),
                    size_mb: 1536,
                    mounted: true,
                },
                PartitionInfo {
                    name: "system".into(),
                    dev_path: "/dev/block/by-name/system".into(),
                    size_mb: 3584,
                    mounted: false,
                },
                PartitionInfo {
                    name: "userdata".into(),
                    dev_path: "/dev/block/by-name/userdata".into(),
                    size_mb: 114600,
                    mounted: true,
                },
            ],
            logs: vec![
                "Aether Recovery v0.1.0 • Redmi Note 8 Pro (begonia)".into(),
                "ВНИМАНИЕ: vendor API 36 (Android 16) — для AetherOS нужен API 29!".into(),
                "Выберите действие на экране или кнопками громкости.".into(),
            ],
            wipe_armed: false,
            dry_run: true,
        }
    }

    pub fn push_log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
        if self.logs.len() > 6 {
            let drop = self.logs.len() - 6;
            self.logs.drain(0..drop);
        }
    }

    pub fn backup_partition(&mut self, part_name: &str) {
        let src = format!("/dev/block/by-name/{}", part_name);
        let out_dir = backup_dir();
        let dest = out_dir.join(format!("{}.img", part_name));
        if self.dry_run {
            self.push_log(format!("[dry-run] Бэкап {} -> {:?}", part_name, dest));
            return;
        }
        if !Path::new(&src).exists() {
            self.push_log(format!("Ошибка: раздел не найден: {}", src));
            return;
        }
        let _ = fs::create_dir_all(&out_dir);
        match copy_raw_file(Path::new(&src), &dest) {
            Ok(bytes) => self.push_log(format!(
                "Бэкап {} готов ({} MB)",
                part_name,
                bytes / (1024 * 1024)
            )),
            Err(e) => self.push_log(format!("Ошибка бэкапа {}: {}", part_name, e)),
        }
    }

    pub fn backup_all_critical(&mut self) {
        for p in ["boot", "dtbo", "vbmeta", "vendor"] {
            self.backup_partition(p);
        }
    }

    pub fn wipe_cache(&mut self) {
        if self.dry_run {
            self.push_log("[dry-run] Очистка /cache выполнена");
            return;
        }
        let _ = Command::new("sh")
            .args(["-c", "rm -rf /cache/* /data/dalvik-cache/*"])
            .status();
        self.push_log("Кэш и Dalvik очищены.");
    }

    pub fn wipe_data(&mut self) {
        if !self.wipe_armed {
            self.wipe_armed = true;
            self.push_log("Подтверждение: нажмите ещё раз для очистки /data!");
            return;
        }
        self.wipe_armed = false;
        if self.dry_run {
            self.push_log("[dry-run] Форматирование /data пропущено");
            return;
        }
        let _ = Command::new("sh")
            .args(["-c", "umount /data 2>/dev/null; mke2fs -t ext4 -F /dev/block/by-name/userdata"])
            .status();
        self.push_log("Раздел /data отформатирован в ext4.");
    }

    pub fn install_file(&mut self, idx: usize) {
        let Some(file) = self.files.get(idx).cloned() else {
            return;
        };
        if self.dry_run {
            self.push_log(format!("[dry-run] Установка {}", file.name));
            return;
        }
        if file.is_image {
            let low = file.name.to_lowercase();
            let target_part = if low.contains("boot") && !low.contains("dtbo") {
                Some("boot")
            } else if low.contains("dtbo") {
                Some("dtbo")
            } else if low.contains("vbmeta") {
                Some("vbmeta")
            } else if low.contains("vendor") {
                Some("vendor")
            } else {
                None
            };
            let Some(part) = target_part else {
                self.push_log(format!("Неизвестный раздел для образа: {}", file.name));
                return;
            };
            let dst = format!("/dev/block/by-name/{}", part);
            match copy_raw_file(&file.path, Path::new(&dst)) {
                Ok(bytes) => self.push_log(format!(
                    "Прошит {} -> {} ({} MB)",
                    file.name,
                    part,
                    bytes / (1024 * 1024)
                )),
                Err(e) => self.push_log(format!("Ошибка прошивки {}: {}", part, e)),
            }
        } else {
            self.push_log(format!("Выбран архив: {} (распакуйте через fastboot/adb)", file.name));
        }
    }

    pub fn toggle_mount(&mut self, idx: usize) {
        let Some(part) = self.partitions.get(idx).cloned() else {
            return;
        };
        let target = format!("/{}", part.name);
        if self.dry_run {
            if let Some(p) = self.partitions.get_mut(idx) {
                p.mounted = !p.mounted;
            }
            self.push_log(format!("[dry-run] Переключено монтирование {}", target));
            return;
        }
        let ok = if part.mounted {
            Command::new("umount").arg(&target).status().map(|s| s.success()).unwrap_or(false)
        } else {
            let _ = fs::create_dir_all(&target);
            Command::new("mount")
                .args([&part.dev_path, &target])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if ok {
            if let Some(p) = self.partitions.get_mut(idx) {
                p.mounted = !p.mounted;
            }
            self.push_log(format!("{} {}", target, if part.mounted { "размонтирован" } else { "смонтирован" }));
        } else {
            self.push_log(format!("Не удалось изменить {}", target));
        }
    }

    pub fn reboot(&mut self, mode: &str) {
        if self.dry_run {
            self.push_log(format!("[dry-run] Команда питания: {}", mode));
            return;
        }
        let _ = match mode {
            "system" => Command::new("reboot").status(),
            "recovery" => Command::new("reboot").arg("recovery").status(),
            "bootloader" => Command::new("reboot").arg("bootloader").status(),
            "poweroff" => Command::new("poweroff").status(),
            _ => return,
        };
    }
}

fn copy_raw_file(src: &Path, dst: &Path) -> Result<u64, String> {
    let mut input = File::open(src).map_err(|e| format!("open src: {}", e))?;
    let mut output = File::create(dst).map_err(|e| format!("open dst: {}", e))?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut total = 0u64;
    loop {
        let n = input.read(&mut buf).map_err(|e| format!("read: {}", e))?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n]).map_err(|e| format!("write: {}", e))?;
        total += n as u64;
    }
    output.sync_all().map_err(|e| format!("sync: {}", e))?;
    Ok(total)
}

fn backup_dir() -> PathBuf {
    for base in ["/external_sd", "/sdcard", "/data/media/0"] {
        if Path::new(base).exists() {
            return PathBuf::from(base).join("AetherBackup");
        }
    }
    PathBuf::from("/tmp/AetherBackup")
}

fn detect_device() -> String {
    if let Ok(prop) = fs::read_to_string("/default.prop") {
        for line in prop.lines() {
            if let Some(v) = line.strip_prefix("ro.product.device=") {
                if !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
        }
    }
    "begonia".into()
}

fn read_vendor_version() -> (Option<u32>, Option<String>) {
    let paths = ["/vendor/build.prop", "/mnt/vendor/build.prop"];
    let mut sdk = None;
    let mut rel = None;
    for p in paths {
        if let Ok(text) = fs::read_to_string(p) {
            for line in text.lines() {
                if let Some(v) = line.strip_prefix("ro.vendor.build.version.sdk=") {
                    sdk = v.trim().parse::<u32>().ok();
                } else if let Some(v) = line.strip_prefix("ro.vendor.build.version.release=") {
                    rel = Some(v.trim().to_string());
                }
            }
            if sdk.is_some() || rel.is_some() {
                break;
            }
        }
    }
    (sdk, rel)
}

fn read_battery_pct() -> u8 {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for e in entries.flatten() {
            let p = e.path();
            let kind = fs::read_to_string(p.join("type")).unwrap_or_default().trim().to_lowercase();
            if kind == "battery" {
                if let Ok(s) = fs::read_to_string(p.join("capacity")) {
                    if let Ok(v) = s.trim().parse::<u8>() {
                        return v.min(100);
                    }
                }
            }
        }
    }
    100
}

fn read_temp_c() -> f32 {
    if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
        for e in entries.flatten() {
            let p = e.path();
            let kind = fs::read_to_string(p.join("type")).unwrap_or_default().to_lowercase();
            if kind.contains("cpu") || kind.contains("soc") || kind.contains("mtk") {
                if let Ok(s) = fs::read_to_string(p.join("temp")) {
                    if let Ok(v) = s.trim().parse::<f32>() {
                        return if v > 200.0 { v / 1000.0 } else { v };
                    }
                }
            }
        }
    }
    30.0
}

fn scan_flashable_files() -> Vec<FlashableFile> {
    let mut out = Vec::new();
    let dirs = [
        "/sdcard/Download",
        "/sdcard",
        "/external_sd",
        "/data/media/0/Download",
        "/tmp",
    ];
    for d in dirs {
        let Ok(entries) = fs::read_dir(d) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let Some(ext) = path.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) else {
                continue;
            };
            if !matches!(ext.as_str(), "zip" | "img" | "deb") {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let size_mb = e.metadata().map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
            out.push(FlashableFile {
                name,
                path,
                size_mb,
                is_image: ext == "img",
            });
            if out.len() >= 12 {
                return out;
            }
        }
    }
    out
}

fn scan_partitions() -> Vec<PartitionInfo> {
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let wanted = ["boot", "dtbo", "vbmeta", "vendor", "system", "userdata", "recovery", "cache"];
    let mut out = Vec::new();
    for name in wanted {
        let dev = format!("/dev/block/by-name/{}", name);
        if !Path::new(&dev).exists() {
            continue;
        }
        let mounted = mounts.contains(&format!(" /{} ", name));
        out.push(PartitionInfo {
            name: name.to_string(),
            dev_path: dev,
            size_mb: 0,
            mounted,
        });
    }
    out
}
