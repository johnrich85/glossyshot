//! Renders a scene to an image. Pure functions: bytes and a scene go in, a PNG comes out.
//! No files or network here, so any front end can call it.
//!
//! Pipeline: add the frames → place the shots (template) → fit the group to the canvas → background →
//! then for each shot, back to front: round its corners → warp it into its tilted outline on its own
//! layer → shadow (from that layer's alpha) → layer on top. Finally, round the canvas.

mod background;
mod frame;
mod geometry;
mod layout;
mod shadow;
mod shape;
mod template;
mod warp;

use std::borrow::Cow;
use std::fmt;
use std::io::Cursor;

use image::{
    ColorType, ImageEncoder, ImageReader, Limits, RgbaImage,
    codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder},
    imageops::FilterType,
};
use serde::Serialize;
use tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

use crate::scene::{Position, Scene, Template};
use geometry::{Bounds, Point};
use layout::CanvasFit;
use template::Placement;

/// Longest side a shot is drawn at when the canvas fits the content. Bigger screenshots (e.g.
/// retina captures) are scaled down to this.
const MAX_SHOT_SIDE: f32 = 1600.0;
/// The biggest screenshot we'll read, and the biggest image we'll make, per side.
const MAX_INPUT_SIDE: u32 = 10_000;
const MAX_OUTPUT_SIDE: u32 = 4096;

#[derive(Debug)]
pub enum RenderError {
    /// A screenshot can't be read, or there are too many or too few of them.
    Image(String),
    /// The scene asks for something impossible (bad colour, padding bigger than the canvas...).
    Scene(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Image(msg) | Self::Scene(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for RenderError {}

/// Where one shot landed in the output: its corners (top-left, top-right, bottom-right, bottom-left)
/// in output px. A UI uses these to hit-test clicks and drops on a shot.
#[derive(Debug, Clone, Serialize)]
pub struct ShotOutline {
    /// Which input image this is, counting from 0.
    pub image: usize,
    pub corners: [Point; 4],
}

/// A rendered scene, and where each shot is in it (back to front).
pub struct Rendered {
    pub image: Pixmap,
    pub shots: Vec<ShotOutline>,
}

/// The same, encoded as PNG.
pub struct RenderedPng {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub shots: Vec<ShotOutline>,
}

/// Decode the image files (PNG, JPEG or WebP), render the scene, and encode the result as PNG.
/// `B` is any byte buffer, e.g. a `Vec<u8>`.
pub fn render_png<B: AsRef<[u8]>>(files: &[B], scene: &Scene) -> Result<RenderedPng, RenderError> {
    let mut images = Vec::with_capacity(files.len());
    for bytes in files {
        images.push(decode(bytes.as_ref())?);
    }
    let rendered = render(&images, scene)?;
    let png = encode_png(&rendered.image)?;
    Ok(RenderedPng {
        png,
        width: rendered.image.width(),
        height: rendered.image.height(),
        shots: rendered.shots,
    })
}

/// Uses `CompressionType::Fast`: several times faster than tiny-skia's own PNG encoder, which matters
/// for the live preview.
fn encode_png(pixmap: &Pixmap) -> Result<Vec<u8>, RenderError> {
    let (pixels, _) = pixmap.data().as_chunks::<4>();
    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for pixel in pixels {
        rgba.extend_from_slice(&unpremultiply(*pixel));
    }

    let mut png = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut png, CompressionType::Fast, PngFilterType::Sub);
    let (width, height) = (pixmap.width(), pixmap.height());
    encoder
        .write_image(&rgba, width, height, ColorType::Rgba8.into())
        .map_err(|e| RenderError::Image(format!("could not encode PNG: {e}")))?;
    Ok(png)
}

/// tiny-skia stores colours already multiplied by their alpha. PNG wants them plain.
fn unpremultiply(pixel: [u8; 4]) -> [u8; 4] {
    let [r, g, b, alpha] = pixel;
    if alpha == 255 {
        return pixel;
    }
    if alpha == 0 {
        return [0; 4];
    }
    let divisor = u16::from(alpha);
    let plain = |channel: u8| {
        let value = (u16::from(channel) * 255 + divisor / 2) / divisor;
        value.min(255) as u8
    };
    [plain(r), plain(g), plain(b), alpha]
}

fn decode(bytes: &[u8]) -> Result<RgbaImage, RenderError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| RenderError::Image(e.to_string()))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_INPUT_SIDE);
    limits.max_image_height = Some(MAX_INPUT_SIDE);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| RenderError::Image(format!("could not read image: {e}")))?;
    Ok(image.to_rgba8())
}

