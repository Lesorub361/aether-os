use aether_proto::{AppEntry, AppKind, PerfProfile, PowerAction};
use tiny_skia::{Color, Pixmap};

use crate::canvas;
use crate::font::FontPack;
use crate::icons;
use crate::state::{HitAction, HitBox, Screen, ShellState};
use crate::theme::{self, SCREEN_H, SCREEN_W};

pub fn render_shell(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState) {
    state.hitboxes.clear();
    canvas::draw_aurora_wallpaper(pixmap);

    match state.screen {
        Screen::Lock => render_lock_screen(pixmap, fonts, state),
        Screen::Home => render_home_screen(pixmap, fonts, state),
        Screen::ControlCenter => render_control_center(pixmap, fonts, state),
        Screen::Settings => render_settings_screen(pixmap, fonts, state),
    }

    if let Some(toast) = state.toast.as_deref() {
        draw_toast(pixmap, fonts, toast);
    }
    state.dirty = false;
}

fn push_hit(state: &mut ShellState, x: f32, y: f32, w: f32, h: f32, action: HitAction) {
    state.hitboxes.push(HitBox { x, y, w, h, action });
}

fn draw_status_bar(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState, light_clock: bool) {
    let snap = &state.snapshot;
    let w = SCREEN_W as f32;

    if light_clock {
        fonts.draw_text(pixmap, &snap.time_hhmm, 62.0, 74.0, 34.0, theme::text_primary(), true);
    } else {
        fonts.draw_text(pixmap, "AetherOS", 62.0, 72.0, 28.0, theme::text_secondary(), true);
    }

    // Signal bars + cellular label (4G) + Wi-Fi indicator + Battery pill.
    let mut rx = w - 62.0;

    // Battery capsule.
    let bat_w = 112.0;
    let bat_h = 40.0;
    let bat_x = rx - bat_w;
    let bat_y = 42.0;
    let bat_color = if snap.battery.charging {
        theme::accent_emerald()
    } else if snap.battery.percent <= 20 {
        theme::accent_rose()
    } else {
        theme::text_primary()
    };
    canvas::fill_round_rect(pixmap, bat_x, bat_y, bat_w, bat_h, 14.0, Color::from_rgba8(255, 255, 255, 24));
    let fill_w = ((bat_w - 8.0) * (snap.battery.percent as f32 / 100.0)).max(12.0);
    canvas::fill_round_rect(
        pixmap,
        bat_x + 4.0,
        bat_y + 4.0,
        fill_w,
        bat_h - 8.0,
        10.0,
        theme::with_alpha(bat_color, 0.30),
    );
    canvas::stroke_round_rect(pixmap, bat_x, bat_y, bat_w, bat_h, 14.0, 1.5, theme::glass_rim());
    let bat_text = format!("{}%", snap.battery.percent);
    if snap.battery.charging {
        icons::draw_lightning(pixmap, bat_x + 22.0, bat_y + bat_h * 0.5, 9.0, theme::accent_emerald());
        fonts.draw_text_centered(
            pixmap,
            &bat_text,
            bat_x + bat_w * 0.5 + 8.0,
            bat_y + 29.0,
            22.0,
            theme::text_primary(),
            true,
        );
    } else {
        fonts.draw_text_centered(
            pixmap,
            &bat_text,
            bat_x + bat_w * 0.5,
            bat_y + 29.0,
            22.0,
            theme::text_primary(),
            true,
        );
    }
    rx = bat_x - 24.0;

    // Wi-Fi arc badge.
    let wifi_col = if snap.radios.wifi_enabled {
        theme::accent_cyan()
    } else {
        theme::text_muted()
    };
    canvas::fill_circle(pixmap, rx - 14.0, 62.0, 6.0, wifi_col);
    canvas::stroke_circle(pixmap, rx - 14.0, 62.0, 14.0, 2.6, theme::with_alpha(wifi_col, 0.65));
    rx -= 52.0;

    // Cellular bars + 4G label.
    for i in 0..4u8 {
        let bx = rx - (3 - i) as f32 * 11.0;
        let bh = 10.0 + i as f32 * 6.0;
        let active = !snap.radios.airplane_mode && i < snap.radios.cellular_signal;
        canvas::fill_round_rect(
            pixmap,
            bx,
            78.0 - bh,
            7.0,
            bh,
            3.0,
            if active { theme::text_primary() } else { Color::from_rgba8(255, 255, 255, 45) },
        );
    }
    fonts.draw_text_right(
        pixmap,
        &snap.radios.cellular_label,
        rx - 44.0,
        72.0,
        22.0,
        theme::text_secondary(),
        true,
    );

    // Tapping top-right status strip opens Control Center.
    push_hit(state, w * 0.5, 0.0, w * 0.5, 110.0, HitAction::OpenScreen(Screen::ControlCenter));
}

fn draw_gesture_bar(pixmap: &mut Pixmap, state: &mut ShellState, target: HitAction, hint_col: Color) {
    let w = SCREEN_W as f32;
    let h = SCREEN_H as f32;
    canvas::fill_round_rect(pixmap, w * 0.5 - 150.0, h - 42.0, 300.0, 10.0, 5.0, hint_col);
    push_hit(state, w * 0.5 - 240.0, h - 110.0, 480.0, 110.0, target);
}

