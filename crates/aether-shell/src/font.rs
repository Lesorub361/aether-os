use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::fs;
use tiny_skia::{Color, Pixmap};

pub struct FontPack {
    regular: Vec<u8>,
    bold: Vec<u8>,
}

impl FontPack {
    /// Load clean Cyrillic + Latin sans-serif fonts from the system.
    pub fn load_system() -> Result<Self, String> {
        let regular_candidates = [
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
            "/system/fonts/Roboto-Regular.ttf",
        ];
        let bold_candidates = [
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
            "/system/fonts/Roboto-Bold.ttf",
        ];

        let regular = read_first(&regular_candidates)
            .ok_or_else(|| "Не найден системный TTF-шрифт (установите fonts-dejavu-core или fonts-noto-core)".to_string())?;
        let bold = read_first(&bold_candidates).unwrap_or_else(|| regular.clone());

        Ok(Self { regular, bold })
    }

    pub fn regular_ref(&self) -> FontRef<'_> {
        FontRef::try_from_slice(&self.regular).expect("valid regular font")
    }

    pub fn bold_ref(&self) -> FontRef<'_> {
        FontRef::try_from_slice(&self.bold).expect("valid bold font")
    }

    pub fn measure_width(&self, text: &str, px: f32, bold: bool) -> f32 {
        let font = if bold { self.bold_ref() } else { self.regular_ref() };
        let scaled = font.as_scaled(PxScale::from(px));
        let mut w = 0.0f32;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            w += scaled.h_advance(gid);
            prev = Some(gid);
        }
        w
    }

    pub fn draw_text(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        x: f32,
        y_baseline: f32,
        px: f32,
        color: Color,
        bold: bool,
    ) {
        let font = if bold { self.bold_ref() } else { self.regular_ref() };
        let scaled = font.as_scaled(PxScale::from(px));
        let cr = color.red();
        let cg = color.green();
        let cb = color.blue();
        let ca = color.alpha();

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let data = pixmap.data_mut();

        let mut cursor_x = x;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                cursor_x += scaled.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(PxScale::from(px), ab_glyph::point(cursor_x, y_baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px_x = bounds.min.x as i32 + gx as i32;
                    let px_y = bounds.min.y as i32 + gy as i32;
                    if px_x < 0 || px_y < 0 || px_x >= pw || px_y >= ph {
                        return;
                    }
                    let src_a = (cov * ca).clamp(0.0, 1.0);
                    if src_a <= 0.002 {
                        return;
                    }
                    let idx = ((px_y * pw + px_x) * 4) as usize;
                    // `tiny-skia` uses premultiplied RGBA8.
                    let dst_r = data[idx] as f32 / 255.0;
                    let dst_g = data[idx + 1] as f32 / 255.0;
                    let dst_b = data[idx + 2] as f32 / 255.0;
                    let dst_a = data[idx + 3] as f32 / 255.0;
                    let inv_a = 1.0 - src_a;
                    let out_r = (cr * src_a + dst_r * inv_a).clamp(0.0, 1.0);
                    let out_g = (cg * src_a + dst_g * inv_a).clamp(0.0, 1.0);
                    let out_b = (cb * src_a + dst_b * inv_a).clamp(0.0, 1.0);
                    let out_a = (src_a + dst_a * inv_a).clamp(0.0, 1.0);
                    data[idx] = (out_r * 255.0 + 0.5) as u8;
                    data[idx + 1] = (out_g * 255.0 + 0.5) as u8;
                    data[idx + 2] = (out_b * 255.0 + 0.5) as u8;
                    data[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                });
            }
            cursor_x += scaled.h_advance(gid);
            prev = Some(gid);
        }
    }

    pub fn draw_text_centered(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        cx: f32,
        y_baseline: f32,
        px: f32,
        color: Color,
        bold: bool,
    ) {
        let w = self.measure_width(text, px, bold);
        self.draw_text(pixmap, text, cx - w * 0.5, y_baseline, px, color, bold);
    }

    pub fn draw_text_right(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        right_x: f32,
        y_baseline: f32,
        px: f32,
        color: Color,
        bold: bool,
    ) {
        let w = self.measure_width(text, px, bold);
        self.draw_text(pixmap, text, right_x - w, y_baseline, px, color, bold);
    }
}

fn read_first(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            if FontRef::try_from_slice(&bytes).is_ok() {
                return Some(bytes);
            }
        }
    }
    None
}
