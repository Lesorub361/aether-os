use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::canvas;

fn stroke_path(pixmap: &mut Pixmap, pb: PathBuilder, width: f32, color: Color) {
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

fn fill_path(pixmap: &mut Pixmap, pb: PathBuilder, color: Color) {
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

/// Crisp vector icons for unified Linux + Android + System apps (zero font glyph boxes).
pub fn draw_app_vector_icon(pixmap: &mut Pixmap, id: &str, name: &str, cx: f32, cy: f32, r: f32, col: Color) {
    let key = format!("{} {}", id.to_lowercase(), name.to_lowercase());
    let sw = (r * 0.14).max(3.2);

    if key.contains("phone") || key.contains("телефон") {
        // Stylized phone handset arc.
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.42, cy - r * 0.36);
        pb.cubic_to(cx - r * 0.56, cy - r * 0.02, cx - r * 0.02, cy + r * 0.56, cx + r * 0.36, cy + r * 0.42);
        pb.line_to(cx + r * 0.48, cy + r * 0.22);
        pb.line_to(cx + r * 0.24, cy + r * 0.08);
        pb.line_to(cx + r * 0.10, cy + r * 0.20);
        pb.cubic_to(cx - r * 0.08, cy + r * 0.10, cx - r * 0.18, cy, cx - r * 0.20, cy - r * 0.10);
        pb.line_to(cx - r * 0.08, cy - r * 0.24);
        pb.line_to(cx - r * 0.22, cy - r * 0.48);
        pb.close();
        fill_path(pixmap, pb, col);
    } else if key.contains("message") || key.contains("сообщен") || key.contains("chatty") {
        canvas::fill_round_rect(pixmap, cx - r * 0.52, cy - r * 0.38, r * 1.04, r * 0.68, r * 0.22, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.22, cy + r * 0.26);
        pb.line_to(cx - r * 0.38, cy + r * 0.50);
        pb.line_to(cx + r * 0.04, cy + r * 0.28);
        pb.close();
        fill_path(pixmap, pb, col);
    } else if key.contains("browser") || key.contains("браузер") || key.contains("firefox") {
        canvas::stroke_circle(pixmap, cx, cy, r * 0.46, sw, col);
        canvas::draw_line(pixmap, cx - r * 0.46, cy, cx + r * 0.46, cy, sw * 0.8, col);
        canvas::draw_line(pixmap, cx, cy - r * 0.46, cx, cy + r * 0.46, sw * 0.8, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy - r * 0.46);
        pb.cubic_to(cx - r * 0.32, cy - r * 0.15, cx - r * 0.32, cy + r * 0.15, cx, cy + r * 0.46);
        pb.cubic_to(cx + r * 0.32, cy + r * 0.15, cx + r * 0.32, cy - r * 0.15, cx, cy - r * 0.46);
        stroke_path(pixmap, pb, sw * 0.72, col);
    } else if key.contains("camera") || key.contains("камера") {
        canvas::fill_round_rect(pixmap, cx - r * 0.52, cy - r * 0.28, r * 1.04, r * 0.68, r * 0.18, col);
        canvas::fill_round_rect(pixmap, cx - r * 0.22, cy - r * 0.44, r * 0.44, r * 0.20, r * 0.08, col);
        canvas::fill_circle(pixmap, cx, cy + r * 0.06, r * 0.22, Color::from_rgba8(18, 22, 40, 210));
        canvas::fill_circle(pixmap, cx, cy + r * 0.06, r * 0.10, col);
    } else if key.contains("files") || key.contains("файл") || key.contains("nautilus") {
        canvas::fill_round_rect(pixmap, cx - r * 0.52, cy - r * 0.38, r * 0.46, r * 0.22, r * 0.08, col);
        canvas::fill_round_rect(pixmap, cx - r * 0.52, cy - r * 0.24, r * 1.04, r * 0.66, r * 0.16, col);
    } else if key.contains("term") || key.contains("термин") || key.contains("kgx") {
        canvas::stroke_round_rect(pixmap, cx - r * 0.52, cy - r * 0.38, r * 1.04, r * 0.76, r * 0.18, sw, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.26, cy - r * 0.16);
        pb.line_to(cx - r * 0.04, cy);
        pb.line_to(cx - r * 0.26, cy + r * 0.16);
        stroke_path(pixmap, pb, sw, col);
        canvas::draw_line(pixmap, cx + r * 0.04, cy + r * 0.16, cx + r * 0.28, cy + r * 0.16, sw, col);
    } else if key.contains("settings") || key.contains("настрой") {
        canvas::stroke_circle(pixmap, cx, cy, r * 0.30, sw * 1.35, col);
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::FRAC_PI_4;
            let x1 = cx + a.cos() * r * 0.36;
            let y1 = cy + a.sin() * r * 0.36;
            let x2 = cx + a.cos() * r * 0.50;
            let y2 = cy + a.sin() * r * 0.50;
            canvas::draw_line(pixmap, x1, y1, x2, y2, sw * 1.15, col);
        }
    } else if key.contains("taskmgr") || key.contains("диспет") || key.contains("monitor") {
        canvas::stroke_round_rect(pixmap, cx - r * 0.52, cy - r * 0.38, r * 1.04, r * 0.76, r * 0.18, sw, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.36, cy + r * 0.04);
        pb.line_to(cx - r * 0.14, cy + r * 0.04);
        pb.line_to(cx - r * 0.02, cy - r * 0.22);
        pb.line_to(cx + r * 0.12, cy + r * 0.22);
        pb.line_to(cx + r * 0.24, cy + r * 0.04);
        pb.line_to(cx + r * 0.36, cy + r * 0.04);
        stroke_path(pixmap, pb, sw * 0.92, col);
    } else if key.contains("telegram") {
        // Paper plane.
        let mut pb = PathBuilder::new();
        pb.move_to(cx + r * 0.48, cy - r * 0.34);
        pb.line_to(cx - r * 0.50, cy - r * 0.02);
        pb.line_to(cx - r * 0.12, cy + r * 0.12);
        pb.line_to(cx + r * 0.04, cy + r * 0.42);
        pb.line_to(cx + r * 0.20, cy + r * 0.22);
        pb.close();
        fill_path(pixmap, pb, col);
        canvas::draw_line(pixmap, cx + r * 0.42, cy - r * 0.28, cx - r * 0.08, cy + r * 0.12, sw * 0.7, Color::from_rgba8(14, 165, 233, 220));
    } else if key.contains("quantum") {
        // Orbiting quantum rings + core.
        canvas::stroke_circle(pixmap, cx, cy, r * 0.42, sw * 0.78, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.48, cy + r * 0.18);
        pb.cubic_to(cx - r * 0.16, cy - r * 0.56, cx + r * 0.32, cy - r * 0.44, cx + r * 0.48, cy - r * 0.18);
        stroke_path(pixmap, pb, sw * 0.78, col);
        canvas::fill_circle(pixmap, cx, cy, r * 0.16, col);
    } else if key.contains("youtube") {
        canvas::fill_round_rect(pixmap, cx - r * 0.52, cy - r * 0.34, r * 1.04, r * 0.68, r * 0.20, col);
        let mut pb = PathBuilder::new();
        pb.move_to(cx - r * 0.12, cy - r * 0.18);
        pb.line_to(cx + r * 0.22, cy);
        pb.line_to(cx - r * 0.12, cy + r * 0.18);
        pb.close();
        fill_path(pixmap, pb, Color::from_rgba8(244, 63, 94, 240));
    } else if key.contains("waydroid") {
        // Minimal Android robot head.
        canvas::draw_line(pixmap, cx - r * 0.22, cy - r * 0.22, cx - r * 0.34, cy - r * 0.44, sw * 0.8, col);
        canvas::draw_line(pixmap, cx + r * 0.22, cy - r * 0.22, cx + r * 0.34, cy - r * 0.44, sw * 0.8, col);
        canvas::fill_round_rect(pixmap, cx - r * 0.46, cy - r * 0.24, r * 0.92, r * 0.62, r * 0.34, col);
        canvas::fill_circle(pixmap, cx - r * 0.18, cy + r * 0.06, r * 0.07, Color::from_rgba8(22, 48, 30, 230));
        canvas::fill_circle(pixmap, cx + r * 0.18, cy + r * 0.06, r * 0.07, Color::from_rgba8(22, 48, 30, 230));
    } else {
        // Clean diamond fallback.
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy - r * 0.42);
        pb.line_to(cx + r * 0.42, cy);
        pb.line_to(cx, cy + r * 0.42);
        pb.line_to(cx - r * 0.42, cy);
        pb.close();
        fill_path(pixmap, pb, col);
    }
}

