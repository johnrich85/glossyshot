//! Backgrounds, generated in code: gradients, mesh-style colour blobs and grain.

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

use crate::scene::{
    Background, BackgroundFinish, BackgroundPattern, BackgroundPreset, BackgroundStyle,
};

/// Check the background can be drawn (e.g. the colour parses) before doing any heavy work.
pub fn validate(background: &Background) -> Result<(), String> {
    match &background.style {
        BackgroundStyle::Preset(_) => Ok(()),
        BackgroundStyle::Color(hex) => {
            if parse_hex(hex).is_some() {
                Ok(())
            } else {
                Err(format!(
                    "background.style must be a preset name or a hex colour like #1e293b, got {hex:?}"
                ))
            }
        }
    }
}

pub fn paint(pixmap: &mut Pixmap, background: &Background) {
    match &background.style {
        // Nothing at all is painted: no pattern or finish either.
        BackgroundStyle::Preset(BackgroundPreset::Transparent) => return,
        BackgroundStyle::Preset(preset) => paint_preset(pixmap, *preset),
        BackgroundStyle::Color(hex) => {
            if let Some(color) = parse_hex(hex) {
                pixmap.fill(color);
            }
        }
    }

    if background.pattern != BackgroundPattern::None {
        draw_pattern(pixmap, background.pattern);
    }

    match background.finish {
        BackgroundFinish::Default => {}
        BackgroundFinish::Sheen => sheen(pixmap),
        BackgroundFinish::Grain => grain(pixmap),
    }
}

fn paint_preset(pixmap: &mut Pixmap, preset: BackgroundPreset) {
    match preset {
        BackgroundPreset::Transparent => {}
        BackgroundPreset::Dusk => {
            linear(
                pixmap,
                Direction::Down,
                &[(0.0, 0x56657f), (0.55, 0xc49a8e), (1.0, 0xf6b26b)],
            );
        }
        BackgroundPreset::Berry => mesh(
            pixmap,
            0xc084fc,
            &[
                Blob { x: 0.05, y: 0.05, radius: 0.7, color: 0x8b5cf6 },
                Blob { x: 0.95, y: 0.15, radius: 0.75, color: 0xf472b6 },
                Blob { x: 0.15, y: 0.95, radius: 0.75, color: 0xfb923c },
                Blob { x: 0.9, y: 0.9, radius: 0.6, color: 0xfda4af },
            ],
        ),
        BackgroundPreset::Lagoon => mesh(
            pixmap,
            0x1e3a8a,
            &[
                Blob { x: 0.0, y: 0.0, radius: 0.8, color: 0x6366f1 },
                Blob { x: 1.0, y: 0.2, radius: 0.7, color: 0x38bdf8 },
                Blob { x: 0.3, y: 1.0, radius: 0.8, color: 0x14b8a6 },
            ],
        ),
        BackgroundPreset::Apricot => {
            linear(
                pixmap,
                Direction::Down,
                &[(0.0, 0x9ca3af), (0.6, 0xf5cdb4), (1.0, 0xfba67e)],
            );
            mesh_blobs(
                pixmap,
                &[Blob { x: 0.85, y: 0.85, radius: 0.6, color: 0xfb923c }],
            );
        }
        BackgroundPreset::Meadow => mesh(
            pixmap,
            0xa7f3d0,
            &[
                Blob { x: 0.0, y: 0.0, radius: 0.7, color: 0x34d399 },
                Blob { x: 1.0, y: 0.1, radius: 0.6, color: 0xbef264 },
                Blob { x: 0.5, y: 1.0, radius: 0.8, color: 0x22d3ee },
            ],
        ),
        BackgroundPreset::Abyss => mesh(
            pixmap,
            0x0b1020,
            &[
                Blob { x: 0.5, y: -0.1, radius: 0.8, color: 0x1e40af },
                Blob { x: 1.0, y: 1.0, radius: 0.7, color: 0x6d28d9 },
            ],
        ),
        // From uiGradients (uigradients.com), drawn left to right as they are there.
        BackgroundPreset::WinterWoods => even(pixmap, &[0x333333, 0xa2ab58, 0xa43931]),
        BackgroundPreset::PeachSea => even(pixmap, &[0xe6ae8c, 0xa8cecf]),
        BackgroundPreset::BlueRed => even(pixmap, &[0x36b1c7, 0x960b33]),
        BackgroundPreset::PiggyPink => even(pixmap, &[0xee9ca7, 0xffdde1]),
        BackgroundPreset::CoolBlues => even(pixmap, &[0x2193b0, 0x6dd5ed]),
    }
}

fn rgb(hex: u32, alpha: f32) -> Color {
    Color::from_rgba8(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
        (alpha * 255.0) as u8,
    )
}

