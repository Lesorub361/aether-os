//! AetherOS-styled frosted-glass mobile recovery UI (`1080×2340`, pure Rust `tiny-skia` + `ab_glyph`).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::fs;
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point,
    RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

use crate::system::{RecoveryState, Screen};

pub const SCREEN_W: u32 = 1080;
pub const SCREEN_H: u32 = 2340;

#[derive(Debug, Clone)]
pub enum UiAction {
    GoScreen(Screen),
    InstallFile(usize),
    BackupAll,
    BackupOne(String),
    WipeCache,
    WipeData,
    ToggleMount(usize),
    Reboot(&'static str),
}

#[derive(Debug, Clone)]
pub struct HitBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: UiAction,
}

impl HitBox {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct FontPack {
    regular: Vec<u8>,
    bold: Vec<u8>,
}

impl FontPack {
    pub fn load() -> Result<Self, String> {
        let regs = [
            "/fonts/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/system/fonts/Roboto-Regular.ttf",
        ];
        let bolds = [
            "/fonts/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/system/fonts/Roboto-Bold.ttf",
        ];
        let regular = regs
            .iter()
            .find_map(|p| fs::read(p).ok().filter(|b| FontRef::try_from_slice(b).is_ok()))
            .ok_or_else(|| "TTF font not found".to_string())?;
        let bold = bolds
            .iter()
            .find_map(|p| fs::read(p).ok().filter(|b| FontRef::try_from_slice(b).is_ok()))
            .unwrap_or_else(|| regular.clone());
        Ok(Self { regular, bold })
    }

    fn text(&self, pm: &mut Pixmap, s: &str, x: f32, y: f32, px: f32, c: Color, bold: bool) {
        let font = FontRef::try_from_slice(if bold { &self.bold } else { &self.regular }).unwrap();
        let scaled = font.as_scaled(PxScale::from(px));
        let (pw, ph) = (pm.width() as i32, pm.height() as i32);
        let data = pm.data_mut();
        let (cr, cg, cb, ca) = (c.red(), c.green(), c.blue(), c.alpha());
        let mut cx = x;
        let mut prev = None;
        for ch in s.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                cx += scaled.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(PxScale::from(px), ab_glyph::point(cx, y));
            if let Some(og) = font.outline_glyph(glyph) {
                let b = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let px_x = b.min.x as i32 + gx as i32;
                    let px_y = b.min.y as i32 + gy as i32;
                    if px_x < 0 || px_y < 0 || px_x >= pw || px_y >= ph {
                        return;
                    }
                    let sa = (cov * ca).clamp(0.0, 1.0);
                    if sa <= 0.002 {
                        return;
                    }
                    let i = ((px_y * pw + px_x) * 4) as usize;
                    let ia = 1.0 - sa;
                    data[i] = ((cr * sa + (data[i] as f32 / 255.0) * ia) * 255.0) as u8;
                    data[i + 1] = ((cg * sa + (data[i + 1] as f32 / 255.0) * ia) * 255.0) as u8;
                    data[i + 2] = ((cb * sa + (data[i + 2] as f32 / 255.0) * ia) * 255.0) as u8;
                    data[i + 3] = ((sa + (data[i + 3] as f32 / 255.0) * ia) * 255.0).min(255.0) as u8;
                });
            }
            cx += scaled.h_advance(gid);
            prev = Some(gid);
        }
    }

    fn width(&self, s: &str, px: f32, bold: bool) -> f32 {
        let font = FontRef::try_from_slice(if bold { &self.bold } else { &self.regular }).unwrap();
        let scaled = font.as_scaled(PxScale::from(px));
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            w += scaled.h_advance(gid);
            prev = Some(gid);
        }
        w
    }

    fn center(&self, pm: &mut Pixmap, s: &str, cx: f32, y: f32, px: f32, c: Color, bold: bool) {
        let w = self.width(s, px, bold);
        self.text(pm, s, cx - w * 0.5, y, px, c, bold);
    }

    fn right(&self, pm: &mut Pixmap, s: &str, rx: f32, y: f32, px: f32, c: Color, bold: bool) {
        let w = self.width(s, px, bold);
        self.text(pm, s, rx - w, y, px, c, bold);
    }
}