fn render_lock_screen(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState) {
    draw_status_bar(pixmap, fonts, state, false);
    let snap = state.snapshot.clone();
    let cx = SCREEN_W as f32 * 0.5;

    // Subtle OS badge at top center.
    canvas::draw_glass_card(pixmap, cx - 155.0, 195.0, 310.0, 54.0, 27.0, theme::glass_fill(), theme::glass_rim());
    canvas::fill_circle(pixmap, cx - 122.0, 222.0, 8.0, theme::accent_emerald());
    fonts.draw_text_centered(pixmap, "AETHER OS • RUST", cx + 10.0, 230.0, 20.0, theme::text_secondary(), true);

    // Huge lock clock.
    fonts.draw_text_centered(pixmap, &snap.time_hhmm, cx, 495.0, 210.0, theme::text_primary(), true);
    fonts.draw_text_centered(pixmap, &snap.date_ru, cx, 575.0, 38.0, theme::text_secondary(), false);

    // Compact live telemetry capsule.
    let soc_t = snap.metrics.soc_temp_c.unwrap_or(snap.battery.temp_c);
    let chip_txt = format!(
        "Батарея {}%  •  {:.0}°C  •  RAM {:.1}G  •  {}",
        snap.battery.percent,
        soc_t,
        snap.metrics.ram_used_mb as f32 / 1024.0,
        if snap.radios.waydroid_running { "APK ON" } else { "Linux" }
    );
    canvas::draw_glass_card(pixmap, cx - 340.0, 640.0, 680.0, 68.0, 34.0, theme::glass_fill(), theme::glass_rim_soft());
    fonts.draw_text_centered(pixmap, &chip_txt, cx, 684.0, 25.0, theme::text_primary(), false);

    // Notification cards.
    let mut ny = 1220.0;
    for notif in snap.notifications.iter().take(3) {
        let card_x = 58.0;
        let card_w = SCREEN_W as f32 - 116.0;
        let card_h = 166.0;
        canvas::draw_glass_card(
            pixmap,
            card_x,
            ny,
            card_w,
            card_h,
            34.0,
            Color::from_rgba8(20, 26, 48, 175),
            theme::glass_rim(),
        );

        let badge_col = match notif.kind {
            AppKind::Android => theme::accent_emerald(),
            AppKind::Linux => theme::accent_cyan(),
            AppKind::System => theme::accent_indigo(),
        };
        let badge_txt = match notif.kind {
            AppKind::Android => "APK",
            AppKind::Linux => "LNX",
            AppKind::System => "SYS",
        };
        canvas::fill_round_rect(pixmap, card_x + 28.0, ny + 26.0, 64.0, 32.0, 10.0, theme::with_alpha(badge_col, 0.25));
        fonts.draw_text_centered(pixmap, badge_txt, card_x + 60.0, ny + 49.0, 18.0, badge_col, true);

        fonts.draw_text(pixmap, &notif.app, card_x + 108.0, ny + 50.0, 24.0, theme::text_secondary(), true);
        fonts.draw_text_right(pixmap, &notif.time_label, card_x + card_w - 30.0, ny + 50.0, 22.0, theme::text_muted(), false);
        fonts.draw_text(pixmap, &notif.title, card_x + 30.0, ny + 98.0, 30.0, theme::text_primary(), true);
        fonts.draw_text(pixmap, &notif.body, card_x + 30.0, ny + 138.0, 25.0, theme::text_secondary(), false);

        push_hit(
            state,
            card_x,
            ny,
            card_w,
            card_h,
            HitAction::DismissNotification(notif.id),
        );
        ny += card_h + 24.0;
    }

    // Fingerprint unlock halo.
    let fp_y = 1970.0;
    canvas::draw_radial_glow(pixmap, cx, fp_y, 130.0, Color::from_rgba8(99, 102, 241, 70));
    canvas::fill_circle(pixmap, cx, fp_y, 68.0, Color::from_rgba8(255, 255, 255, 20));
    canvas::stroke_circle(pixmap, cx, fp_y, 68.0, 3.0, theme::accent_cyan());
    canvas::stroke_circle(pixmap, cx, fp_y, 44.0, 3.0, theme::with_alpha(theme::text_primary(), 0.8));
    canvas::stroke_circle(pixmap, cx, fp_y, 24.0, 3.0, theme::with_alpha(theme::accent_indigo(), 0.9));
    fonts.draw_text_centered(pixmap, "Нажмите или проведите вверх", cx, 2110.0, 26.0, theme::text_secondary(), false);

    push_hit(state, cx - 140.0, fp_y - 110.0, 280.0, 220.0, HitAction::Unlock);
    draw_gesture_bar(pixmap, state, HitAction::Unlock, Color::from_rgba8(255, 255, 255, 190));
}