fn parse_hex(s: &str) -> Option<Color> {
    let s = s.strip_prefix('#')?;
    let digits = match s.len() {
        3 => s.chars().flat_map(|c| [c, c]).collect(),
        6 => s.to_string(),
        _ => return None,
    };
    let value = u32::from_str_radix(&digits, 16).ok()?;
    Some(rgb(value, 1.0))
}

fn fill_with(pixmap: &mut Pixmap, shader: Shader) {
    let rect = Rect::from_xywh(0.0, 0.0, pixmap.width() as f32, pixmap.height() as f32);
    let Some(rect) = rect else {
        return;
    };
    let paint = Paint { shader, anti_alias: false, ..Paint::default() };
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

#[derive(Clone, Copy)]
enum Direction {
    Down,
    Right,
}

/// Left-to-right gradient through evenly spaced colours.
fn even(pixmap: &mut Pixmap, colours: &[u32]) {
    let last = (colours.len() - 1).max(1) as f32;
    let stops: Vec<_> = colours
        .iter()
        .enumerate()
        .map(|(i, &hex)| (i as f32 / last, hex))
        .collect();
    linear(pixmap, Direction::Right, &stops);
}

/// Linear gradient through `(position 0..1, colour)` stops.
fn linear(pixmap: &mut Pixmap, direction: Direction, stops: &[(f32, u32)]) {
    let end = match direction {
        Direction::Down => Point::from_xy(0.0, pixmap.height() as f32),
        Direction::Right => Point::from_xy(pixmap.width() as f32, 0.0),
    };
    let stops = stops
        .iter()
        .map(|&(pos, hex)| GradientStop::new(pos, rgb(hex, 1.0)))
        .collect();
    let start = Point::from_xy(0.0, 0.0);
    let shader = LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity());
    let Some(shader) = shader else {
        return;
    };
    fill_with(pixmap, shader);
}

/// A soft circle of colour that fades out to its edge. Position and radius are fractions of the
/// canvas (0.0–1.0; a little outside is fine), so blobs scale with the image.
#[derive(Clone, Copy)]
struct Blob {
    x: f32,
    y: f32,
    radius: f32,
    color: u32,
}

/// A "mesh gradient" look: a base colour with large soft blobs of colour on top.
fn mesh(pixmap: &mut Pixmap, base: u32, blobs: &[Blob]) {
    pixmap.fill(rgb(base, 1.0));
    mesh_blobs(pixmap, blobs);
}

fn mesh_blobs(pixmap: &mut Pixmap, blobs: &[Blob]) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let size = w.max(h);
    for blob in blobs {
        let centre = Point::from_xy(blob.x * w, blob.y * h);
        let stops = vec![
            GradientStop::new(0.0, rgb(blob.color, 1.0)),
            GradientStop::new(0.5, rgb(blob.color, 0.55)),
            GradientStop::new(1.0, rgb(blob.color, 0.0)),
        ];
        let radius = blob.radius * size;
        let shader = RadialGradient::new(
            centre,
            centre,
            radius,
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        );
        let Some(shader) = shader else {
            continue;
        };
        fill_with(pixmap, shader);
    }
}

/// Choose a subtle light or dark ink based on the background's average brightness.
fn pattern_color(pixmap: &Pixmap) -> Color {
    let data = pixmap.data();
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for px in data.as_chunks::<4>().0.iter().step_by(17) {
        if px[3] > 0 {
            let luma =
                0.299 * f64::from(px[0]) + 0.587 * f64::from(px[1]) + 0.114 * f64::from(px[2]);
            sum += luma;
            count += 1;
        }
    }
    let avg = if count > 0 { sum / count as f64 } else { 128.0 };
    if avg < 140.0 {
        Color::from_rgba8(255, 255, 255, 38)
    } else {
        Color::from_rgba8(15, 23, 42, 32)
    }
}

fn draw_pattern(pixmap: &mut Pixmap, pattern: BackgroundPattern) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let step = (w.max(h) / 36.0).clamp(18.0, 44.0).round();
    let mut paint = Paint::default();
    paint.set_color(pattern_color(pixmap));
    // Straight lines on whole pixels are crisper without it.
    paint.anti_alias = matches!(pattern, BackgroundPattern::Dots | BackgroundPattern::Lines);

    match pattern {
        BackgroundPattern::None => {}
        BackgroundPattern::Dots => {
            let Some(path) = dots(w, h, step) else { return };
            let rule = FillRule::Winding;
            pixmap.fill_path(&path, &paint, rule, Transform::identity(), None);
        }
        BackgroundPattern::Grid => stroke(pixmap, grid(w, h, step), &paint, 1.0),
        BackgroundPattern::Lines => stroke(pixmap, diagonal_lines(w, h, step), &paint, 1.2),
        BackgroundPattern::Crosses => stroke(pixmap, crosses(w, h, step), &paint, 1.2),
    }
}

