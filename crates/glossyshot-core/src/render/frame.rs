//! Window frames: a title bar drawn on top of the screenshot, before it is sized and styled.

use std::borrow::Cow;

use image::RgbaImage;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use super::shape::rounded_rect;
use crate::scene::Frame;

/// Title bar height as a fraction of the screenshot's width, with a floor for tiny images.
const BAR_HEIGHT: f32 = 0.04;
const MIN_BAR_HEIGHT: u32 = 16;

const MACOS_BAR: [u8; 3] = [236, 236, 238];
const HAIRLINE: [u8; 3] = [214, 214, 218];
/// macOS close, minimise, zoom.
const WINDOW_BUTTONS: [[u8; 3]; 3] = [[255, 95, 87], [254, 188, 46], [40, 200, 64]];
/// The browser toolbar, after Chrome on Windows.
const BROWSER_BAR: [u8; 3] = [255, 255, 255];
const ADDRESS_BAR: [u8; 3] = [235, 240, 249];
const ARROWS: [u8; 3] = [154, 157, 162];
const TOOLBAR_ICONS: [u8; 3] = [68, 71, 70];

/// The screenshot with its frame's title bar added on top. `Cow` (≈ "maybe a copy") lets the
/// no-frame case hand back the original image without copying it.
pub fn apply(image: &RgbaImage, frame: Frame) -> Cow<'_, RgbaImage> {
    if frame == Frame::None {
        return Cow::Borrowed(image);
    }
    let width = image.width();
    let bar_height = ((width as f32 * BAR_HEIGHT).round() as u32).max(MIN_BAR_HEIGHT);
    let Some(bar) = draw_bar(width, bar_height, frame) else {
        return Cow::Borrowed(image);
    };

    let mut framed = RgbaImage::new(width, bar_height + image.height());
    // The bar is fully opaque, so tiny-skia's premultiplied pixels are already plain RGBA.
    let bar_bytes = bar.data();
    framed.as_mut()[..bar_bytes.len()].copy_from_slice(bar_bytes);
    image::imageops::replace(&mut framed, image, 0, i64::from(bar_height));
    Cow::Owned(framed)
}

fn draw_bar(width: u32, height: u32, frame: Frame) -> Option<Pixmap> {
    let mut bar = Pixmap::new(width, height)?;
    let (w, h) = (width as f32, height as f32);
    let bar_color = match frame {
        Frame::Browser => BROWSER_BAR,
        Frame::None | Frame::Macos => MACOS_BAR,
    };
    let background = paint(bar_color);
    let whole_bar = Rect::from_xywh(0.0, 0.0, w, h)?;
    bar.fill_rect(whole_bar, &background, Transform::identity(), None);
    let hairline = paint(HAIRLINE);
    let bottom_line = Rect::from_xywh(0.0, h - 1.0, w, 1.0)?;
    bar.fill_rect(bottom_line, &hairline, Transform::identity(), None);

    match frame {
        Frame::None => {}
        Frame::Macos => draw_window_buttons(&mut bar, h),
        Frame::Browser => draw_browser_toolbar(&mut bar, w, h),
    }
    Some(bar)
}