fn render_home_screen(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState) {
    draw_status_bar(pixmap, fonts, state, true);
    let snap = state.snapshot.clone();
    let w = SCREEN_W as f32;

    // Hero widget: Live Rust OS Telemetry + Quick Control Center shortcut.
    let hero_x = 48.0;
    let hero_y = 132.0;
    let hero_w = w - 96.0;
    let hero_h = 276.0;
    canvas::draw_glass_card(
        pixmap,
        hero_x,
        hero_y,
        hero_w,
        hero_h,
        44.0,
        Color::from_rgba8(20, 26, 48, 175),
        theme::glass_rim(),
    );

    fonts.draw_text(pixmap, &snap.time_hhmm, hero_x + 42.0, hero_y + 106.0, 88.0, theme::text_primary(), true);
    fonts.draw_text(pixmap, &snap.date_ru, hero_x + 44.0, hero_y + 150.0, 26.0, theme::text_secondary(), false);

    // Performance profile pill (top-right inside hero).
    let pill_w = 216.0;
    let pill_x = hero_x + hero_w - pill_w - 34.0;
    let pill_y = hero_y + 38.0;
    let prof_col = match snap.perf_profile {
        PerfProfile::Eco => theme::accent_emerald(),
        PerfProfile::Balanced => theme::accent_cyan(),
        PerfProfile::Performance => theme::accent_amber(),
    };
    canvas::fill_round_rect(pixmap, pill_x, pill_y, pill_w, 58.0, 29.0, theme::with_alpha(prof_col, 0.22));
    canvas::stroke_round_rect(pixmap, pill_x, pill_y, pill_w, 58.0, 29.0, 1.5, theme::with_alpha(prof_col, 0.65));
    fonts.draw_text_centered(
        pixmap,
        snap.perf_profile.label_ru(),
        pill_x + pill_w * 0.5,
        pill_y + 38.0,
        24.0,
        prof_col,
        true,
    );
    push_hit(state, pill_x, pill_y, pill_w, 58.0, HitAction::CyclePerfProfile);

    // Bottom metrics strip inside hero card.
    let ram_pct = if snap.metrics.ram_total_mb > 0 {
        snap.metrics.ram_used_mb as f32 / snap.metrics.ram_total_mb as f32
    } else {
        0.0
    };
    draw_mini_stat(
        pixmap,
        fonts,
        hero_x + 42.0,
        hero_y + 188.0,
        270.0,
        &format!("CPU {:.0}%", snap.metrics.cpu_percent),
        (snap.metrics.cpu_percent / 100.0).clamp(0.05, 1.0),
        theme::accent_indigo(),
    );
    draw_mini_stat(
        pixmap,
        fonts,
        hero_x + 356.0,
        hero_y + 188.0,
        290.0,
        &format!(
            "RAM {:.1}/{:.1}G",
            snap.metrics.ram_used_mb as f32 / 1024.0,
            snap.metrics.ram_total_mb as f32 / 1024.0
        ),
        ram_pct.clamp(0.05, 1.0),
        theme::accent_cyan(),
    );
    let wd_col = if snap.radios.waydroid_running {
        theme::accent_emerald()
    } else {
        theme::text_muted()
    };
    canvas::fill_round_rect(pixmap, hero_x + 690.0, hero_y + 188.0, 260.0, 56.0, 18.0, theme::with_alpha(wd_col, 0.16));
    fonts.draw_text_centered(
        pixmap,
        if snap.radios.waydroid_running { "Waydroid • ON" } else { "Waydroid • OFF" },
        hero_x + 820.0,
        hero_y + 225.0,
        22.0,
        wd_col,
        true,
    );
    push_hit(state, hero_x + 690.0, hero_y + 188.0, 260.0, 56.0, HitAction::ToggleWaydroid);

    // Quick section header + Control Center shortcut.
    fonts.draw_text(pixmap, "ПРИЛОЖЕНИЯ • LINUX + APK", 62.0, 480.0, 22.0, theme::text_muted(), true);
    canvas::fill_round_rect(pixmap, w - 280.0, 444.0, 224.0, 52.0, 26.0, theme::glass_fill());
    canvas::stroke_round_rect(pixmap, w - 280.0, 444.0, 224.0, 52.0, 26.0, 1.4, theme::glass_rim_soft());
    fonts.draw_text(pixmap, "Панель", w - 232.0, 479.0, 22.0, theme::text_secondary(), true);
    icons::draw_chevron_down(pixmap, w - 102.0, 470.0, 8.0, theme::text_secondary());
    push_hit(state, w - 280.0, 444.0, 224.0, 52.0, HitAction::OpenScreen(Screen::ControlCenter));

    // Search / AI quick bar (cleanly balances vertical layout on 1080×2340).
    let sb_y = 532.0;
    canvas::draw_glass_card(pixmap, 52.0, sb_y, w - 104.0, 86.0, 43.0, Color::from_rgba8(20, 26, 48, 165), theme::glass_rim_soft());
    canvas::stroke_circle(pixmap, 108.0, sb_y + 41.0, 14.0, 3.0, theme::accent_cyan());
    canvas::draw_line(pixmap, 118.0, sb_y + 51.0, 128.0, sb_y + 61.0, 3.0, theme::accent_cyan());
    fonts.draw_text(pixmap, "Поиск Linux / APK и команд...", 152.0, sb_y + 52.0, 25.0, theme::text_muted(), false);
    canvas::fill_round_rect(pixmap, w - 238.0, sb_y + 20.0, 154.0, 46.0, 23.0, theme::with_alpha(theme::accent_indigo(), 0.28));
    fonts.draw_text_centered(pixmap, "RUST AI", w - 161.0, sb_y + 51.0, 18.0, theme::accent_cyan(), true);
    push_hit(state, 52.0, sb_y, w - 104.0, 86.0, HitAction::LaunchApp("waydroid.com.example.quantum_ide".into()));

    // 4×3 unified app grid with generous spacing.
    let cols = 4usize;
    let margin_x = 56.0;
    let gap_x = 30.0;
    let cell_w = (w - margin_x * 2.0 - gap_x * (cols - 1) as f32) / cols as f32;
    let start_y = 682.0;
    let row_h = 330.0;

    for (idx, app) in snap.apps.iter().take(12).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = margin_x + col as f32 * (cell_w + gap_x) + cell_w * 0.5;
        let cy = start_y + row as f32 * row_h;
        draw_app_icon(pixmap, fonts, app, cx, cy, 152.0, true);
        let action = match app.exec.as_str() {
            ":settings" | ":monitor" => HitAction::OpenScreen(Screen::Settings),
            _ => HitAction::LaunchApp(app.id.clone()),
        };
        push_hit(state, cx - 95.0, cy - 10.0, 190.0, 225.0, action);
    }

    // Quick system & Waydroid summary card above dock.
    let ly = 1680.0;
    canvas::draw_glass_card(pixmap, 52.0, ly, w - 104.0, 148.0, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "СИСТЕМА BEGONIA • MT6785", 90.0, ly + 50.0, 20.0, theme::text_secondary(), true);
    let sys_txt = format!(
        "SoC {:.0}°C  •  LITTLE {} / BIG {} МГц  •  zRAM {} MB",
        snap.metrics.soc_temp_c.unwrap_or(snap.battery.temp_c),
        snap.metrics.little_freq_mhz.unwrap_or(0),
        snap.metrics.big_freq_mhz.unwrap_or(0),
        snap.metrics.zram_used_mb
    );
    fonts.draw_text(pixmap, &sys_txt, 90.0, ly + 100.0, 24.0, theme::text_primary(), true);
    canvas::fill_round_rect(pixmap, w - 252.0, ly + 42.0, 166.0, 64.0, 32.0, theme::with_alpha(theme::accent_cyan(), 0.22));
    canvas::stroke_round_rect(pixmap, w - 252.0, ly + 42.0, 166.0, 64.0, 32.0, 1.5, theme::accent_cyan());
    fonts.draw_text_centered(pixmap, "Монитор", w - 169.0, ly + 83.0, 22.0, theme::accent_cyan(), true);
    push_hit(state, 52.0, ly, w - 104.0, 148.0, HitAction::OpenScreen(Screen::Settings));

    // Legend strip summarizing our unified runtime.
    let leg_y = 1882.0;
    canvas::draw_glass_card(pixmap, 140.0, leg_y, w - 280.0, 68.0, 34.0, Color::from_rgba8(255, 255, 255, 14), theme::glass_rim_soft());
    fonts.draw_text_centered(
        pixmap,
        "LNX = нативный Linux   •   APK = Waydroid   •   SYS = Rust",
        w * 0.5,
        leg_y + 43.0,
        21.0,
        theme::text_secondary(),
        false,
    );

    // Floating glass dock.
    let dock_x = 46.0;
    let dock_y = 2028.0;
    let dock_w = w - 92.0;
    let dock_h = 210.0;
    canvas::draw_glass_card(
        pixmap,
        dock_x,
        dock_y,
        dock_w,
        dock_h,
        58.0,
        Color::from_rgba8(22, 28, 52, 200),
        theme::glass_rim(),
    );
    let dock_ids = ["aether-phone", "aether-messages", "aether-browser", "aether-term"];
    let dock_step = dock_w / 4.0;
    for (i, id) in dock_ids.iter().enumerate() {
        if let Some(app) = snap.apps.iter().find(|a| a.id == *id) {
            let cx = dock_x + dock_step * (i as f32 + 0.5);
            draw_app_icon(pixmap, fonts, app, cx, dock_y + 34.0, 138.0, false);
            push_hit(state, cx - 80.0, dock_y + 18.0, 160.0, 174.0, HitAction::LaunchApp(app.id.clone()));
        }
    }

    draw_gesture_bar(pixmap, state, HitAction::OpenScreen(Screen::ControlCenter), Color::from_rgba8(255, 255, 255, 175));
}

