//! 2027 Liquid Glass Bento UI for Aether Recovery (`1080×2340`, pure Rust `tiny-skia` + `ab_glyph`).
//! Zero placeholder letters, zero 90s terminal boxes — pure crisp vectors, atmospheric OLED depth,
//! Dynamic-Island status capsule, Bento cards, and floating activity dock.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::fs;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder,
    Pixmap, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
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
    let w = SCREEN_W as f32;
    let cx = w * 0.5;
    draw_oled_aurora(pm);

    let txt = Color::from_rgba8(248, 250, 255, 255);
    let sub = Color::from_rgba8(152, 164, 194, 255);
    let muted = Color::from_rgba8(100, 114, 148, 255);
    let cyan = Color::from_rgba8(56, 224, 248, 255);
    let emerald = Color::from_rgba8(52, 211, 153, 255);
    let amber = Color::from_rgba8(251, 191, 36, 255);
    let rose = Color::from_rgba8(251, 113, 133, 255);
    let violet = Color::from_rgba8(167, 139, 250, 255);
    let sapphire = Color::from_rgba8(59, 130, 246, 255);

    // 1. Dynamic-Island-inspired top telemetry pill.
    let island_w = 500.0;
    let island_h = 62.0;
    let island_y = 42.0;
    draw_liquid_card(
        pm,
        cx - island_w * 0.5,
        island_y,
        island_w,
        island_h,
        31.0,
        Color::from_rgba8(10, 14, 26, 228),
        Color::from_rgba8(255, 255, 255, 42),
        1.4,
    );
    let dot_col = match st.vendor_sdk {
        Some(29) => emerald,
        Some(_) => amber,
        None => cyan,
    };
    glow(pm, cx - island_w * 0.5 + 34.0, island_y + 31.0, 22.0, with_alpha(dot_col, 0.45));
    fill_circle(pm, cx - island_w * 0.5 + 34.0, island_y + 31.0, 7.0, dot_col);
    fonts.text(pm, "AETHER", cx - island_w * 0.5 + 56.0, island_y + 40.0, 22.0, txt, true);
    fonts.right(
        pm,
        &format!("{}%   •   {:.0}°C", st.battery_pct, st.temp_c),
        cx + island_w * 0.5 - 32.0,
        island_y + 40.0,
        22.0,
        sub,
        true,
    );

    // 2. Hero Editorial Header (clean Swiss-minimal typography, no bulky header box).
    if st.screen == Screen::Home {
        fonts.text(pm, "Aether", 60.0, 232.0, 78.0, txt, true);
        let aw = fonts.width("Aether", 78.0, true);
        fonts.text(pm, "Recovery", 60.0 + aw + 18.0, 232.0, 78.0, cyan, false);
        fonts.text(
            pm,
            &format!("Redmi Note 8 Pro  ·  {}  ·  v0.3", st.device_name),
            64.0,
            280.0,
            24.0,
            sub,
            false,
        );
    } else {
        let title = match st.screen {
            Screen::Install => "Установка",
            Screen::Backup => "Резервная копия",
            Screen::Wipe => "Очистка",
            Screen::Mounts => "Разделы",
            Screen::Reboot => "Питание",
            Screen::Home => "",
        };
        // Crisp glass back pill.
        draw_liquid_card(
            pm,
            56.0,
            162.0,
            148.0,
            66.0,
            33.0,
            Color::from_rgba8(255, 255, 255, 18),
            Color::from_rgba8(255, 255, 255, 44),
            1.3,
        );
        draw_chevron_left(pm, 94.0, 195.0, 10.0, txt);
        fonts.text(pm, "Назад", 112.0, 204.0, 23.0, txt, true);
        hits.push(HitBox {
            x: 56.0,
            y: 162.0,
            w: 148.0,
            h: 66.0,
            action: UiAction::GoScreen(Screen::Home),
        });
        fonts.text(pm, title, 58.0, 294.0, 62.0, txt, true);
    }

    // 3. Inline compatibility capsule (sleek dot + single line).
    if let Some(sdk) = st.vendor_sdk {
        let ok = sdk == 29;
        let col = if ok { emerald } else { amber };
        let fill = if ok {
            Color::from_rgba8(16, 185, 129, 26)
        } else {
            Color::from_rgba8(245, 158, 11, 28)
        };
        let py = 324.0;
        draw_liquid_card(pm, 56.0, py, w - 112.0, 74.0, 26.0, fill, with_alpha(col, 0.55), 1.3);
        fill_circle(pm, 94.0, py + 37.0, 7.0, col);
        let msg = if ok {
            "Vendor Android 10 (API 29) — готово к AetherOS"
        } else {
            "Vendor не API 29 — для AetherOS нужен Android 10"
        };
        fonts.text(pm, msg, 118.0, py + 46.0, 23.0, col, true);
        fonts.right(pm, &format!("SDK {}", sdk), w - 90.0, py + 46.0, 21.0, with_alpha(col, 0.85), true);
    }

    // 4. Main Content Area (Asymmetric 2027 Bento Grid on Home).
    match st.screen {
        Screen::Home => {
            // Primary Hero Action Card — INSTALL.
            let ix = 56.0;
            let iy = 442.0;
            let iw = w - 112.0;
            let ih = 250.0;
            let sel0 = st.selected == 0;
            glow(pm, ix + 180.0, iy + 125.0, 240.0, with_alpha(cyan, 0.16));
            draw_gradient_glass_card(
                pm,
                ix,
                iy,
                iw,
                ih,
                44.0,
                Color::from_rgba8(16, 42, 74, 215),
                Color::from_rgba8(14, 22, 46, 215),
                if sel0 { cyan } else { with_alpha(cyan, 0.55) },
                if sel0 { 2.4 } else { 1.6 },
            );
            // Gloss icon badge.
            fill_grad(pm, ix + 40.0, iy + 54.0, 128.0, 128.0, 38.0, sapphire, cyan);
            draw_icon_install(pm, ix + 104.0, iy + 118.0, 34.0, Color::from_rgba8(4, 10, 22, 245));
            fonts.text(pm, "Установить", ix + 204.0, iy + 108.0, 46.0, txt, true);
            fonts.text(pm, "ZIP · IMG · DEB · прошивка системы", ix + 206.0, iy + 154.0, 24.0, sub, false);
            draw_pill_tag(pm, fonts, ix + 206.0, iy + 178.0, 168.0, 38.0, "ОС / ЯДРО", cyan);
            draw_chevron_right(pm, ix + iw - 54.0, iy + ih * 0.5, 14.0, cyan);
            hits.push(HitBox { x: ix, y: iy, w: iw, h: ih, action: UiAction::GoScreen(Screen::Install) });

            // 2×2 Tactile Bento Cards with crisp pure-Rust vector icons.
            let gap = 26.0;
            let tw = (w - 112.0 - gap) * 0.5;
            let th = 310.0;
            let cards = [
                ("Бэкап", "boot · vendor · dtbo", "backup", emerald, UiAction::GoScreen(Screen::Backup)),
                ("Очистка", "Cache · Data (×2)", "wipe", rose, UiAction::GoScreen(Screen::Wipe)),
                ("Разделы", "Mount · проверка", "mounts", violet, UiAction::GoScreen(Screen::Mounts)),
                ("Питание", "Reboot · Fastboot", "power", amber, UiAction::GoScreen(Screen::Reboot)),
            ];
            for (idx, (title, desc, icon, acc, action)) in cards.into_iter().enumerate() {
                let col = idx % 2;
                let row = idx / 2;
                let x = 56.0 + col as f32 * (tw + gap);
                let y = 724.0 + row as f32 * (th + gap);
                let selected = st.selected == idx + 1;
                glow(pm, x + 90.0, y + 86.0, 130.0, with_alpha(acc, if selected { 0.24 } else { 0.11 }));
                draw_liquid_card(
                    pm,
                    x,
                    y,
                    tw,
                    th,
                    44.0,
                    if selected {
                        Color::from_rgba8(24, 34, 62, 224)
                    } else {
                        Color::from_rgba8(14, 19, 36, 192)
                    },
                    if selected { acc } else { Color::from_rgba8(255, 255, 255, 34) },
                    if selected { 2.4 } else { 1.4 },
                );
                // Frosted icon squircle.
                draw_liquid_card(
                    pm,
                    x + 36.0,
                    y + 38.0,
                    92.0,
                    92.0,
                    28.0,
                    with_alpha(acc, 0.18),
                    with_alpha(acc, 0.55),
                    1.4,
                );
                draw_recovery_icon(pm, icon, x + 82.0, y + 84.0, 26.0, acc);
                fonts.text(pm, title, x + 38.0, y + 216.0, 36.0, txt, true);
                fonts.text(pm, desc, x + 38.0, y + 260.0, 22.0, sub, false);
                hits.push(HitBox { x, y, w: tw, h: th, action });
            }

            // Full-width Quick Snapshot Backup action strip.
            let qy = 1384.0;
            let qsel = st.selected == 5;
            draw_liquid_card(
                pm,
                56.0,
                qy,
                w - 112.0,
                148.0,
                40.0,
                if qsel { Color::from_rgba8(18, 44, 46, 225) } else { Color::from_rgba8(14, 19, 36, 192) },
                if qsel { emerald } else { with_alpha(emerald, 0.42) },
                if qsel { 2.4 } else { 1.4 },
            );
            draw_liquid_card(pm, 88.0, qy + 32.0, 84.0, 84.0, 26.0, with_alpha(emerald, 0.18), with_alpha(emerald, 0.55), 1.3);
            draw_recovery_icon(pm, "backup", 130.0, qy + 74.0, 24.0, emerald);
            fonts.text(pm, "Быстрый бэкап", 200.0, qy + 68.0, 32.0, txt, true);
            fonts.text(pm, "Сохранить boot, dtbo, vbmeta и vendor", 200.0, qy + 108.0, 22.0, sub, false);
            fill_grad(pm, w - 238.0, qy + 44.0, 150.0, 60.0, 30.0, emerald, cyan);
            fonts.center(pm, "Старт", w - 163.0, qy + 82.0, 24.0, Color::from_rgba8(4, 12, 20, 245), true);
            hits.push(HitBox { x: 56.0, y: qy, w: w - 112.0, h: 148.0, action: UiAction::BackupAll });

            // Subtle hardware spec capsule row.
            let sy = 1568.0;
            let sw = (w - 112.0 - 24.0) / 2.0;
            draw_stat_pill(pm, fonts, 56.0, sy, sw, "ЭКРАН", "1080×2340 · fb0", cyan);
            draw_stat_pill(pm, fonts, 56.0 + sw + 24.0, sy, sw, "УПРАВЛЕНИЕ", "Тач + кнопки", violet);
        }
        Screen::Install => {
            if st.files.is_empty() {
                draw_liquid_card(pm, 56.0, 456.0, w - 112.0, 220.0, 42.0, Color::from_rgba8(14, 19, 36, 192), Color::from_rgba8(255, 255, 255, 34), 1.4);
                draw_recovery_icon(pm, "install", cx, 536.0, 32.0, cyan);
                fonts.center(pm, "Файлы .zip / .img / .deb не найдены", cx, 616.0, 28.0, txt, true);
                fonts.center(pm, "Поместите образ в Download или на SD-карту", cx, 654.0, 22.0, sub, false);
            } else {
                for (i, f) in st.files.iter().take(7).enumerate() {
                    let y = 446.0 + i as f32 * 144.0;
                    let acc = if f.is_image { amber } else { cyan };
                    let sel = st.selected == i;
                    draw_liquid_card(
                        pm,
                        56.0,
                        y,
                        w - 112.0,
                        124.0,
                        34.0,
                        if sel { Color::from_rgba8(24, 34, 62, 224) } else { Color::from_rgba8(14, 19, 36, 192) },
                        if sel { acc } else { Color::from_rgba8(255, 255, 255, 34) },
                        if sel { 2.2 } else { 1.4 },
                    );
                    draw_liquid_card(pm, 82.0, y + 26.0, 72.0, 72.0, 22.0, with_alpha(acc, 0.18), with_alpha(acc, 0.55), 1.2);
                    draw_recovery_icon(pm, if f.is_image { "mounts" } else { "install" }, 118.0, y + 62.0, 20.0, acc);
                    fonts.text(pm, &f.name, 178.0, y + 58.0, 28.0, txt, true);
                    fonts.text(pm, &format!("{} MB  ·  {}", f.size_mb, if f.is_image { "Образ раздела" } else { "Пакет / Архив" }), 178.0, y + 96.0, 22.0, sub, false);
                    draw_chevron_right(pm, w - 98.0, y + 62.0, 10.0, acc);
                    hits.push(HitBox { x: 56.0, y, w: w - 112.0, h: 124.0, action: UiAction::InstallFile(i) });
                }
            }
        }
        Screen::Backup => {
            let items = [
                ("Сохранить все критичные", "boot · dtbo · vbmeta · vendor", emerald, UiAction::BackupAll),
                ("boot.img", "Ядро Linux и ramdisk", cyan, UiAction::BackupOne("boot".into())),
                ("vendor.img", "Драйверы и прошивки MediaTek", amber, UiAction::BackupOne("vendor".into())),
                ("dtbo.img", "Таблица устройств дисплея и шин", violet, UiAction::BackupOne("dtbo".into())),
            ];
            for (i, (title, desc, acc, action)) in items.into_iter().enumerate() {
                let y = 446.0 + i as f32 * 164.0;
                let sel = st.selected == i;
                draw_liquid_card(
                    pm,
                    56.0,
                    y,
                    w - 112.0,
                    140.0,
                    36.0,
                    if sel { Color::from_rgba8(24, 34, 62, 224) } else { Color::from_rgba8(14, 19, 36, 192) },
                    if sel { acc } else { Color::from_rgba8(255, 255, 255, 34) },
                    if sel { 2.2 } else { 1.4 },
                );
                draw_liquid_card(pm, 84.0, y + 30.0, 80.0, 80.0, 24.0, with_alpha(acc, 0.18), with_alpha(acc, 0.55), 1.3);
                draw_recovery_icon(pm, "backup", 124.0, y + 70.0, 22.0, acc);
                fonts.text(pm, title, 188.0, y + 66.0, 32.0, txt, true);
                fonts.text(pm, desc, 188.0, y + 106.0, 22.0, sub, false);
                draw_chevron_right(pm, w - 98.0, y + 70.0, 10.0, acc);
                hits.push(HitBox { x: 56.0, y, w: w - 112.0, h: 140.0, action });
            }
        }
        Screen::Wipe => {
            draw_liquid_card(pm, 56.0, 446.0, w - 112.0, 178.0, 40.0, Color::from_rgba8(14, 19, 36, 192), with_alpha(amber, 0.65), 1.5);
            draw_liquid_card(pm, 88.0, 488.0, 92.0, 92.0, 28.0, with_alpha(amber, 0.18), with_alpha(amber, 0.55), 1.3);
            draw_recovery_icon(pm, "wipe", 134.0, 534.0, 25.0, amber);
            fonts.text(pm, "Очистить Cache и Dalvik", 206.0, 526.0, 32.0, txt, true);
            fonts.text(pm, "Безопасно — ваши файлы останутся на месте", 206.0, 568.0, 22.0, sub, false);
            hits.push(HitBox { x: 56.0, y: 446.0, w: w - 112.0, h: 178.0, action: UiAction::WipeCache });

            draw_liquid_card(pm, 56.0, 658.0, w - 112.0, 204.0, 40.0, Color::from_rgba8(54, 14, 28, 210), rose, if st.wipe_armed { 2.8 } else { 1.8 });
            draw_liquid_card(pm, 88.0, 714.0, 92.0, 92.0, 28.0, with_alpha(rose, 0.22), rose, 1.4);
            draw_recovery_icon(pm, "wipe", 134.0, 760.0, 25.0, rose);
            fonts.text(
                pm,
                if st.wipe_armed { "Нажмите ещё раз для стирания!" } else { "Форматировать /data (ext4)" },
                206.0,
                750.0,
                32.0,
                rose,
                true,
            );
            fonts.text(pm, "Полностью удалит все данные (двойная защита)", 206.0, 794.0, 22.0, txt, false);
            hits.push(HitBox { x: 56.0, y: 658.0, w: w - 112.0, h: 204.0, action: UiAction::WipeData });
        }
        Screen::Mounts => {
            for (i, p) in st.partitions.iter().take(8).enumerate() {
                let y = 446.0 + i as f32 * 124.0;
                let acc = if p.mounted { emerald } else { muted };
                draw_liquid_card(pm, 56.0, y, w - 112.0, 106.0, 30.0, Color::from_rgba8(14, 19, 36, 192), Color::from_rgba8(255, 255, 255, 34), 1.3);
                fill_circle(pm, 96.0, y + 53.0, 9.0, acc);
                fonts.text(pm, &format!("/{}", p.name), 124.0, y + 63.0, 30.0, txt, true);
                draw_pill_tag(pm, fonts, w - 284.0, y + 32.0, 196.0, 42.0, if p.mounted { "СМОНТИРОВАН" } else { "ОТКЛЮЧЁН" }, acc);
                hits.push(HitBox { x: 56.0, y, w: w - 112.0, h: 106.0, action: UiAction::ToggleMount(i) });
            }
        }
        Screen::Reboot => {
            let opts = [
                ("Система", "Загрузить установленную ОС", emerald, "system"),
                ("Recovery", "Перезапустить Aether Recovery", cyan, "recovery"),
                ("Fastboot", "Режим прошивки bootloader", amber, "bootloader"),
                ("Выключить", "Полное отключение питания", rose, "poweroff"),
            ];
            for (i, (title, desc, acc, mode)) in opts.into_iter().enumerate() {
                let y = 446.0 + i as f32 * 164.0;
                let sel = st.selected == i;
                draw_liquid_card(
                    pm,
                    56.0,
                    y,
                    w - 112.0,
                    140.0,
                    36.0,
                    if sel { Color::from_rgba8(24, 34, 62, 224) } else { Color::from_rgba8(14, 19, 36, 192) },
                    if sel { acc } else { Color::from_rgba8(255, 255, 255, 34) },
                    if sel { 2.2 } else { 1.4 },
                );
                draw_liquid_card(pm, 84.0, y + 30.0, 80.0, 80.0, 24.0, with_alpha(acc, 0.18), with_alpha(acc, 0.55), 1.3);
                draw_recovery_icon(pm, "power", 124.0, y + 70.0, 22.0, acc);
                fonts.text(pm, title, 188.0, y + 66.0, 34.0, txt, true);
                fonts.text(pm, desc, 188.0, y + 106.0, 22.0, sub, false);
                draw_chevron_right(pm, w - 98.0, y + 70.0, 10.0, acc);
                hits.push(HitBox { x: 56.0, y, w: w - 112.0, h: 140.0, action: UiAction::Reboot(mode) });
            }
        }
    }

    // 5. Sleek Floating Activity Dock (replaces bulky 90s terminal box!).
    let dock_y = 2046.0;
    let dock_h = 204.0;
    draw_liquid_card(
        pm,
        56.0,
        dock_y,
        w - 112.0,
        dock_h,
        42.0,
        Color::from_rgba8(10, 14, 26, 222),
        Color::from_rgba8(255, 255, 255, 38),
        1.4,
    );
    fonts.text(pm, "СТАТУС", 92.0, dock_y + 48.0, 18.0, cyan, true);
    fonts.right(pm, "Громкость+/-  ·  Питание", w - 92.0, dock_y + 48.0, 18.0, muted, false);
    let recent: Vec<&String> = st.logs.iter().rev().take(2).collect();
    for (i, line) in recent.into_iter().rev().enumerate() {
        let ry = dock_y + 104.0 + i as f32 * 52.0;
        fill_circle(pm, 98.0, ry - 7.0, 6.0, if i == 1 { emerald } else { muted });
        let clipped: String = if line.chars().count() > 54 {
            format!("{}…", line.chars().take(53).collect::<String>())
        } else {
            line.clone()
        };
        fonts.text(pm, &clipped, 120.0, ry, 23.0, if i == 1 { txt } else { sub }, i == 1);
    }

    // Home gesture pill.
    fill_round(pm, cx - 140.0, SCREEN_H as f32 - 38.0, 280.0, 8.0, 4.0, Color::from_rgba8(255, 255, 255, 165));

    hits
}

