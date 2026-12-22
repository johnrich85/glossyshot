//! Draws an image into an arbitrary quadrilateral (perspective warp). tiny-skia only does affine
//! transforms (no perspective), so this part is hand-rolled.

use tiny_skia::Pixmap;

use super::geometry::{Homography, Point, bounds};

/// Draw all of `src` into `quad` (its top-left, top-right, bottom-right, bottom-left corners) on
/// `dest`. Overwrites `dest` pixels inside the quad, so `dest` should be an empty layer.
///
/// `supersample` takes 4 samples per pixel. Use it for tilted shots to smooth edges and
/// foreshortened areas; skip it for flat shots at whole-pixel positions to keep them pixel-exact.
pub fn warp(src: &Pixmap, dest: &mut Pixmap, quad: [Point; 4], supersample: bool) {
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    let src_corners = [(0.0, 0.0), (sw, 0.0), (sw, sh), (0.0, sh)];
    // Map from the destination back to the source, so every destination pixel gets a value.
    let Some(inverse) = Homography::from_quads(quad, src_corners) else {
        return;
    };

    let (dw, dh) = (dest.width(), dest.height());
    // Only visit destination pixels the quad can cover, clamped to the destination.
    let area = bounds(&quad);
    let x_start = area.min_x.floor().max(0.0) as u32;
    let x_end = area.max_x.ceil().min(dw as f32) as u32;
    let y_start = area.min_y.floor().max(0.0) as u32;
    let y_end = area.max_y.ceil().min(dh as f32) as u32;

    let samples: &[(f32, f32)] = if supersample {
        &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
    } else {
        &[(0.5, 0.5)]
    };
    let weight = 1.0 / samples.len() as f32;

    let src_data = src.data();
    let (src_w, src_h) = (src.width() as i32, src.height() as i32);
    let dest_data = dest.data_mut();

    for y in y_start..y_end {
        for x in x_start..x_end {
            let mut acc = [0f32; 4];
            for &(ox, oy) in samples {
                let Some((u, v)) = inverse.apply(x as f32 + ox, y as f32 + oy) else {
                    continue;
                };
                let px = bilinear(src_data, src_w, src_h, u - 0.5, v - 0.5);
                for (a, p) in acc.iter_mut().zip(px) {
                    *a += p;
                }
            }
            if acc[3] > 0.0 {
                let i = ((y * dw + x) * 4) as usize;
                for (c, a) in dest_data[i..i + 4].iter_mut().zip(acc) {
                    *c = (a * weight).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Sample premultiplied RGBA at a fractional pixel position; outside the image is transparent,
/// which gives the warped edges a natural 1px anti-aliased falloff.
#[inline]
fn bilinear(data: &[u8], w: i32, h: i32, u: f32, v: f32) -> [f32; 4] {
    if u <= -1.0 || v <= -1.0 || u >= w as f32 || v >= h as f32 {
        return [0.0; 4];
    }
    let (fx, fy) = (u.floor(), v.floor());
    let (tx, ty) = (u - fx, v - fy);
    let (x, y) = (fx as i32, fy as i32);

    let texel = |xx: i32, yy: i32| -> [f32; 4] {
        if xx < 0 || yy < 0 || xx >= w || yy >= h {
            return [0.0; 4];
        }
        let i = ((yy * w + xx) * 4) as usize;
        [
            f32::from(data[i]),
            f32::from(data[i + 1]),
            f32::from(data[i + 2]),
            f32::from(data[i + 3]),
        ]
    };
    let top_left = texel(x, y);
    let top_right = texel(x + 1, y);
    let bottom_left = texel(x, y + 1);
    let bottom_right = texel(x + 1, y + 1);

    let mut mixed = [0.0; 4];
    for c in 0..4 {
        let top = top_left[c] + (top_right[c] - top_left[c]) * tx;
        let bottom = bottom_left[c] + (bottom_right[c] - bottom_left[c]) * tx;
        mixed[c] = top + (bottom - top) * ty;
    }
    mixed
}