pub fn render(images: &[RgbaImage], scene: &Scene) -> Result<Rendered, RenderError> {
    background::validate(&scene.background).map_err(RenderError::Scene)?;
    let expected = scene.template.shot_count();
    if images.len() != expected {
        return Err(RenderError::Image(format!(
            "this template takes {expected} image(s), got {}",
            images.len()
        )));
    }

    // A frame becomes part of each image, so sizing, rounding, tilt and shadow all include it.
    let framed: Vec<Cow<RgbaImage>> = images
        .iter()
        .map(|image| frame::apply(image, scene.shot.frame))
        .collect();

    // Place the shots at their natural size, then treat the whole group like one big shot.
    let natural_sizes: Vec<(f32, f32)> = framed.iter().map(|image| natural_size(image)).collect();
    let placements = template::place(scene.template, scene.shot.tilt.rotation(), &natural_sizes);
    let natural_bounds = group_bounds(&placements, 1.0);

    // Bleeds are for a single shot: multi-shot templates are always centred.
    let position = match scene.template {
        Template::Single => scene.shot.position,
        Template::Fan | Template::Overlap => Position::Center,
    };
    let layout = scene.canvas.size.layout();
    let padding = match scene.canvas.padding {
        Some(px) => px.max(0.0),
        None => layout::auto_padding(layout, position, &natural_bounds),
    };

    let fit = layout::fit_canvas(layout, position, padding, &natural_bounds);
    check_fit(&fit)?;
    let bounds = group_bounds(&placements, fit.scale);
    let offset = layout::group_offset(&fit, position, padding, &bounds);

    let mut canvas = new_pixmap(fit.width, fit.height)?;
    background::paint(&mut canvas, &scene.background);

    // Back to front: each shot casts its shadow onto what's drawn so far, then goes on top.
    let mut outlines = Vec::with_capacity(placements.len());
    for placement in &placements {
        let image = &framed[placement.image];
        let shot = ShotOnCanvas { placement, scale: fit.scale, offset };
        let (layer, corners) = draw_shot(image, &shot, scene.shot.radius.px(), &canvas)?;
        outlines.push(ShotOutline { image: placement.image, corners });
        let shadow_size = (placement.width * placement.height).sqrt() * fit.scale;
        shadow::cast(&mut canvas, &layer, scene.shot.shadow, shadow_size);
        canvas.draw_pixmap(
            0,
            0,
            layer.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    shape::clip_rounded(&mut canvas, scene.canvas.radius);

    Ok(Rendered { image: canvas, shots: outlines })
}

fn check_fit(fit: &CanvasFit) -> Result<(), RenderError> {
    if fit.scale <= 0.0 {
        let message = "canvas.padding leaves no room for the shot";
        return Err(RenderError::Scene(message.into()));
    }
    let allowed = 1..=MAX_OUTPUT_SIDE;
    if !allowed.contains(&fit.width) || !allowed.contains(&fit.height) {
        let (width, height) = (fit.width, fit.height);
        return Err(RenderError::Scene(format!(
            "output would be {width}×{height}; each side must be 1–{MAX_OUTPUT_SIDE}px"
        )));
    }
    Ok(())
}

/// The size a screenshot is drawn at on a canvas that fits it. Bigger screenshots (e.g. retina
/// captures) are scaled down to `MAX_SHOT_SIDE`.
fn natural_size(image: &RgbaImage) -> (f32, f32) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let scale = (MAX_SHOT_SIDE / w.max(h)).min(1.0);
    (w * scale, h * scale)
}

/// The tilted outline of a placed shot, `scale`d, relative to the group's origin.
fn placed_corners(placement: &Placement, scale: f32) -> [Point; 4] {
    let (w, h) = (placement.width * scale, placement.height * scale);
    let (cx, cy) = (placement.centre.0 * scale, placement.centre.1 * scale);
    let corners = geometry::project_corners(w, h, placement.rotation);
    corners.map(|(x, y)| (x + cx, y + cy))
}

/// The upright box around every shot of the group.
fn group_bounds(placements: &[Placement], scale: f32) -> Bounds {
    let mut points = Vec::with_capacity(placements.len() * 4);
    for placement in placements {
        points.extend(placed_corners(placement, scale));
    }
    geometry::bounds(&points)
}

/// A placed shot at the canvas's scale, shifted by the layout's offset.
struct ShotOnCanvas<'a> {
    placement: &'a Placement,
    scale: f32,
    offset: Point,
}

