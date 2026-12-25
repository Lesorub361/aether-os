use tiny_skia::Color;

/// Redmi Note 8 Pro (`begonia`) native panel resolution.
pub const SCREEN_W: u32 = 1080;
pub const SCREEN_H: u32 = 2340;

pub fn bg_deep() -> Color {
    Color::from_rgba8(7, 9, 18, 255)
}

pub fn glass_fill() -> Color {
    Color::from_rgba8(255, 255, 255, 22)
}

pub fn glass_rim() -> Color {
    Color::from_rgba8(255, 255, 255, 42)
}

pub fn glass_rim_soft() -> Color {
    Color::from_rgba8(255, 255, 255, 24)
}

pub fn text_primary() -> Color {
    Color::from_rgba8(244, 247, 255, 255)
}

pub fn text_secondary() -> Color {
    Color::from_rgba8(164, 176, 205, 255)
}

pub fn text_muted() -> Color {
    Color::from_rgba8(118, 130, 160, 255)
}

pub fn accent_indigo() -> Color {
    Color::from_rgba8(99, 102, 241, 255)
}

pub fn accent_cyan() -> Color {
    Color::from_rgba8(34, 211, 238, 255)
}

pub fn accent_emerald() -> Color {
    Color::from_rgba8(52, 211, 153, 255)
}

pub fn accent_amber() -> Color {
    Color::from_rgba8(251, 191, 36, 255)
}

pub fn accent_rose() -> Color {
    Color::from_rgba8(244, 63, 94, 255)
}

pub fn accent_violet() -> Color {
    Color::from_rgba8(167, 139, 250, 255)
}

pub fn rgb(hex: u32, alpha: u8) -> Color {
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    Color::from_rgba8(r, g, b, alpha)
}

pub fn with_alpha(c: Color, alpha: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), alpha.clamp(0.0, 1.0)).unwrap_or(c)
}