fn draw_mini_stat(
    pixmap: &mut Pixmap,
    fonts: &FontPack,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    frac: f32,
    color: Color,
) {
    fonts.draw_text(pixmap, label, x, y + 22.0, 22.0, theme::text_primary(), true);
    canvas::fill_round_rect(pixmap, x, y + 36.0, w, 14.0, 7.0, Color::from_rgba8(255, 255, 255, 28));
    canvas::fill_round_rect(pixmap, x, y + 36.0, (w * frac).max(16.0), 14.0, 7.0, color);
}

fn draw_app_icon(
    pixmap: &mut Pixmap,
    fonts: &FontPack,
    app: &AppEntry,
    cx: f32,
    y: f32,
    size: f32,
    show_label: bool,
) {
    let x = cx - size * 0.5;
    let c1 = theme::rgb(app.accent_rgb, 240);
    let c2 = theme::rgb(darken_rgb(app.accent_rgb), 245);

    canvas::draw_radial_glow(pixmap, cx, y + size * 0.56, size * 0.68, theme::with_alpha(c1, 0.22));
    canvas::fill_round_rect_gradient(pixmap, x, y, size, size, size * 0.30, c1, c2);
    canvas::fill_round_rect_gradient(
        pixmap,
        x + 2.0,
        y + 2.0,
        size - 4.0,
        size * 0.45,
        size * 0.28,
        Color::from_rgba8(255, 255, 255, 58),
        Color::from_rgba8(255, 255, 255, 0),
    );
    canvas::stroke_round_rect(pixmap, x, y, size, size, size * 0.30, 1.8, Color::from_rgba8(255, 255, 255, 72));

    // Vector emblem inside icon (crisp across all locales, no duplicate letters).
    icons::draw_app_vector_icon(
        pixmap,
        &app.id,
        &app.name,
        cx,
        y + size * 0.50,
        size * 0.50,
        Color::from_rgba8(255, 255, 255, 248),
    );

    // Subtle runtime micro-badge (APK / LNX / SYS).
    if show_label {
        let (badge_txt, badge_bg) = match app.kind {
            AppKind::Android => ("APK", theme::accent_emerald()),
            AppKind::Linux => ("LNX", theme::accent_cyan()),
            AppKind::System => ("SYS", theme::accent_indigo()),
        };
        let bw = 54.0;
        let bh = 26.0;
        let bx = x + size - bw + 6.0;
        let by = y - 6.0;
        canvas::fill_round_rect(pixmap, bx, by, bw, bh, 11.0, Color::from_rgba8(9, 13, 26, 235));
        canvas::stroke_round_rect(pixmap, bx, by, bw, bh, 11.0, 1.4, badge_bg);
        fonts.draw_text_centered(pixmap, badge_txt, bx + bw * 0.5, by + 19.0, 14.0, badge_bg, true);

        let short_name: String = if app.name.chars().count() > 11 {
            format!("{}…", app.name.chars().take(10).collect::<String>())
        } else {
            app.name.clone()
        };
        fonts.draw_text_centered(
            pixmap,
            &short_name,
            cx,
            y + size + 38.0,
            24.0,
            theme::text_primary(),
            false,
        );
    }
}