fn stroke(pixmap: &mut Pixmap, path: Option<Path>, paint: &Paint, width: f32) {
    let Some(path) = path else { return };
    let stroke = Stroke { width, ..Stroke::default() };
    pixmap.stroke_path(&path, paint, &stroke, Transform::identity(), None);
}

fn dots(w: f32, h: f32, step: f32) -> Option<Path> {
    let radius = (step * 0.085).max(1.5);
    let mut pb = PathBuilder::new();
    let mut y = step * 0.5;
    while y < h {
        let mut x = step * 0.5;
        while x < w {
            pb.push_circle(x, y, radius);
            x += step;
        }
        y += step;
    }
    pb.finish()
}

fn grid(w: f32, h: f32, step: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let mut x = step;
    while x < w {
        pb.move_to(x + 0.5, 0.0);
        pb.line_to(x + 0.5, h);
        x += step;
    }
    let mut y = step;
    while y < h {
        pb.move_to(0.0, y + 0.5);
        pb.line_to(w, y + 0.5);
        y += step;
    }
    pb.finish()
}

fn diagonal_lines(w: f32, h: f32, step: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let mut x = -h;
    while x < w + h {
        pb.move_to(x, 0.0);
        pb.line_to(x - h, h);
        x += step;
    }
    pb.finish()
}

fn crosses(w: f32, h: f32, step: f32) -> Option<Path> {
    let gap = (step * 1.35).round();
    let arm = (step * 0.14).max(3.0).round();
    let mut pb = PathBuilder::new();
    let mut y = gap * 0.5;
    while y < h {
        let mut x = gap * 0.5;
        while x < w {
            let cx = x.round() + 0.5;
            let cy = y.round() + 0.5;
            pb.move_to(cx - arm, cy);
            pb.line_to(cx + arm, cy);
            pb.move_to(cx, cy - arm);
            pb.line_to(cx, cy + arm);
            x += gap;
        }
        y += gap;
    }
    pb.finish()
}

/// Diagonal studio-light sheen across the background.
fn sheen(pixmap: &mut Pixmap) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let stops = vec![
        GradientStop::new(0.0, rgb(0xffffff, 0.18)),
        GradientStop::new(0.35, rgb(0xffffff, 0.07)),
        GradientStop::new(0.50, rgb(0xffffff, 0.0)),
        GradientStop::new(0.62, rgb(0xffffff, 0.13)),
        GradientStop::new(0.78, rgb(0xffffff, 0.0)),
        GradientStop::new(1.0, rgb(0x0f172a, 0.10)),
    ];
    let start = Point::from_xy(0.0, 0.0);
    let end = Point::from_xy(w, h);
    let shader = LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity());
    let Some(shader) = shader else {
        return;
    };
    fill_with(pixmap, shader);
}

/// Deterministic film grain (same input, same output), so renders are reproducible.
fn grain(pixmap: &mut Pixmap) {
    for (i, px) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let alpha = f32::from(px[3]) / 255.0;
        let noise = (hash(i as u32) as f32 / u32::MAX as f32 - 0.5) * 14.0 * alpha;
        let max = f32::from(px[3]);
        for c in &mut px[..3] {
            *c = (f32::from(*c) + noise).round().clamp(0.0, max) as u8;
        }
    }
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colours() {
        assert!(parse_hex("#fff").is_some());
        assert!(parse_hex("#1e293b").is_some());
        assert!(parse_hex("1e293b").is_none());
        assert!(parse_hex("#12345").is_none());
        assert!(parse_hex("#gggggg").is_none());
    }

    fn painted(color: &str, pattern: BackgroundPattern, finish: BackgroundFinish) -> Vec<u8> {
        let style = BackgroundStyle::Color(color.into());
        let background = Background { style, pattern, finish };
        let mut pixmap = Pixmap::new(120, 120).unwrap();
        paint(&mut pixmap, &background);
        pixmap.take()
    }

    #[test]
    fn patterns_and_finishes_modify_background() {
        let patterns = [
            BackgroundPattern::Dots,
            BackgroundPattern::Grid,
            BackgroundPattern::Lines,
            BackgroundPattern::Crosses,
        ];
        for color in ["#0f172a", "#f8fafc"] {
            let plain = painted(color, BackgroundPattern::None, BackgroundFinish::Default);
            for pattern in patterns {
                let out = painted(color, pattern, BackgroundFinish::Default);
                assert_ne!(out, plain, "{color} {pattern:?}");
            }
            for finish in [BackgroundFinish::Sheen, BackgroundFinish::Grain] {
                let out = painted(color, BackgroundPattern::None, finish);
                assert_ne!(out, plain, "{color} {finish:?}");
            }
        }
    }
}