pub fn draw_tile_icon(pixmap: &mut Pixmap, tile_key: &str, cx: f32, cy: f32, r: f32, col: Color) {
    let sw = (r * 0.16).max(2.8);
    match tile_key {
        "wifi" => {
            canvas::fill_circle(pixmap, cx, cy + r * 0.30, r * 0.11, col);
            let mut p1 = PathBuilder::new();
            p1.move_to(cx - r * 0.28, cy + r * 0.06);
            p1.cubic_to(cx - r * 0.10, cy - r * 0.14, cx + r * 0.10, cy - r * 0.14, cx + r * 0.28, cy + r * 0.06);
            stroke_path(pixmap, p1, sw, col);
            let mut p2 = PathBuilder::new();
            p2.move_to(cx - r * 0.48, cy - r * 0.14);
            p2.cubic_to(cx - r * 0.18, cy - r * 0.46, cx + r * 0.18, cy - r * 0.46, cx + r * 0.48, cy - r * 0.14);
            stroke_path(pixmap, p2, sw, col);
        }
        "bt" => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.22, cy - r * 0.22);
            pb.line_to(cx + r * 0.24, cy + r * 0.22);
            pb.line_to(cx, cy + r * 0.46);
            pb.line_to(cx, cy - r * 0.46);
            pb.line_to(cx + r * 0.24, cy - r * 0.22);
            pb.line_to(cx - r * 0.22, cy + r * 0.22);
            stroke_path(pixmap, pb, sw, col);
        }
        "waydroid" => draw_app_vector_icon(pixmap, "waydroid", "", cx, cy, r * 1.05, col),
        "ppm" => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx + r * 0.10, cy - r * 0.48);
            pb.line_to(cx - r * 0.28, cy + r * 0.06);
            pb.line_to(cx + r * 0.04, cy + r * 0.06);
            pb.line_to(cx - r * 0.10, cy + r * 0.48);
            pb.line_to(cx + r * 0.28, cy - r * 0.06);
            pb.line_to(cx - r * 0.04, cy - r * 0.06);
            pb.close();
            fill_path(pixmap, pb, col);
        }
        "torch" => {
            canvas::fill_round_rect(pixmap, cx - r * 0.16, cy - r * 0.06, r * 0.32, r * 0.54, r * 0.10, col);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.28, cy - r * 0.36);
            pb.line_to(cx + r * 0.28, cy - r * 0.36);
            pb.line_to(cx + r * 0.16, cy - r * 0.08);
            pb.line_to(cx - r * 0.16, cy - r * 0.08);
            pb.close();
            fill_path(pixmap, pb, col);
        }
        "rotate" => {
            canvas::stroke_circle(pixmap, cx, cy, r * 0.36, sw, col);
            let mut pb = PathBuilder::new();
            pb.move_to(cx + r * 0.22, cy - r * 0.44);
            pb.line_to(cx + r * 0.48, cy - r * 0.24);
            pb.line_to(cx + r * 0.18, cy - r * 0.16);
            pb.close();
            fill_path(pixmap, pb, col);
        }
        "airplane" => {
            canvas::draw_line(pixmap, cx, cy - r * 0.44, cx, cy + r * 0.44, sw * 1.1, col);
            canvas::draw_line(pixmap, cx - r * 0.46, cy + r * 0.04, cx + r * 0.46, cy + r * 0.04, sw * 1.1, col);
            canvas::draw_line(pixmap, cx - r * 0.20, cy + r * 0.34, cx + r * 0.20, cy + r * 0.34, sw, col);
        }
        _ => draw_app_vector_icon(pixmap, "settings", "", cx, cy, r * 1.0, col),
    }
}

pub fn draw_chevron_down(pixmap: &mut Pixmap, cx: f32, cy: f32, size: f32, col: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx - size, cy - size * 0.4);
    pb.line_to(cx, cy + size * 0.45);
    pb.line_to(cx + size, cy - size * 0.4);
    stroke_path(pixmap, pb, 2.8, col);
}

pub fn draw_lightning(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, col: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r * 0.15, cy - r);
    pb.line_to(cx - r * 0.55, cy + r * 0.10);
    pb.line_to(cx + r * 0.05, cy + r * 0.10);
    pb.line_to(cx - r * 0.15, cy + r);
    pb.line_to(cx + r * 0.55, cy - r * 0.10);
    pb.line_to(cx - r * 0.05, cy - r * 0.10);
    pb.close();
    fill_path(pixmap, pb, col);
}