fn draw_stat_pill(pm: &mut Pixmap, fonts: &FontPack, x: f32, y: f32, w: f32, k: &str, v: &str, acc: Color) {
    draw_liquid_card(pm, x, y, w, 108.0, 32.0, Color::from_rgba8(14, 19, 36, 178), Color::from_rgba8(255, 255, 255, 28), 1.2);
    fonts.text(pm, k, x + 32.0, y + 42.0, 18.0, acc, true);
    fonts.text(pm, v, x + 32.0, y + 80.0, 25.0, Color::from_rgba8(244, 247, 255, 255), true);
}

fn draw_pill_tag(pm: &mut Pixmap, fonts: &FontPack, x: f32, y: f32, w: f32, h: f32, label: &str, col: Color) {
    draw_liquid_card(pm, x, y, w, h, h * 0.5, with_alpha(col, 0.16), with_alpha(col, 0.52), 1.2);
    fonts.center(pm, label, x + w * 0.5, y + h * 0.67, 17.0, col, true);
}

fn draw_recovery_icon(pm: &mut Pixmap, kind: &str, cx: f32, cy: f32, r: f32, col: Color) {
    let sw = (r * 0.15).max(3.0);
    match kind {
        "install" => draw_icon_install(pm, cx, cy, r, col),
        "backup" => {
            // Shield / vault outline.
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - r * 0.88);
            pb.line_to(cx + r * 0.72, cy - r * 0.54);
            pb.cubic_to(cx + r * 0.74, cy + r * 0.18, cx + r * 0.44, cy + r * 0.62, cx, cy + r * 0.88);
            pb.cubic_to(cx - r * 0.44, cy + r * 0.62, cx - r * 0.74, cy + r * 0.18, cx - r * 0.72, cy - r * 0.54);
            pb.close();
            stroke_pb(pm, pb, sw, col);
            let mut ck = PathBuilder::new();
            ck.move_to(cx - r * 0.30, cy + r * 0.02);
            ck.line_to(cx - r * 0.06, cy + r * 0.28);
            ck.line_to(cx + r * 0.36, cy - r * 0.22);
            stroke_pb(pm, ck, sw, col);
        }
        "wipe" => {
            // Minimal trash bin.
            draw_line(pm, cx - r * 0.68, cy - r * 0.44, cx + r * 0.68, cy - r * 0.44, sw, col);
            draw_line(pm, cx - r * 0.26, cy - r * 0.68, cx + r * 0.26, cy - r * 0.68, sw, col);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.50, cy - r * 0.40);
            pb.line_to(cx - r * 0.38, cy + r * 0.74);
            pb.line_to(cx + r * 0.38, cy + r * 0.74);
            pb.line_to(cx + r * 0.50, cy - r * 0.40);
            stroke_pb(pm, pb, sw, col);
        }
        "mounts" => {
            // Stacked partition layers.
            for dy in [-r * 0.44, 0.0, r * 0.44] {
                let mut pb = PathBuilder::new();
                pb.move_to(cx, cy + dy - r * 0.22);
                pb.line_to(cx + r * 0.74, cy + dy);
                pb.line_to(cx, cy + dy + r * 0.22);
                pb.line_to(cx - r * 0.74, cy + dy);
                pb.close();
                stroke_pb(pm, pb, sw * 0.9, col);
            }
        }
        _ => {
            // Power arc + vertical stem.
            stroke_circle(pm, cx, cy + r * 0.06, r * 0.62, sw, col);
            fill_circle(pm, cx, cy - r * 0.44, r * 0.24, Color::from_rgba8(14, 19, 36, 230));
            draw_line(pm, cx, cy - r * 0.80, cx, cy - r * 0.04, sw, col);
        }
    }
}