fn render_control_center(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState) {
    draw_status_bar(pixmap, fonts, state, true);
    let snap = state.snapshot.clone();
    let w = SCREEN_W as f32;

    // Header.
    fonts.draw_text(pixmap, "Центр управления", 58.0, 168.0, 48.0, theme::text_primary(), true);
    fonts.draw_text(pixmap, "begonia • MT6785 • Halium 10", 60.0, 212.0, 24.0, theme::text_secondary(), false);

    // Back / Settings buttons.
    canvas::draw_glass_card(pixmap, w - 210.0, 126.0, 154.0, 74.0, 37.0, theme::glass_fill(), theme::glass_rim());
    fonts.draw_text_centered(pixmap, "Домой", w - 133.0, 173.0, 24.0, theme::text_primary(), true);
    push_hit(state, w - 210.0, 126.0, 154.0, 74.0, HitAction::OpenScreen(Screen::Home));

    // 2×4 Quick Toggle Tiles with crisp vector icons.
    let tiles: Vec<(&str, &str, String, bool, Color, HitAction)> = vec![
        (
            "wifi",
            "Wi-Fi",
            snap.radios.wifi_ssid.clone().unwrap_or_else(|| if snap.radios.wifi_enabled { "Вкл" } else { "Выкл" }.into()),
            snap.radios.wifi_enabled,
            theme::accent_cyan(),
            HitAction::ToggleWifi,
        ),
        (
            "bt",
            "Bluetooth",
            if snap.radios.bluetooth_enabled { "Активен" } else { "Выкл" }.into(),
            snap.radios.bluetooth_enabled,
            theme::accent_indigo(),
            HitAction::ToggleBluetooth,
        ),
        (
            "waydroid",
            "Waydroid",
            if snap.radios.waydroid_running { "Android ON" } else { "Остановлен" }.into(),
            snap.radios.waydroid_running,
            theme::accent_emerald(),
            HitAction::ToggleWaydroid,
        ),
        (
            "ppm",
            "Профиль PPM",
            snap.perf_profile.label_ru().into(),
            snap.perf_profile == PerfProfile::Performance,
            theme::accent_amber(),
            HitAction::CyclePerfProfile,
        ),
        (
            "torch",
            "Фонарик",
            if snap.radios.torch_enabled { "Вкл" } else { "Выкл" }.into(),
            snap.radios.torch_enabled,
            theme::accent_amber(),
            HitAction::ToggleTorch,
        ),
        (
            "rotate",
            "Поворот",
            if snap.radios.rotation_locked { "Заблок." } else { "Авто" }.into(),
            snap.radios.rotation_locked,
            theme::accent_violet(),
            HitAction::ToggleRotationLock,
        ),
        (
            "airplane",
            "Авиарежим",
            if snap.radios.airplane_mode { "Вкл" } else { "Выкл" }.into(),
            snap.radios.airplane_mode,
            theme::accent_rose(),
            HitAction::ToggleAirplane,
        ),
        (
            "settings",
            "Настройки",
            "Система".into(),
            false,
            theme::text_secondary(),
            HitAction::OpenScreen(Screen::Settings),
        ),
    ];

    let tx_start = 52.0;
    let gap = 28.0;
    let tw = (w - tx_start * 2.0 - gap) * 0.5;
    let th = 166.0;
    let ty_start = 266.0;

    for (i, (icon_key, title, sub, active, accent, action)) in tiles.into_iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let x = tx_start + col as f32 * (tw + gap);
        let y = ty_start + row as f32 * (th + 24.0);
        let fill = if active {
            theme::with_alpha(accent, 0.28)
        } else {
            Color::from_rgba8(20, 26, 48, 175)
        };
        let rim = if active {
            theme::with_alpha(accent, 0.78)
        } else {
            theme::glass_rim()
        };
        canvas::draw_glass_card(pixmap, x, y, tw, th, 36.0, fill, rim);
        canvas::fill_circle(
            pixmap,
            x + 56.0,
            y + 58.0,
            26.0,
            if active { accent } else { Color::from_rgba8(255, 255, 255, 28) },
        );
        icons::draw_tile_icon(
            pixmap,
            icon_key,
            x + 56.0,
            y + 58.0,
            22.0,
            if active { Color::from_rgba8(9, 13, 26, 245) } else { theme::text_primary() },
        );
        fonts.draw_text(pixmap, title, x + 36.0, y + 114.0, 30.0, theme::text_primary(), true);
        fonts.draw_text(pixmap, &sub, x + 36.0, y + 146.0, 22.0, if active { accent } else { theme::text_secondary() }, false);
        push_hit(state, x, y, tw, th, action);
    }

    // Sliders card: Brightness & Volume.
    let sl_y = 1070.0;
    draw_slider_card(
        pixmap,
        fonts,
        state,
        52.0,
        sl_y,
        w - 104.0,
        "Яркость экрана",
        snap.brightness,
        theme::accent_amber(),
        true,
    );
    draw_slider_card(
        pixmap,
        fonts,
        state,
        52.0,
        sl_y + 188.0,
        w - 104.0,
        "Громкость",
        snap.volume,
        theme::accent_cyan(),
        false,
    );

    // Live hardware strip.
    let hy = 1480.0;
    canvas::draw_glass_card(pixmap, 52.0, hy, w - 104.0, 176.0, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "ТЕЛЕМЕТРИЯ РЕАЛЬНОГО ВРЕМЕНИ", 90.0, hy + 52.0, 20.0, theme::text_muted(), true);
    let telemetry_line = format!(
        "CPU {:.0}%  •  RAM {:.1}/{:.1} GB  •  zRAM {} MB",
        snap.metrics.cpu_percent,
        snap.metrics.ram_used_mb as f32 / 1024.0,
        snap.metrics.ram_total_mb as f32 / 1024.0,
        snap.metrics.zram_used_mb
    );
    fonts.draw_text(pixmap, &telemetry_line, 90.0, hy + 102.0, 28.0, theme::text_primary(), true);
    let freq_line = format!(
        "LITTLE {} МГц  •  BIG {} МГц  •  SoC {:.0}°C",
        snap.metrics.little_freq_mhz.unwrap_or(0),
        snap.metrics.big_freq_mhz.unwrap_or(0),
        snap.metrics.soc_temp_c.unwrap_or(0.0)
    );
    fonts.draw_text(pixmap, &freq_line, 90.0, hy + 144.0, 24.0, theme::text_secondary(), false);

    // Power action pills.
    let py = 1720.0;
    let pw = (w - 104.0 - 40.0) / 3.0;
    let actions = [
        ("Сон", theme::accent_indigo(), PowerAction::Suspend),
        ("Перезапуск", theme::accent_cyan(), PowerAction::RestartShell),
        ("Перезагр.", theme::accent_rose(), PowerAction::Reboot),
    ];
    for (i, (label, col, act)) in actions.into_iter().enumerate() {
        let bx = 52.0 + i as f32 * (pw + 20.0);
        canvas::draw_glass_card(pixmap, bx, py, pw, 98.0, 30.0, theme::with_alpha(col, 0.16), theme::with_alpha(col, 0.55));
        fonts.draw_text_centered(pixmap, label, bx + pw * 0.5, py + 58.0, 26.0, col, true);
        push_hit(state, bx, py, pw, 98.0, HitAction::Power(act));
    }

    draw_gesture_bar(pixmap, state, HitAction::OpenScreen(Screen::Home), Color::from_rgba8(255, 255, 255, 190));
}