/// macOS window buttons, spaced like the real ones: 12pt dots, 20pt apart, on a 28pt bar.
fn draw_window_buttons(bar: &mut Pixmap, h: f32) {
    let radius = h * 0.22;
    let first_x = h * 0.7;
    let step = h * 0.72;
    for (i, color) in WINDOW_BUTTONS.iter().enumerate() {
        let x = first_x + step * i as f32;
        let Some(dot) = PathBuilder::from_circle(x, h / 2.0, radius) else {
            continue;
        };
        bar.fill_path(
            &dot,
            &paint(*color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// Back, forward and reload, then an address bar filling the width up to a "more" menu.
fn draw_browser_toolbar(bar: &mut Pixmap, w: f32, h: f32) {
    let y = h / 2.0;
    draw_arrow(bar, h * 0.6, y, h, -1.0);
    draw_arrow(bar, h * 1.4, y, h, 1.0);
    draw_reload(bar, h * 2.2, y, h);
    draw_address_bar(bar, h * 2.85, w - h * 1.0, h);
    draw_menu_dots(bar, w - h * 0.5, y, h);
}

/// A navigation arrow centred on (x, y). `direction` is -1 for back, 1 for forward.
fn draw_arrow(bar: &mut Pixmap, x: f32, y: f32, h: f32, direction: f32) {
    let half = h * 0.15;
    let tip = x + half * direction;
    let mut pb = PathBuilder::new();
    pb.move_to(x - half * direction, y);
    pb.line_to(tip, y);
    pb.move_to(x, y - half);
    pb.line_to(tip, y);
    pb.line_to(x, y + half);
    stroke_icon(bar, pb, ARROWS, h);
}

/// A reload icon centred on (x, y): most of a circle, with an arrowhead at its upper right.
fn draw_reload(bar: &mut Pixmap, x: f32, y: f32, h: f32) {
    let radius = h * 0.15;
    let mut pb = PathBuilder::new();
    // Drawn as short straight steps, from just above 3 o'clock, back over the top and round.
    const STEPS: i32 = 32;
    for step in 0..=STEPS {
        let degrees = -20.0 - 305.0 * step as f32 / STEPS as f32;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (px, py) = (x + radius * cos, y + radius * sin);
        if step == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    let (corner_x, corner_y) = (x + radius, y - radius * 0.3);
    pb.move_to(corner_x, corner_y - radius * 0.8);
    pb.line_to(corner_x, corner_y);
    pb.line_to(corner_x - radius * 0.8, corner_y);
    stroke_icon(bar, pb, TOOLBAR_ICONS, h);
}

fn draw_address_bar(bar: &mut Pixmap, left: f32, right: f32, h: f32) {
    let height = h * 0.68;
    let width = right - left;
    // Too narrow for a pill (a tiny image).
    if width <= height {
        return;
    }
    let Some(pill) = rounded_rect(width, height, height / 2.0) else {
        return;
    };
    let at = Transform::from_translate(left, (h - height) / 2.0);
    bar.fill_path(&pill, &paint(ADDRESS_BAR), FillRule::Winding, at, None);
}

fn draw_menu_dots(bar: &mut Pixmap, x: f32, y: f32, h: f32) {
    let color = paint(TOOLBAR_ICONS);
    for offset in [-0.13, 0.0, 0.13] {
        let Some(dot) = PathBuilder::from_circle(x, y + offset * h, h * 0.035) else {
            continue;
        };
        bar.fill_path(&dot, &color, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_icon(bar: &mut Pixmap, path: PathBuilder, color: [u8; 3], h: f32) {
    let Some(path) = path.finish() else {
        return;
    };
    let stroke = Stroke { width: (h * 0.04).max(1.0), ..Stroke::default() };
    bar.stroke_path(&path, &paint(color), &stroke, Transform::identity(), None);
}

fn paint(rgb: [u8; 3]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    paint.anti_alias = true;
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

    #[test]
    fn no_frame_leaves_the_image_alone() {
        let image = RgbaImage::from_pixel(500, 300, BLUE);
        assert!(matches!(apply(&image, Frame::None), Cow::Borrowed(_)));
    }

    #[test]
    fn macos_adds_a_bar_with_window_buttons() {
        let image = RgbaImage::from_pixel(1000, 600, BLUE);
        let framed = apply(&image, Frame::Macos);
        // 4% of 1000px wide = a 40px bar on top.
        assert_eq!(framed.dimensions(), (1000, 640));
        assert_eq!(framed.get_pixel(28, 20).0, [255, 95, 87, 255]); // close button
        assert_eq!(framed.get_pixel(500, 20).0, [236, 236, 238, 255]); // plain bar
        assert_eq!(*framed.get_pixel(500, 40), BLUE); // screenshot starts below
    }

    #[test]
    fn browser_has_a_toolbar_with_a_long_address_bar() {
        let image = RgbaImage::from_pixel(1000, 600, BLUE);
        let framed = apply(&image, Frame::Browser);
        assert_eq!(framed.dimensions(), (1000, 640));
        assert_eq!(framed.get_pixel(5, 5).0, [255, 255, 255, 255]); // white toolbar
        // The back arrow's shaft: thin, so its edges blend into the white.
        assert!(framed.get_pixel(24, 20).0[0] < 200);
        assert_eq!(framed.get_pixel(150, 20).0, [235, 240, 249, 255]); // address bar, one end...
        assert_eq!(framed.get_pixel(930, 20).0, [235, 240, 249, 255]); // ...to the other
        assert_eq!(framed.get_pixel(980, 20).0, [68, 71, 70, 255]); // menu dots
    }
}