fn draw_icon_install(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, col: Color) {
    let sw = (r * 0.16).max(3.2);
    draw_line(pm, cx, cy - r * 0.66, cx, cy + r * 0.32, sw, col);
    let mut pb = PathBuilder::new();
    pb.move_to(cx - r * 0.42, cy - r * 0.06);
    pb.line_to(cx, cy + r * 0.38);
    pb.line_to(cx + r * 0.42, cy - r * 0.06);
    stroke_pb(pm, pb, sw, col);
    let mut tray = PathBuilder::new();
    tray.move_to(cx - r * 0.66, cy + r * 0.34);
    tray.line_to(cx - r * 0.66, cy + r * 0.66);
    tray.line_to(cx + r * 0.66, cy + r * 0.66);
    tray.line_to(cx + r * 0.66, cy + r * 0.34);
    stroke_pb(pm, tray, sw, col);
}

fn draw_chevron_right(pm: &mut Pixmap, cx: f32, cy: f32, s: f32, col: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx - s * 0.4, cy - s);
    pb.line_to(cx + s * 0.45, cy);
    pb.line_to(cx - s * 0.4, cy + s);
    stroke_pb(pm, pb, 3.2, col);
}

fn draw_chevron_left(pm: &mut Pixmap, cx: f32, cy: f32, s: f32, col: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx + s * 0.35, cy - s * 0.85);
    pb.line_to(cx - s * 0.4, cy);
    pb.line_to(cx + s * 0.35, cy + s * 0.85);
    stroke_pb(pm, pb, 3.0, col);
}