fn draw_slider_card(
    pixmap: &mut Pixmap,
    fonts: &FontPack,
    state: &mut ShellState,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    value: u8,
    accent: Color,
    is_brightness: bool,
) {
    let h = 158.0;
    canvas::draw_glass_card(pixmap, x, y, w, h, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, title, x + 38.0, y + 54.0, 28.0, theme::text_primary(), true);
    fonts.draw_text_right(pixmap, &format!("{}%", value), x + w - 38.0, y + 54.0, 28.0, accent, true);

    let bar_x = x + 38.0;
    let bar_y = y + 86.0;
    let bar_w = w - 76.0;
    let bar_h = 34.0;
    canvas::fill_round_rect(pixmap, bar_x, bar_y, bar_w, bar_h, 17.0, Color::from_rgba8(255, 255, 255, 28));
    let fw = (bar_w * (value as f32 / 100.0)).max(34.0);
    canvas::fill_round_rect_gradient(pixmap, bar_x, bar_y, fw, bar_h, 17.0, accent, theme::with_alpha(accent, 0.72));

    // Three touch zones (25%, 60%, 100%) for responsive single-tap steps.
    for (seg, val) in [(0, 25u8), (1, 60u8), (2, 100u8)] {
        let sx = bar_x + (bar_w / 3.0) * seg as f32;
        let act = if is_brightness {
            HitAction::SetBrightness(val)
        } else {
            HitAction::SetVolume(val)
        };
        push_hit(state, sx, bar_y - 20.0, bar_w / 3.0, bar_h + 40.0, act);
    }
}