/// One shot at its final size, corners rounded, warped into place on a transparent layer the size
/// of the canvas. Also returns where its corners landed.
fn draw_shot(
    image: &RgbaImage,
    shot: &ShotOnCanvas,
    radius: f32,
    canvas: &Pixmap,
) -> Result<(Pixmap, [Point; 4]), RenderError> {
    let placement = shot.placement;
    let shot_w = ((placement.width * shot.scale).round() as u32).max(1);
    let shot_h = ((placement.height * shot.scale).round() as u32).max(1);
    let mut pixels = to_pixmap(image, shot_w, shot_h);
    shape::clip_rounded(&mut pixels, radius);

    // Where its corners land, snapped to whole pixels so flat shots stay sharp.
    let corners = geometry::project_corners(shot_w as f32, shot_h as f32, placement.rotation);
    let centre_x = placement.centre.0 * shot.scale + shot.offset.0;
    let centre_y = placement.centre.1 * shot.scale + shot.offset.1;
    let snap = (
        (corners[0].0 + centre_x).round() - corners[0].0,
        (corners[0].1 + centre_y).round() - corners[0].1,
    );
    let quad = corners.map(|(x, y)| (x + snap.0, y + snap.1));

    let rotation = placement.rotation;
    let flat = rotation.x == 0.0 && rotation.y == 0.0 && rotation.z == 0.0;
    let mut layer = new_pixmap(canvas.width(), canvas.height())?;
    warp::warp(&pixels, &mut layer, quad, !flat);
    Ok((layer, quad))
}

fn new_pixmap(w: u32, h: u32) -> Result<Pixmap, RenderError> {
    Pixmap::new(w, h).ok_or_else(|| RenderError::Scene(format!("invalid canvas size {w}×{h}")))
}

