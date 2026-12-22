//! The canvas: how big it is, and where the shots sit on it. All the shots of a template are treated as
//! one group here, like one big shot. Bleeds only suit a single shot, so the renderer passes
//! `Position::Center` for the other templates.

use super::geometry::{Bounds, Point};
use crate::scene::{Layout, Position};

/// With bleed layouts, the most of the shot's side that stays visible (at least 15% bleeds off).
const BLEED_VISIBLE: f32 = 0.85;

/// The canvas size, and how much to scale the shots to suit it.
pub struct CanvasFit {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

/// Default padding: proportional, so big and small screenshots get the same look.
/// `group` is the shots' (tilted) bounds at their natural size.
pub fn auto_padding(layout: Layout, position: Position, group: &Bounds) -> f32 {
    match layout {
        Layout::Fixed { width, height } => 0.06 * width.min(height) as f32,
        Layout::Fit { .. } if position != Position::Center => 0.08 * group.height(),
        Layout::Fit { .. } => 0.07 * group.width().max(group.height()),
    }
}

pub fn fit_canvas(layout: Layout, position: Position, padding: f32, group: &Bounds) -> CanvasFit {
    match layout {
        Layout::Fit { ratio } => wrap_group(ratio, position, padding, group),
        Layout::Fixed { width, height } => {
            let canvas = (width as f32, height as f32);
            let scale = scale_into(canvas, position, padding, group);
            CanvasFit { width, height, scale }
        }
    }
}

/// The canvas wraps the shots at their natural size, then changes one side to reach `ratio`.
fn wrap_group(ratio: Option<f32>, position: Position, padding: f32, group: &Bounds) -> CanvasFit {
    let mut width = match position {
        Position::Center => group.width() + 2.0 * padding,
        Position::BleedRight | Position::BleedCorner => padding + group.width() * BLEED_VISIBLE,
    };
    let mut height = match position {
        Position::Center | Position::BleedRight => group.height() + 2.0 * padding,
        Position::BleedCorner => padding + group.height() * BLEED_VISIBLE,
    };

    if let Some(ratio) = ratio {
        let too_narrow = width / height < ratio;
        let change_width = match position {
            // Grow the short side, so the shot keeps its size.
            Position::Center => too_narrow,
            // Always the width, which keeps the top and bottom padding.
            Position::BleedRight => true,
            // Shrink the long side, so it still bleeds both right and bottom.
            Position::BleedCorner => !too_narrow,
        };
        if change_width {
            width = height * ratio;
        } else {
            height = width / ratio;
        }
    }
    CanvasFit {
        width: width.round() as u32,
        height: height.round() as u32,
        scale: 1.0,
    }
}

/// How much to scale the shots to suit a canvas of a set size. Zero or less if the padding leaves no room.
fn scale_into(canvas: (f32, f32), position: Position, padding: f32, group: &Bounds) -> f32 {
    let (width, height) = canvas;
    let fit_width = (width - 2.0 * padding) / group.width();
    let fit_height = (height - 2.0 * padding) / group.height();
    match position {
        Position::Center => fit_width.min(fit_height),
        // Keep the top and bottom padding; `group_offset` nudges right if the canvas is wider.
        Position::BleedRight => fit_height,
        // Scale up until both right and bottom bleed.
        Position::BleedCorner => {
            let bleed_width = (width - padding) / (group.width() * BLEED_VISIBLE);
            let bleed_height = (height - padding) / (group.height() * BLEED_VISIBLE);
            bleed_width.max(bleed_height)
        }
    }
}

/// How far to move the shots to put them in place. `group` is their bounds at the canvas's scale.
pub fn group_offset(canvas: &CanvasFit, position: Position, padding: f32, group: &Bounds) -> Point {
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let dx = match position {
        Position::Center => width / 2.0 - (group.min_x + group.max_x) / 2.0,
        // At least `padding` on the left; nudged right on wide canvases so it still bleeds.
        Position::BleedRight => {
            let after_padding = padding - group.min_x;
            let still_bleeds = width - group.min_x - group.width() * BLEED_VISIBLE;
            after_padding.max(still_bleeds)
        }
        Position::BleedCorner => padding - group.min_x,
    };
    let dy = match position {
        Position::Center | Position::BleedRight => height / 2.0 - (group.min_y + group.max_y) / 2.0,
        Position::BleedCorner => padding - group.min_y,
    };
    (dx.round(), dy.round())
}