fn render_settings_screen(pixmap: &mut Pixmap, fonts: &FontPack, state: &mut ShellState) {
    draw_status_bar(pixmap, fonts, state, true);
    let snap = state.snapshot.clone();
    let w = SCREEN_W as f32;

    fonts.draw_text(pixmap, "Настройки системы", 58.0, 168.0, 48.0, theme::text_primary(), true);
    canvas::draw_glass_card(pixmap, w - 210.0, 124.0, 154.0, 74.0, 37.0, theme::glass_fill(), theme::glass_rim());
    fonts.draw_text_centered(pixmap, "Назад", w - 133.0, 171.0, 24.0, theme::text_primary(), true);
    push_hit(state, w - 210.0, 124.0, 154.0, 74.0, HitAction::OpenScreen(Screen::Home));

    // OS Hero card.
    let cx = 52.0;
    let cw = w - 104.0;
    canvas::draw_glass_card(pixmap, cx, 240.0, cw, 232.0, 42.0, Color::from_rgba8(24, 30, 58, 195), theme::glass_rim());
    canvas::fill_round_rect_gradient(pixmap, cx + 34.0, 286.0, 134.0, 134.0, 38.0, theme::accent_indigo(), theme::accent_cyan());
    fonts.draw_text_centered(pixmap, "A", cx + 101.0, 376.0, 74.0, theme::text_primary(), true);
    fonts.draw_text(pixmap, &format!("{} {}", snap.os_name, snap.os_version), cx + 204.0, 326.0, 42.0, theme::text_primary(), true);
    fonts.draw_text(pixmap, "Xiaomi Redmi Note 8 Pro (begonia)", cx + 204.0, 370.0, 26.0, theme::accent_cyan(), false);
    fonts.draw_text(pixmap, &snap.kernel, cx + 204.0, 412.0, 22.0, theme::text_secondary(), false);

    // Hardware gauges card.
    let gy = 508.0;
    canvas::draw_glass_card(pixmap, cx, gy, cw, 396.0, 40.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "РЕСУРСЫ И MT6785 PPM", cx + 38.0, gy + 54.0, 20.0, theme::text_muted(), true);
    draw_gauge_row(pixmap, fonts, cx + 38.0, gy + 86.0, cw - 76.0, "Процессор (8 ядер)", &format!("{:.1}%", snap.metrics.cpu_percent), (snap.metrics.cpu_percent / 100.0).clamp(0.03, 1.0), theme::accent_indigo());
    let ram_frac = if snap.metrics.ram_total_mb > 0 {
        snap.metrics.ram_used_mb as f32 / snap.metrics.ram_total_mb as f32
    } else {
        0.0
    };
    draw_gauge_row(
        pixmap,
        fonts,
        cx + 38.0,
        gy + 178.0,
        cw - 76.0,
        "Оперативная память",
        &format!("{} / {} MB", snap.metrics.ram_used_mb, snap.metrics.ram_total_mb),
        ram_frac.clamp(0.03, 1.0),
        theme::accent_cyan(),
    );
    draw_gauge_row(
        pixmap,
        fonts,
        cx + 38.0,
        gy + 270.0,
        cw - 76.0,
        "Кластеры MT6785",
        &format!(
            "L {} / B {} МГц • {:.0}°C",
            snap.metrics.little_freq_mhz.unwrap_or(0),
            snap.metrics.big_freq_mhz.unwrap_or(0),
            snap.metrics.soc_temp_c.unwrap_or(0.0)
        ),
        0.62,
        theme::accent_emerald(),
    );

    // Segmented performance profile picker.
    let py = 944.0;
    canvas::draw_glass_card(pixmap, cx, py, cw, 188.0, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "ПРОФИЛЬ ПРОИЗВОДИТЕЛЬНОСТИ", cx + 38.0, py + 52.0, 20.0, theme::text_muted(), true);
    let seg_w = (cw - 76.0 - 24.0) / 3.0;
    for (i, prof) in [PerfProfile::Eco, PerfProfile::Balanced, PerfProfile::Performance].into_iter().enumerate() {
        let sx = cx + 38.0 + i as f32 * (seg_w + 12.0);
        let sy = py + 78.0;
        let active = snap.perf_profile == prof;
        let accent = match prof {
            PerfProfile::Eco => theme::accent_emerald(),
            PerfProfile::Balanced => theme::accent_cyan(),
            PerfProfile::Performance => theme::accent_amber(),
        };
        canvas::fill_round_rect(
            pixmap,
            sx,
            sy,
            seg_w,
            78.0,
            24.0,
            if active { theme::with_alpha(accent, 0.28) } else { Color::from_rgba8(255, 255, 255, 16) },
        );
        canvas::stroke_round_rect(
            pixmap,
            sx,
            sy,
            seg_w,
            78.0,
            24.0,
            1.6,
            if active { accent } else { theme::glass_rim_soft() },
        );
        fonts.draw_text_centered(pixmap, prof.label_ru(), sx + seg_w * 0.5, sy + 49.0, 26.0, if active { accent } else { theme::text_secondary() }, true);
        push_hit(state, sx, sy, seg_w, 78.0, HitAction::SetPerfProfile(prof));
    }

    // Waydroid card.
    let wy = 1172.0;
    canvas::draw_glass_card(pixmap, cx, wy, cw, 208.0, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "СРЕДА ANDROID (WAYDROID)", cx + 38.0, wy + 52.0, 20.0, theme::text_muted(), true);
    fonts.draw_text(pixmap, "Запуск APK-приложений", cx + 38.0, wy + 106.0, 32.0, theme::text_primary(), true);
    fonts.draw_text(
        pixmap,
        if snap.radios.waydroid_running {
            "Контейнер запущен • иконки синхронизированы"
        } else {
            "Остановлен • экономия ~600 MB ОЗУ"
        },
        cx + 38.0,
        wy + 150.0,
        24.0,
        theme::text_secondary(),
        false,
    );
    let btn_x = cx + cw - 210.0;
    let btn_y = wy + 76.0;
    let wd_col = if snap.radios.waydroid_running { theme::accent_emerald() } else { theme::text_secondary() };
    canvas::fill_round_rect(pixmap, btn_x, btn_y, 172.0, 68.0, 34.0, theme::with_alpha(wd_col, 0.24));
    canvas::stroke_round_rect(pixmap, btn_x, btn_y, 172.0, 68.0, 34.0, 1.8, wd_col);
    fonts.draw_text_centered(
        pixmap,
        if snap.radios.waydroid_running { "ВКЛ" } else { "ВЫКЛ" },
        btn_x + 86.0,
        btn_y + 44.0,
        24.0,
        wd_col,
        true,
    );
    push_hit(state, btn_x, btn_y, 172.0, 68.0, HitAction::ToggleWaydroid);

    // System info rows.
    let iy = 1420.0;
    canvas::draw_glass_card(pixmap, cx, iy, cw, 336.0, 38.0, Color::from_rgba8(20, 26, 48, 175), theme::glass_rim());
    fonts.draw_text(pixmap, "АРХИТЕКТУРА ОБОЛОЧКИ", cx + 38.0, iy + 52.0, 20.0, theme::text_secondary(), true);
    let rows = [
        ("Оболочка", "aether-shell (Rust + tiny-skia)"),
        ("Демон", "aetherd (Unix socket IPC)"),
        ("Дисплей", "Wayland wlr-layer-shell / libhybris"),
        ("Приложения", "Linux .desktop + Waydroid APK"),
    ];
    for (i, (k, v)) in rows.into_iter().enumerate() {
        let ry = iy + 106.0 + i as f32 * 64.0;
        fonts.draw_text(pixmap, k, cx + 38.0, ry, 25.0, theme::text_primary(), false);
        fonts.draw_text_right(pixmap, v, cx + cw - 38.0, ry, 24.0, theme::accent_cyan(), true);
        if i < 3 {
            canvas::draw_line(pixmap, cx + 38.0, ry + 20.0, cx + cw - 38.0, ry + 20.0, 1.0, Color::from_rgba8(255, 255, 255, 18));
        }
    }

    draw_gesture_bar(pixmap, state, HitAction::OpenScreen(Screen::Home), Color::from_rgba8(255, 255, 255, 190));
}