fn draw_oled_aurora(pm: &mut Pixmap) {
    pm.fill(Color::from_rgba8(3, 5, 11, 255));
    glow(pm, 180.0, 260.0, 620.0, Color::from_rgba8(59, 130, 246, 56));
    glow(pm, 940.0, 560.0, 560.0, Color::from_rgba8(124, 58, 237, 50));
    glow(pm, 160.0, 1480.0, 600.0, Color::from_rgba8(16, 185, 129, 34));
    glow(pm, 880.0, 2100.0, 540.0, Color::from_rgba8(6, 182, 212, 32));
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

fn fill_round(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if let Some(p) = rr_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(c);
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_liquid_card(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color, rim: Color, rim_w: f32) {
    if let Some(p) = rr_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(fill);
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        if let Some(sheen) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 16)),
                GradientStop::new(0.45, Color::from_rgba8(255, 255, 255, 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = sheen;
            pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
        paint = Paint::default();
        paint.set_color(rim);
        paint.anti_alias = true;
        pm.stroke_path(&p, &paint, &Stroke { width: rim_w, ..Stroke::default() }, Transform::identity(), None);
    }
}

fn draw_gradient_glass_card(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, a: Color, b: Color, rim: Color, rim_w: f32) {
    if let Some(p) = rr_path(x, y, w, h, r) {
        if let Some(sh) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x + w, y + h),
            vec![GradientStop::new(0.0, a), GradientStop::new(1.0, b)],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let mut paint = Paint::default();
            paint.shader = sh;
            paint.anti_alias = true;
            pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
        let mut paint = Paint::default();
        paint.set_color(rim);
        paint.anti_alias = true;
        pm.stroke_path(&p, &paint, &Stroke { width: rim_w, ..Stroke::default() }, Transform::identity(), None);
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

fn draw_line(pm: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    stroke_pb(pm, pb, width, c);
}

fn stroke_pb(pm: &mut Pixmap, pb: PathBuilder, width: f32, c: Color) {
    let Some(p) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color(c);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pm.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
}

fn with_alpha(c: Color, alpha: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), alpha.clamp(0.0, 1.0)).unwrap_or(c)
}
