mod fb;
mod input;
mod system;
mod ui;

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use std::thread;
use std::time::Duration;
use tiny_skia::Pixmap;

use fb::Framebuffer;
use input::{InputHub, RecoveryInput};
use system::{RecoveryState, Screen};
use ui::{FontPack, HitBox, UiAction, SCREEN_H, SCREEN_W};

fn save_png(pixmap: &Pixmap, path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("create {:?}: {}", path, e))?;
    let mut enc = png::Encoder::new(BufWriter::new(file), pixmap.width(), pixmap.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| format!("png header: {}", e))?;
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

fn render_previews(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let fonts = FontPack::load()?;
    for (name, scr) in [
        ("recovery_home.png", Screen::Home),
        ("recovery_install.png", Screen::Install),
        ("recovery_backup.png", Screen::Backup),
    ] {
        let mut pm = Pixmap::new(SCREEN_W, SCREEN_H).ok_or("pixmap alloc failed")?;
        let st = RecoveryState::demo(scr);
        let _ = ui::render(&mut pm, &fonts, &st);
        let dest = dir.join(name);
        save_png(&pm, &dest)?;
        println!("rendered {:?}", dest);
    }
    Ok(())
}

fn apply(st: &mut RecoveryState, action: UiAction) {
    match action {
        UiAction::GoScreen(s) => {
            st.screen = s;
            st.selected = 0;
            st.wipe_armed = false;
        }
        UiAction::InstallFile(i) => st.install_file(i),
        UiAction::BackupAll => st.backup_all_critical(),
        UiAction::BackupOne(p) => st.backup_partition(&p),
        UiAction::WipeCache => st.wipe_cache(),
        UiAction::WipeData => st.wipe_data(),
        UiAction::ToggleMount(i) => st.toggle_mount(i),
        UiAction::Reboot(m) => st.reboot(m),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--preview") {
        let dir = args.get(pos + 1).map(String::as_str).unwrap_or("previews");
        if let Err(e) = render_previews(Path::new(dir)) {
            eprintln!("[aether-recovery] preview error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    let dry_run = args.iter().any(|a| a == "--dry-run");
    let fonts = match FontPack::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[aether-recovery] {}", e);
            std::process::exit(1);
        }
    };
    let mut fb = match Framebuffer::open() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[aether-recovery] {}", e);
            std::process::exit(1);
        }
    };
    let mut inputs = InputHub::open_all(SCREEN_W as f32, SCREEN_H as f32);
    let mut st = RecoveryState::probe(dry_run);
    let mut pm = Pixmap::new(SCREEN_W, SCREEN_H).expect("pixmap");
    let mut hits: Vec<HitBox> = Vec::new();
    let mut dirty = true;

    loop {
        if dirty {
            hits = ui::render(&mut pm, &fonts, &st);
            fb.present(&pm);
            dirty = false;
        }
        for ev in inputs.poll() {
            match ev {
                RecoveryInput::Up => {
                    st.selected = st.selected.saturating_sub(1);
                    dirty = true;
                }
                RecoveryInput::Down => {
                    if !hits.is_empty() {
                        st.selected = (st.selected + 1) % hits.len();
                    }
                    dirty = true;
                }
                RecoveryInput::Select => {
                    if let Some(hb) = hits.get(st.selected).cloned() {
                        apply(&mut st, hb.action);
                        dirty = true;
                    }
                }
                RecoveryInput::Tap { x, y } => {
                    if let Some(hb) = hits.iter().rev().find(|h| h.contains(x, y)).cloned() {
                        apply(&mut st, hb.action);
                        dirty = true;
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(24));
    }
}