fn draw_gauge_row(
    pixmap: &mut Pixmap,
    fonts: &FontPack,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    val: &str,
    frac: f32,
    color: Color,
) {
    fonts.draw_text(pixmap, label, x, y + 26.0, 26.0, theme::text_primary(), true);
    fonts.draw_text_right(pixmap, val, x + w, y + 26.0, 24.0, color, true);
    canvas::fill_round_rect(pixmap, x, y + 46.0, w, 18.0, 9.0, Color::from_rgba8(255, 255, 255, 24));
    canvas::fill_round_rect(pixmap, x, y + 46.0, (w * frac).max(20.0), 18.0, 9.0, color);
}

fn draw_toast(pixmap: &mut Pixmap, fonts: &FontPack, msg: &str) {
    let cx = SCREEN_W as f32 * 0.5;
    let tw = (fonts.measure_width(msg, 24.0, true) + 90.0).clamp(280.0, SCREEN_W as f32 - 120.0);
    canvas::draw_glass_card(pixmap, cx - tw * 0.5, 108.0, tw, 62.0, 31.0, Color::from_rgba8(14, 19, 38, 238), theme::accent_cyan());
    fonts.draw_text_centered(pixmap, msg, cx, 148.0, 24.0, theme::text_primary(), true);
}

fn darken_rgb(hex: u32) -> u32 {
    let r = (((hex >> 16) & 0xFF) * 62) / 100;
    let g = (((hex >> 8) & 0xFF) * 62) / 100;
    let b = ((hex & 0xFF) * 72) / 100;
    (r << 16) | (g << 8) | b
}