pub fn render(pm: &mut Pixmap, fonts: &FontPack, st: &RecoveryState) -> Vec<HitBox> {
    let mut hits = Vec::new();
    draw_bg(pm);

    let txt = Color::from_rgba8(244, 247, 255, 255);
    let sub = Color::from_rgba8(164, 176, 205, 255);
    let cyan = Color::from_rgba8(34, 211, 238, 255);
    let emerald = Color::from_rgba8(52, 211, 153, 255);
    let amber = Color::from_rgba8(251, 191, 36, 255);
    let rose = Color::from_rgba8(244, 63, 94, 255);
    let indigo = Color::from_rgba8(99, 102, 241, 255);

    // Top status bar.
    fonts.text(pm, "AETHER RECOVERY", 58.0, 74.0, 26.0, cyan, true);
    fonts.right(
        pm,
        &format!("{}%  •  {:.0}°C", st.battery_pct, st.temp_c),
        SCREEN_W as f32 - 58.0,
        74.0,
        26.0,
        txt,
        true,
    );

    // Header card.
    draw_card(pm, 48.0, 122.0, SCREEN_W as f32 - 96.0, 174.0, 38.0, Color::from_rgba8(20, 26, 48, 205), Color::from_rgba8(255, 255, 255, 42));
    fill_grad(pm, 82.0, 156.0, 106.0, 106.0, 30.0, indigo, cyan);
    fonts.center(pm, "R", 135.0, 229.0, 58.0, txt, true);
    fonts.text(pm, "Aether Recovery 0.2.1", 218.0, 200.0, 38.0, txt, true);
    fonts.text(pm, &format!("Rust musl  •  {}", st.device_name), 218.0, 244.0, 24.0, sub, false);
    if st.screen != Screen::Home {
        draw_card(pm, SCREEN_W as f32 - 220.0, 168.0, 146.0, 78.0, 39.0, Color::from_rgba8(255, 255, 255, 24), Color::from_rgba8(255, 255, 255, 50));
        fonts.center(pm, "Назад", SCREEN_W as f32 - 147.0, 217.0, 24.0, txt, true);
        hits.push(HitBox {
            x: SCREEN_W as f32 - 220.0,
            y: 168.0,
            w: 146.0,
            h: 78.0,
            action: UiAction::GoScreen(Screen::Home),
        });
    }

    // Vendor SDK safety banner (catches Android 16 vs api29 mismatch BEFORE bricking!).
    if let Some(sdk) = st.vendor_sdk {
        let ok = sdk == 29;
        let col = if ok { emerald } else { amber };
        let fill = if ok {
            Color::from_rgba8(16, 185, 129, 36)
        } else {
            Color::from_rgba8(245, 158, 11, 42)
        };
        draw_card(pm, 48.0, 326.0, SCREEN_W as f32 - 96.0, 92.0, 28.0, fill, col);
        let msg = if ok {
            "Vendor: Android 10 (API 29) — совместимо с AetherOS"
        } else {
            "Внимание: Vendor не API 29! Для Droidian нужен Android 10"
        };
        fonts.center(pm, msg, SCREEN_W as f32 * 0.5, 381.0, 24.0, col, true);
    }

    // Main screen body.
    match st.screen {
        Screen::Home => {
            let tiles = [
                ("Установить", "ZIP / IMG / DEB", cyan, UiAction::GoScreen(Screen::Install)),
                ("Очистка", "Cache / Data", rose, UiAction::GoScreen(Screen::Wipe)),
                ("Бэкап", "boot • vendor • dtbo", emerald, UiAction::GoScreen(Screen::Backup)),
                ("Разделы", "Mount / Проверка", indigo, UiAction::GoScreen(Screen::Mounts)),
                ("Питание", "Система / Fastboot", amber, UiAction::GoScreen(Screen::Reboot)),
                ("Быстрый бэкап", "Сохранить критичные", cyan, UiAction::BackupAll),
            ];
            let gap = 28.0;
            let tw = (SCREEN_W as f32 - 96.0 - gap) * 0.5;
            let th = 278.0;
            for (i, (title, desc, acc, action)) in tiles.into_iter().enumerate() {
                let col = i % 2;
                let row = i / 2;
                let x = 48.0 + col as f32 * (tw + gap);
                let y = 468.0 + row as f32 * (th + 30.0);
                let selected = st.selected == i;
                draw_card(
                    pm,
                    x,
                    y,
                    tw,
                    th,
                    40.0,
                    if selected { Color::from_rgba8(40, 52, 92, 220) } else { Color::from_rgba8(20, 26, 48, 190) },
                    if selected { acc } else { Color::from_rgba8(255, 255, 255, 42) },
                );
                fill_circle(pm, x + 76.0, y + 84.0, 38.0, with_alpha(acc, 0.22));
                stroke_circle(pm, x + 76.0, y + 84.0, 38.0, 3.0, acc);
                fonts.center(pm, title.chars().next().unwrap_or('A').to_string().as_str(), x + 76.0, y + 98.0, 34.0, acc, true);
                fonts.text(pm, title, x + 40.0, y + 190.0, 34.0, txt, true);
                fonts.text(pm, desc, x + 40.0, y + 234.0, 23.0, sub, false);
                hits.push(HitBox { x, y, w: tw, h: th, action });
            }
        }
        Screen::Install => {
            fonts.text(pm, "ФАЙЛЫ ДЛЯ УСТАНОВКИ", 60.0, 486.0, 22.0, sub, true);
            if st.files.is_empty() {
                draw_card(pm, 48.0, 520.0, SCREEN_W as f32 - 96.0, 180.0, 34.0, Color::from_rgba8(20, 26, 48, 190), Color::from_rgba8(255, 255, 255, 36));
                fonts.center(pm, "Нет .zip / .img / .deb в Download или SD", SCREEN_W as f32 * 0.5, 620.0, 26.0, sub, false);
            } else {
                for (i, f) in st.files.iter().take(6).enumerate() {
                    let y = 520.0 + i as f32 * 144.0;
                    let acc = if f.is_image { amber } else { cyan };
                    draw_card(
                        pm,
                        48.0,
                        y,
                        SCREEN_W as f32 - 96.0,
                        124.0,
                        30.0,
                        Color::from_rgba8(20, 26, 48, 195),
                        if st.selected == i { acc } else { Color::from_rgba8(255, 255, 255, 36) },
                    );
                    fonts.text(pm, &f.name, 86.0, y + 54.0, 28.0, txt, true);
                    fonts.text(pm, &format!("{} MB  •  {}", f.size_mb, if f.is_image { "IMG" } else { "ZIP/DEB" }), 86.0, y + 96.0, 22.0, acc, false);
                    hits.push(HitBox {
                        x: 48.0,
                        y,
                        w: SCREEN_W as f32 - 96.0,
                        h: 124.0,
                        action: UiAction::InstallFile(i),
                    });
                }
            }
        }
        Screen::Backup => {
            fonts.text(pm, "РЕЗЕРВНОЕ КОПИРОВАНИЕ", 60.0, 486.0, 22.0, sub, true);
            let items = [
                ("Сохранить всё (boot, dtbo, vbmeta, vendor)", emerald, UiAction::BackupAll),
                ("boot.img (ядро)", cyan, UiAction::BackupOne("boot".into())),
                ("vendor.img (драйверы)", amber, UiAction::BackupOne("vendor".into())),
                ("dtbo.img + vbmeta.img", indigo, UiAction::BackupOne("dtbo".into())),
            ];
            for (i, (label, acc, action)) in items.into_iter().enumerate() {
                let y = 520.0 + i as f32 * 148.0;
                draw_card(pm, 48.0, y, SCREEN_W as f32 - 96.0, 126.0, 32.0, Color::from_rgba8(20, 26, 48, 195), if st.selected == i { acc } else { Color::from_rgba8(255, 255, 255, 38) });
                fonts.text(pm, label, 88.0, y + 73.0, 28.0, txt, true);
                hits.push(HitBox {
                    x: 48.0,
                    y,
                    w: SCREEN_W as f32 - 96.0,
                    h: 126.0,
                    action,
                });
            }
        }
        Screen::Wipe => {
            fonts.text(pm, "ОЧИСТКА РАЗДЕЛОВ", 60.0, 486.0, 22.0, sub, true);
            draw_card(pm, 48.0, 520.0, SCREEN_W as f32 - 96.0, 150.0, 34.0, Color::from_rgba8(20, 26, 48, 195), amber);
            fonts.text(pm, "Очистить Cache и Dalvik", 88.0, 594.0, 32.0, txt, true);
            fonts.text(pm, "Безопасно, личные файлы не удаляются", 88.0, 636.0, 22.0, sub, false);
            hits.push(HitBox { x: 48.0, y: 520.0, w: SCREEN_W as f32 - 96.0, h: 150.0, action: UiAction::WipeCache });

            draw_card(pm, 48.0, 704.0, SCREEN_W as f32 - 96.0, 170.0, 34.0, Color::from_rgba8(90, 20, 36, 170), rose);
            fonts.text(
                pm,
                if st.wipe_armed { "ПОДТВЕРДИТЬ: Стереть /data (ext4)" } else { "Форматировать /data в ext4" },
                88.0,
                784.0,
                30.0,
                rose,
                true,
            );
            fonts.text(pm, "Удаляет все данные Android (нужно 2 нажатия)", 88.0, 828.0, 22.0, txt, false);
            hits.push(HitBox { x: 48.0, y: 704.0, w: SCREEN_W as f32 - 96.0, h: 170.0, action: UiAction::WipeData });
        }
        Screen::Mounts => {
            fonts.text(pm, "РАЗДЕЛЫ (/dev/block/by-name)", 60.0, 486.0, 22.0, sub, true);
            for (i, p) in st.partitions.iter().take(7).enumerate() {
                let y = 520.0 + i as f32 * 118.0;
                let acc = if p.mounted { emerald } else { sub };
                draw_card(pm, 48.0, y, SCREEN_W as f32 - 96.0, 100.0, 26.0, Color::from_rgba8(20, 26, 48, 195), Color::from_rgba8(255, 255, 255, 36));
                fonts.text(pm, &format!("/{}", p.name), 88.0, y + 60.0, 28.0, txt, true);
                fonts.right(pm, if p.mounted { "СМОНТИРОВАН" } else { "ОТКЛЮЧЁН" }, SCREEN_W as f32 - 88.0, y + 60.0, 22.0, acc, true);
                hits.push(HitBox { x: 48.0, y, w: SCREEN_W as f32 - 96.0, h: 100.0, action: UiAction::ToggleMount(i) });
            }
        }
        Screen::Reboot => {
            fonts.text(pm, "ПЕРЕЗАГРУЗКА И ПИТАНИЕ", 60.0, 486.0, 22.0, sub, true);
            let opts = [
                ("Перезагрузить в систему", emerald, "system"),
                ("Перезагрузить в Recovery", cyan, "recovery"),
                ("Перезагрузить в Fastboot", amber, "bootloader"),
                ("Выключить устройство", rose, "poweroff"),
            ];
            for (i, (label, acc, mode)) in opts.into_iter().enumerate() {
                let y = 520.0 + i as f32 * 148.0;
                draw_card(pm, 48.0, y, SCREEN_W as f32 - 96.0, 126.0, 32.0, Color::from_rgba8(20, 26, 48, 195), acc);
                fonts.text(pm, label, 88.0, y + 73.0, 30.0, txt, true);
                hits.push(HitBox { x: 48.0, y, w: SCREEN_W as f32 - 96.0, h: 126.0, action: UiAction::Reboot(mode) });
            }
        }
    }

    // Bottom live console log panel.
    let log_y = 1790.0;
    draw_card(pm, 48.0, log_y, SCREEN_W as f32 - 96.0, 456.0, 38.0, Color::from_rgba8(10, 14, 28, 225), Color::from_rgba8(255, 255, 255, 36));
    fonts.text(pm, "ЖУРНАЛ ОПЕРАЦИЙ", 84.0, log_y + 52.0, 20.0, cyan, true);
    for (i, line) in st.logs.iter().enumerate() {
        fonts.text(pm, line, 84.0, log_y + 104.0 + i as f32 * 52.0, 22.0, txt, false);
    }

    hits
}

