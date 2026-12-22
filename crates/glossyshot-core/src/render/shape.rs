//! Rounded-corner clipping. A plain clip: no hairline or padding is added.

use tiny_skia::{FillRule, Mask, Path, PathBuilder, Pixmap, Transform};

/// A `w`×`h` rectangle with corner radius `r` (clamped to half the shorter side).
pub fn rounded_rect(w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    // Control-point offset that makes a cubic Bézier approximate a quarter circle.
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(r, 0.0);
    pb.line_to(w - r, 0.0);
    pb.cubic_to(w - r + k, 0.0, w, r - k, w, r);
    pb.line_to(w, h - r);
    pb.cubic_to(w, h - r + k, w - r + k, h, w - r, h);
    pb.line_to(r, h);
    pb.cubic_to(r - k, h, 0.0, h - r + k, 0.0, h - r);
    pb.line_to(0.0, r);
    pb.cubic_to(0.0, r - k, r - k, 0.0, r, 0.0);
    pb.close();
    pb.finish()
}

/// Make everything outside a rounded rectangle (the pixmap's own bounds) transparent, anti-aliased.
pub fn clip_rounded(pixmap: &mut Pixmap, radius: f32) {
    if radius <= 0.0 {
        return;
    }
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some(mut mask) = Mask::new(w, h) else {
        return;
    };
    let Some(path) = rounded_rect(w as f32, h as f32, radius) else {
        return;
    };
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());

    // Pixels are premultiplied, so scaling all four channels by the mask is correct.
    for (pixel, &coverage) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(mask.data())
    {
        if coverage < 255 {
            for channel in pixel {
                *channel = ((u16::from(*channel) * u16::from(coverage) + 127) / 255) as u8;
            }
        }
    }
}
