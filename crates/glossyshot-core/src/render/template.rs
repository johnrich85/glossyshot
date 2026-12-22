//! Templates: where each screenshot goes, at what size and angle. Placements are in px at the shots' natural size, with the
//! group's origin at (0, 0); the renderer then scales and positions the whole group.
//!
//! Multi-shot templates place shots relative to each other's actual sizes, so they overlap the same
//! way whether the screenshots are wide, 4:3, tall (phones) or a mix.

use super::geometry::Point;
use crate::scene::{Rotation, Template};

/// Multi-shot templates draw every shot at one shared height, capped so no shot is wider or taller
/// than this (three side by side must still fit the output limit).
const MAX_GROUPED_SIDE: f32 = 1200.0;

/// Overlap: the front shot covers this much of the narrower shot's width, and sits this much of the
/// height lower (measured from PostSpark's two-card layout).
const OVERLAP_COVER: f32 = 0.47;
const OVERLAP_DROP: f32 = 0.24;

/// Fan: side shots' size relative to the centre one, how much of each side shot's width is tucked
/// behind the centre, how far down they sit (of the centre's height), and their angles in degrees.
const FAN_SIDE_SCALE: f32 = 0.7;
const FAN_TUCK: f32 = 0.36;
const FAN_SIDE_DROP: f32 = 0.05;
const FAN_TURN: f32 = 26.0;
const FAN_ROLL: f32 = 6.0;

const FLAT: Rotation = Rotation { x: 0.0, y: 0.0, z: 0.0, perspective: 2.5 };

/// One shot of the group, ready to draw.
#[derive(Debug, Clone, Copy)]
pub struct Placement {
    /// Which input image goes here.
    pub image: usize,
    pub width: f32,
    pub height: f32,
    /// Where the shot's centre sits, relative to the group's origin.
    pub centre: Point,
    pub rotation: Rotation,
}

/// Lay out the screenshots, given each one's natural size, back to front (later placements are drawn
/// over earlier ones). `tilt` only applies to `single`; multi-shot templates set their own angles.
pub fn place(template: Template, tilt: Rotation, sizes: &[(f32, f32)]) -> Vec<Placement> {
    match template {
        Template::Single => {
            let (width, height) = sizes[0];
            let single = Placement { image: 0, width, height, centre: (0.0, 0.0), rotation: tilt };
            vec![single]
        }
        Template::Fan => fan(&same_height(sizes)),
        Template::Overlap => overlap(&same_height(sizes)),
    }
}

/// Every shot scaled to one shared height: the first shot's, capped so no shot is wider or taller
/// than `MAX_GROUPED_SIDE`.
fn same_height(sizes: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut height = sizes[0].1.min(MAX_GROUPED_SIDE);
    for &(width, own_height) in sizes {
        // The height at which this shot would be exactly MAX_GROUPED_SIDE wide.
        let at_max_width = MAX_GROUPED_SIDE * own_height / width;
        height = height.min(at_max_width);
    }
    sizes
        .iter()
        .map(|&(width, own_height)| (width * height / own_height, height))
        .collect()
}

/// Two shots: the second behind, upper left; the first in front, lower right.
fn overlap(sizes: &[(f32, f32)]) -> Vec<Placement> {
    let (front_width, height) = sizes[0];
    let (back_width, _) = sizes[1];
    let covered = OVERLAP_COVER * front_width.min(back_width);
    let dx = (front_width + back_width) / 2.0 - covered;
    let dy = OVERLAP_DROP * height;

    let back = Placement {
        image: 1,
        width: back_width,
        height,
        centre: (-dx / 2.0, -dy / 2.0),
        rotation: FLAT,
    };
    let front = Placement {
        image: 0,
        width: front_width,
        height,
        centre: (dx / 2.0, dy / 2.0),
        rotation: FLAT,
    };
    vec![back, front]
}

/// Three shots: the second and third smaller and angled behind, left and right; the first in front.
fn fan(sizes: &[(f32, f32)]) -> Vec<Placement> {
    let (centre_width, centre_height) = sizes[0];
    let mut placements = Vec::with_capacity(3);

    // Left is -1, right is +1: it mirrors the position and the angles.
    for (image, side) in [(1, -1.0), (2, 1.0)] {
        let width = sizes[image].0 * FAN_SIDE_SCALE;
        let height = sizes[image].1 * FAN_SIDE_SCALE;
        let x = side * (centre_width / 2.0 + width * (0.5 - FAN_TUCK));
        let y = FAN_SIDE_DROP * centre_height;
        let rotation = Rotation {
            x: 0.0,
            y: side * FAN_TURN,
            z: side * FAN_ROLL,
            perspective: 2.0,
        };
        placements.push(Placement { image, width, height, centre: (x, y), rotation });
    }

    let centre = Placement {
        image: 0,
        width: centre_width,
        height: centre_height,
        centre: (0.0, 0.0),
        rotation: FLAT,
    };
    placements.push(centre);
    placements
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: (f32, f32) = (1600.0, 1000.0);
    const FOUR_THREE: (f32, f32) = (800.0, 600.0);
    const PHONE: (f32, f32) = (600.0, 1300.0);

    fn left(p: &Placement) -> f32 {
        p.centre.0 - p.width / 2.0
    }

    fn right(p: &Placement) -> f32 {
        p.centre.0 + p.width / 2.0
    }

    #[test]
    fn single_keeps_the_natural_size_and_tilt() {
        let tilt = Rotation { z: 4.0, ..Rotation::default() };
        let placed = place(Template::Single, tilt, &[(800.0, 500.0)]);
        assert_eq!(placed.len(), 1);
        assert_eq!((placed[0].width, placed[0].height), (800.0, 500.0));
        assert_eq!(placed[0].rotation, tilt);
    }

    #[test]
    fn shots_share_one_height_and_stay_within_the_cap() {
        let sized = same_height(&[WIDE, PHONE]);
        // The wide shot would be 1600 wide at its own height: capped to 1200 wide (750 tall).
        assert_eq!(sized[0], (1200.0, 750.0));
        assert_eq!(sized[1].1, 750.0);
    }

    #[test]
    fn overlap_overlaps_whatever_the_shapes() {
        let pairs = [
            [WIDE, WIDE],
            [FOUR_THREE, FOUR_THREE],
            [PHONE, PHONE],
            [WIDE, PHONE],
            [PHONE, WIDE],
        ];
        for sizes in pairs {
            let placed = place(Template::Overlap, Rotation::default(), &sizes);
            let (back, front) = (&placed[0], &placed[1]);
            assert_eq!(front.image, 0, "{sizes:?}");
            let covered = right(back) - left(front);
            let narrower = back.width.min(front.width);
            assert!(
                (covered - OVERLAP_COVER * narrower).abs() < 0.01,
                "{sizes:?}"
            );
        }
    }

    #[test]
    fn fan_tucks_the_side_shots_behind_the_centre_whatever_the_shapes() {
        let trios = [
            [WIDE, WIDE, WIDE],
            [PHONE, PHONE, PHONE],
            [WIDE, PHONE, PHONE],
            [PHONE, WIDE, WIDE],
        ];
        for sizes in trios {
            let placed = place(Template::Fan, Rotation::default(), &sizes);
            let (left_shot, right_shot, centre) = (&placed[0], &placed[1], &placed[2]);
            assert_eq!(centre.image, 0, "{sizes:?}");
            assert!(right(left_shot) > left(centre), "{sizes:?}");
            assert!(left(right_shot) < right(centre), "{sizes:?}");
        }
    }
}