/// Convert to tiny-skia's premultiplied format, resizing if needed. Premultiplying *before*
/// resizing stops transparent pixels bleeding colour into the edges (macOS window captures).
fn to_pixmap(image: &RgbaImage, w: u32, h: u32) -> Pixmap {
    let mut premultiplied = image.clone();
    for px in premultiplied.pixels_mut() {
        let a = u16::from(px[3]);
        for c in 0..3 {
            px[c] = ((u16::from(px[c]) * a + 127) / 255) as u8;
        }
    }
    if (w, h) != premultiplied.dimensions() {
        premultiplied = image::imageops::resize(&premultiplied, w, h, FilterType::CatmullRom);
        // The resize filter can overshoot; colour must never exceed alpha in premultiplied data.
        for px in premultiplied.pixels_mut() {
            for c in 0..3 {
                px[c] = px[c].min(px[3]);
            }
        }
    }
    let size = IntSize::from_wh(w, h).expect("non-zero size");
    Pixmap::from_vec(premultiplied.into_raw(), size).expect("buffer matches size")
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);

    fn scene(json: &str) -> Scene {
        serde_json::from_str(json).unwrap()
    }

    fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let p = pixmap.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn fit_canvas_wraps_shot_plus_padding() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        let out = render(&images, &scene(r#"{"canvas": {"padding": 20}}"#))
            .unwrap()
            .image;
        assert_eq!((out.width(), out.height()), (240, 140));
    }

    #[test]
    fn corners_are_rounded_and_centre_is_the_image() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        let out = render(
            &images,
            &scene(
                r#"{"canvas": {"padding": 20}, "background": {"style": "transparent"},
                    "shot": {"radius": 30, "shadow": {"style": "none"}}}"#,
            ),
        )
        .unwrap()
        .image;
        assert_eq!(pixel(&out, 120, 70), [255, 0, 0, 255]);
        // Just inside the shot's top-left corner: cut away by the radius.
        assert_eq!(pixel(&out, 21, 21)[3], 0);
        // Padding stays transparent.
        assert_eq!(pixel(&out, 5, 5)[3], 0);
    }

    #[test]
    fn shadow_follows_the_shot() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        let out = render(
            &images,
            &scene(r#"{"canvas": {"padding": 40}, "background": {"style": "transparent"}}"#),
        )
        .unwrap()
        .image;
        // Below the shot there's shadow; far corners stay clear.
        assert!(pixel(&out, 140, 150)[3] > 0);
        assert_eq!(pixel(&out, 0, 0)[3], 0);
    }

    #[test]
    fn padding_is_automatic_when_not_given() {
        let images = [RgbaImage::from_pixel(1000, 500, RED)];
        let out = render(&images, &Scene::default()).unwrap().image;
        assert_eq!((out.width(), out.height()), (1140, 640));
        let out = render(&images, &scene(r#"{"shot": {"position": "bleed_right"}}"#))
            .unwrap()
            .image;
        assert_eq!((out.width(), out.height()), (890, 580));
        let out = render(&images, &scene(r#"{"shot": {"position": "bleed_corner"}}"#))
            .unwrap()
            .image;
        assert_eq!((out.width(), out.height()), (890, 465));
    }

    #[test]
    fn aspect_ratios_grow_the_short_side() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        for (size, expected) in [
            ("1:1", (240, 240)),
            ("4:3", (240, 180)),
            ("16:9", (249, 140)),
            ("3:4", (240, 320)),
        ] {
            let json = format!(r#"{{"canvas": {{"size": "{size}", "padding": 20}}}}"#);
            let out = render(&images, &scene(&json)).unwrap().image;
            assert_eq!((out.width(), out.height()), expected, "{size}");
            // Shot stays its natural size, centred.
            let (cx, cy) = (out.width() / 2, out.height() / 2);
            assert_eq!(pixel(&out, cx, cy), [255, 0, 0, 255], "{size}");
        }
    }

    #[test]
    fn bleed_right_keeps_vertical_padding_and_nudges_right_on_wide_canvases() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        let json = r#"{"canvas": {"padding": 20}, "shot": {"position": "bleed_right", "radius": 0,
                       "shadow": {"style": "none"}}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        // Padding left, top and bottom; 85% of the shot's width visible.
        assert_eq!((out.width(), out.height()), (190, 140));
        assert_ne!(pixel(&out, 10, 70), [255, 0, 0, 255]);
        assert_eq!(pixel(&out, 20, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&out, 189, 70), [255, 0, 0, 255]);

        // A tall ratio: height sets the canvas; shot still bleeds right with top/bottom padding.
        let json =
            r#"{"canvas": {"padding": 20, "size": "1:1"}, "shot": {"position": "bleed_right"}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        assert_eq!((out.width(), out.height()), (140, 140));

        // A wide ratio (16:9): keeps top and bottom padding, nudges right so it still bleeds right.
        let json = r#"{"canvas": {"padding": 20, "size": "16:9"}, "shot": {"position": "bleed_right",
                       "radius": 0, "shadow": {"style": "none"}}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        assert_eq!((out.width(), out.height()), (249, 140));
        assert_ne!(pixel(&out, 150, 10), [255, 0, 0, 255]); // top padding preserved
        assert_ne!(pixel(&out, 150, 130), [255, 0, 0, 255]); // bottom padding preserved
        assert_ne!(pixel(&out, 50, 70), [255, 0, 0, 255]); // nudged right
        assert_eq!(pixel(&out, 248, 70), [255, 0, 0, 255]); // bleeds off right edge
    }

    #[test]
    fn bleed_corner_runs_off_right_and_bottom() {
        let images = [RgbaImage::from_pixel(200, 100, RED)];
        let json = r#"{"canvas": {"padding": 20, "size": "16:9"}, "shot": {"position": "bleed_corner",
                       "radius": 0, "shadow": {"style": "none"}}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        assert_eq!((out.width(), out.height()), (187, 105));
        assert_ne!(pixel(&out, 100, 10), [255, 0, 0, 255]); // top padding
        assert_ne!(pixel(&out, 10, 60), [255, 0, 0, 255]); // left padding
        assert_eq!(pixel(&out, 186, 104), [255, 0, 0, 255]); // bleeds right and bottom
    }

    #[test]
    fn every_shadow_style_renders() {
        let images = [RgbaImage::from_pixel(120, 80, RED)];
        for style in ["none", "float", "tight", "crisp", "hard"] {
            let json = format!(
                r#"{{"canvas": {{"padding": 30}}, "background": {{"style": "transparent"}},
                    "shot": {{"shadow": {{"style": "{style}", "intensity": "high", "light": "top_left"}}}}}}"#
            );
            let out = render(&images, &scene(&json)).unwrap().image;
            let below = pixel(&out, 90, 111)[3];
            if style == "none" {
                assert_eq!(below, 0, "{style}");
            } else {
                assert!(below > 0, "{style}");
            }
        }
    }

    #[test]
    fn light_from_below_casts_the_shadow_upwards() {
        let images = [RgbaImage::from_pixel(120, 80, RED)];
        let json = r#"{"canvas": {"padding": 30}, "background": {"style": "transparent"},
                       "shot": {"shadow": {"style": "hard", "intensity": "high", "light": "bottom"}}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        let above = pixel(&out, 90, 29)[3];
        let below = pixel(&out, 90, 111)[3];
        assert!(above > 0, "shadow should show above the shot");
        assert_eq!(below, 0, "nothing should show below the shot");
    }

    #[test]
    fn fixed_canvas_scales_the_shot_to_fit() {
        let images = [RgbaImage::from_pixel(3000, 1000, RED)];
        let out = render(
            &images,
            &scene(r#"{"canvas": {"size": {"width": 1200, "height": 630}, "padding": 0}, "shot": {"shadow": {"style": "none"}}}"#),
        )
        .unwrap().image;
        assert_eq!((out.width(), out.height()), (1200, 630));
        // 3:1 shot fills the width: 1200×400, centred vertically.
        assert_eq!(pixel(&out, 600, 315), [255, 0, 0, 255]);
        assert_ne!(pixel(&out, 600, 100), [255, 0, 0, 255]);
    }

    #[test]
    fn every_tilt_preset_renders() {
        let images = [RgbaImage::from_pixel(160, 100, RED)];
        for tilt in [
            "tilt_left",
            "tilt_right",
            "lean_back",
            "angle_left",
            "angle_right",
        ] {
            let json = format!(r#"{{"shot": {{"tilt": "{tilt}"}}}}"#);
            let out = render(&images, &scene(&json)).unwrap().image;
            let (cx, cy) = (out.width() / 2, out.height() / 2);
            assert_eq!(pixel(&out, cx, cy), [255, 0, 0, 255], "{tilt}");
        }
    }

    #[test]
    fn templates_need_their_number_of_images() {
        let images = [RgbaImage::from_pixel(10, 10, RED)];
        let err = render(&images, &scene(r#"{"template": "fan"}"#));
        assert!(matches!(err, Err(RenderError::Image(_))));
    }

    #[test]
    fn overlap_draws_the_first_image_in_front() {
        let blue = Rgba([0, 0, 255, 255]);
        let images = [
            RgbaImage::from_pixel(400, 300, RED),
            RgbaImage::from_pixel(400, 300, blue),
        ];
        let json = r#"{"template": "overlap", "canvas": {"padding": 0},
                       "shot": {"radius": 0, "shadow": {"style": "none"}}}"#;
        let out = render(&images, &scene(json)).unwrap().image;
        // Same size: the front covers 47% of the width (188px), so they're 212px across and 72px down.
        assert_eq!((out.width(), out.height()), (612, 372));
        assert_eq!(pixel(&out, 5, 5), [0, 0, 255, 255]); // back, top left
        assert_eq!(pixel(&out, 610, 366), [255, 0, 0, 255]); // front, bottom right
        assert_eq!(pixel(&out, 308, 186), [255, 0, 0, 255]); // where they overlap: front wins
    }

    #[test]
    fn multi_shot_templates_ignore_bleeds() {
        let images = [
            RgbaImage::from_pixel(400, 300, RED),
            RgbaImage::from_pixel(400, 300, RED),
        ];
        let centred = render(&images, &scene(r#"{"template": "overlap"}"#))
            .unwrap()
            .image;
        let json = r#"{"template": "overlap", "shot": {"position": "bleed_corner"}}"#;
        let bleed = render(&images, &scene(json)).unwrap().image;
        assert_eq!(bleed.data(), centred.data());
    }

    #[test]
    fn fan_renders_three_shots() {
        let images = [
            RgbaImage::from_pixel(400, 300, RED),
            RgbaImage::from_pixel(400, 300, RED),
            RgbaImage::from_pixel(400, 300, RED),
        ];
        let out = render(&images, &scene(r#"{"template": "fan"}"#))
            .unwrap()
            .image;
        assert!(out.width() > out.height() * 2);
    }

    #[test]
    fn bad_colour_and_bad_images_are_errors() {
        let images = [RgbaImage::from_pixel(10, 10, RED)];
        let err = render(&images, &scene(r#"{"background": {"style": "sunsett"}}"#));
        assert!(matches!(err, Err(RenderError::Scene(_))));
        assert!(matches!(
            render_png(&[b"not an image"], &Scene::default()),
            Err(RenderError::Image(_))
        ));
    }
}
