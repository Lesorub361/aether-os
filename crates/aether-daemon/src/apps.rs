use aether_proto::{AppEntry, AppKind};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Unified application scanner: native Linux `.desktop` entries + Waydroid Android APKs.
pub fn scan_applications() -> Vec<AppEntry> {
    let mut seen = HashSet::new();
    let mut apps = builtin_apps();
    for a in &apps {
        seen.insert(a.id.clone());
    }

    let mut dirs = vec![PathBuf::from("/usr/share/applications")];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }

    for dir in dirs {
        scan_dir(&dir, &mut seen, &mut apps);
    }

    // Sort: System -> Linux -> Android, then alphabetical.
    apps.sort_by(|a, b| {
        let rank = |k: AppKind| match k {
            AppKind::System => 0,
            AppKind::Linux => 1,
            AppKind::Android => 2,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps
}

fn builtin_apps() -> Vec<AppEntry> {
    vec![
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
    ]
}

fn scan_dir(dir: &Path, seen: &mut HashSet<String>, out: &mut Vec<AppEntry>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Some(app) = parse_desktop_file(&path) else {
            continue;
        };
        if seen.insert(app.id.clone()) {
            out.push(app);
        }
    }
}

pub fn parse_desktop_file(path: &Path) -> Option<AppEntry> {
    let content = fs::read_to_string(path).ok()?;
    let stem = path.file_stem()?.to_string_lossy().into_owned();

    let mut in_entry = false;
    let mut name = None;
    let mut name_ru = None;
    let mut exec = None;
    let mut icon = None;
    let mut category = String::from("Приложения");
    let mut no_display = false;
    let mut hidden = false;
    let mut entry_type = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "Type" => entry_type = v.to_string(),
            "Name" => name = Some(v.to_string()),
            "Name[ru]" => name_ru = Some(v.to_string()),
            "Exec" => exec = Some(strip_field_codes(v)),
            "Icon" => icon = Some(v.to_string()),
            "NoDisplay" => no_display = v.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.eq_ignore_ascii_case("true"),
            "Categories" => {
                if let Some(first) = v.split(';').find(|s| !s.is_empty()) {
                    category = first.to_string();
                }
            }
            _ => {}
        }
    }

    if entry_type != "Application" || no_display || hidden {
        return None;
    }

    let exec = exec?;
    if exec.is_empty() {
        return None;
    }

    let is_android = stem.starts_with("waydroid.")
        || exec.contains("waydroid app launch")
        || exec.contains("waydroid show-full-ui");

    let kind = if is_android {
        AppKind::Android
    } else {
        AppKind::Linux
    };

    let display_name = name_ru.or(name).unwrap_or_else(|| stem.clone());
    let accent_rgb = pick_accent(&stem, kind);

    Some(AppEntry {
        id: stem,
        name: display_name,
        exec,
        icon,
        category: if is_android { "Android".into() } else { category },
        kind,
        accent_rgb,
    })
}

fn strip_field_codes(exec: &str) -> String {
    exec.split_whitespace()
        .filter(|tok| {
            !matches!(
                *tok,
                "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn pick_accent(id: &str, kind: AppKind) -> u32 {
    const PALETTE: &[u32] = &[
        0x38BDF8, 0x34D399, 0xA78BFA, 0xF97316, 0x22D3EE, 0xF43F5E, 0x60A5FA, 0x4ADE80,
    ];
    let hash = id
        .bytes()
        .fold(if kind == AppKind::Android { 3usize } else { 0usize }, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(b as usize)
        });
    PALETTE[hash % PALETTE.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_waydroid_desktop_as_android() {
        let tmp = std::env::temp_dir().join("waydroid.org.test.app.desktop");
        let mut f = fs::File::create(&tmp).unwrap();
        writeln!(
            f,
            "[Desktop Entry]\nType=Application\nName=Test APK\nExec=waydroid app launch org.test.app %U\nCategories=Android;"
        )
        .unwrap();
        let entry = parse_desktop_file(&tmp).unwrap();
        let _ = fs::remove_file(&tmp);
        assert_eq!(entry.kind, AppKind::Android);
        assert_eq!(entry.exec, "waydroid app launch org.test.app");
        assert_eq!(entry.name, "Test APK");
    }
}
