//! Drop shadows, built from the shot's final alpha. Because the shadow is the blurred
//! silhouette of the already rounded and tilted shot, it follows rounded corners, perspective and
//! any transparency in the screenshot itself.

use tiny_skia::Pixmap;

use crate::scene::{Intensity, Light, Shadow, ShadowStyle};

/// Dark navy reads softer than pure black on coloured backgrounds.
const COLOR: [f32; 3] = [10.0, 16.0, 34.0];

/// One blurred, offset copy of the silhouette. Sizes are fractions of the shot's size.
struct Layer {
    blur: f32,
    offset: f32,
    opacity: f32,
}

/// Paint the shadow of `shot_layer` (a canvas-sized layer holding the drawn shot) onto `canvas`.
/// `size` is the shot's typical dimension in px, so shadows scale with the shot.
pub fn cast(canvas: &mut Pixmap, shot_layer: &Pixmap, shadow: Shadow, size: f32) {
    let layers: &[Layer] = match shadow.style {
        ShadowStyle::None => return,
        ShadowStyle::Tight => &[Layer { blur: 0.014, offset: 0.016, opacity: 0.45 }],
        ShadowStyle::Float => &[
            Layer { blur: 0.008, offset: 0.010, opacity: 0.22 },
            Layer { blur: 0.055, offset: 0.055, opacity: 0.42 },
        ],
        ShadowStyle::Crisp => &[Layer { blur: 0.007, offset: 0.024, opacity: 0.48 }],
        ShadowStyle::Hard => &[Layer { blur: 0.0, offset: 0.024, opacity: 0.40 }],
    };
    let strength = match shadow.intensity {
        Intensity::Low => 0.45,
        Intensity::Medium => 1.0,
        Intensity::High => 1.75,
    };
    let direction = match shadow.light {
        Light::Top => (0.0, 1.0),
        Light::TopLeft => (0.75, 0.75),
        Light::TopRight => (-0.75, 0.75),
        Light::Left => (1.0, 0.2),
        Light::Right => (-1.0, 0.2),
        Light::Bottom => (0.0, -1.0),
        Light::BottomLeft => (0.75, -0.75),
        Light::BottomRight => (-0.75, -0.75),
    };

    let (w, h) = (canvas.width() as usize, canvas.height() as usize);
    let alpha: Vec<f32> = shot_layer
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from(p[3]) / 255.0)
        .collect();

    for layer in layers {
        let mut blurred = alpha.clone();
        blur(&mut blurred, w, h, (layer.blur * size).round() as usize);
        let dx = (direction.0 * layer.offset * size).round() as isize;
        let dy = (direction.1 * layer.offset * size).round() as isize;
        composite(
            canvas,
            &blurred,
            dx,
            dy,
            (layer.opacity * strength).min(1.0),
        );
    }
}

/// Source-over a shadow mask (shifted by dx, dy) onto the canvas in `COLOR`.
fn composite(canvas: &mut Pixmap, mask: &[f32], dx: isize, dy: isize, opacity: f32) {
    let (w, h) = (canvas.width() as isize, canvas.height() as isize);
    let data = canvas.data_mut();
    for y in 0..h {
        let sy = y - dy;
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..w {
            let sx = x - dx;
            if sx < 0 || sx >= w {
                continue;
            }
            let a = mask[(sy * w + sx) as usize] * opacity;
            if a <= 0.0 {
                continue;
            }
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                data[i + c] = (f32::from(data[i + c]) * (1.0 - a) + COLOR[c] * a).round() as u8;
            }
            data[i + 3] = (f32::from(data[i + 3]) * (1.0 - a) + 255.0 * a).round() as u8;
        }
    }
}

/// Approximate Gaussian blur (standard deviation ≈ `radius`): three box blurs in each direction.
/// Outside the buffer counts as zero.
fn blur(buf: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    let mut line = Vec::with_capacity(w.max(h));
    let mut prefix = Vec::with_capacity(w.max(h) + 1);
    let mut column = vec![0f32; h];
    for _ in 0..3 {
        for y in 0..h {
            line.clear();
            line.extend_from_slice(&buf[y * w..(y + 1) * w]);
            box_blur_line(&line, &mut buf[y * w..(y + 1) * w], radius, &mut prefix);
        }
        for x in 0..w {
            line.clear();
            line.extend((0..h).map(|y| buf[y * w + x]));
            box_blur_line(&line, &mut column, radius, &mut prefix);
            for (y, v) in column.iter().enumerate() {
                buf[y * w + x] = *v;
            }
        }
    }
}

fn box_blur_line(input: &[f32], output: &mut [f32], radius: usize, prefix: &mut Vec<f32>) {
    let n = input.len();
    prefix.clear();
    prefix.push(0.0);
    let mut sum = 0.0;
    for v in input {
        sum += v;
        prefix.push(sum);
    }
    let scale = 1.0 / (2 * radius + 1) as f32;
    for (i, out) in output.iter_mut().enumerate() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(n);
        *out = (prefix[hi] - prefix[lo]) * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_spreads_but_keeps_total() {
        let (w, h) = (41, 41);
        let mut buf = vec![0f32; w * h];
        buf[20 * w + 20] = 1.0;
        blur(&mut buf, w, h, 3);
        let total: f32 = buf.iter().sum();
        assert!((total - 1.0).abs() < 1e-3);
        assert!(buf[20 * w + 20] < 0.1);
        assert!(buf[20 * w + 23] > 0.0);
    }
}