fn draw_bg(pm: &mut Pixmap) {
    pm.fill(Color::from_rgba8(7, 9, 18, 255));
    glow(pm, 180.0, 360.0, 580.0, Color::from_rgba8(99, 102, 241, 72));
    glow(pm, 920.0, 740.0, 520.0, Color::from_rgba8(6, 182, 212, 56));
    glow(pm, 240.0, 1900.0, 620.0, Color::from_rgba8(16, 185, 129, 36));
}

fn glow(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, col: Color) {
    let Some(rect) = Rect::from_xywh(cx - r, cy - r, r * 2.0, r * 2.0) else { return };
    let fade = Color::from_rgba(col.red(), col.green(), col.blue(), 0.0).unwrap_or(col);
    if let Some(sh) = RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        r,
        vec![GradientStop::new(0.0, col), GradientStop::new(1.0, fade)],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let mut p = Paint::default();
        p.shader = sh;
        pm.fill_rect(rect, &p, Transform::identity(), None);
    }
}

fn rr_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn draw_card(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color, rim: Color) {
    if let Some(p) = rr_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(fill);
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        paint.set_color(rim);
        let stroke = Stroke { width: 1.6, ..Stroke::default() };
        pm.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
    }
}

fn fill_grad(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, a: Color, b: Color) {
    let (Some(p), Some(sh)) = (
        rr_path(x, y, w, h, r),
        LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x + w, y + h),
            vec![GradientStop::new(0.0, a), GradientStop::new(1.0, b)],
            SpreadMode::Pad,
            Transform::identity(),
        ),
    ) else { return };
    let mut paint = Paint::default();
    paint.shader = sh;
    paint.anti_alias = true;
    pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
}

fn fill_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Color) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(c);
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, c: Color) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(c);
        paint.anti_alias = true;
        pm.stroke_path(&p, &paint, &Stroke { width, ..Stroke::default() }, Transform::identity(), None);
    }
}

fn with_alpha(c: Color, alpha: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), alpha.clamp(0.0, 1.0)).unwrap_or(c)
}
