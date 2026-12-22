//! 3D tilt maths: rotate a flat rectangle in 3D, project it with perspective, and build the
//! homography (a 3×3 matrix mapping one quadrilateral onto another) used to warp the image.

use crate::scene::Rotation;

pub type Point = (f32, f32);

/// The four corners (top-left, top-right, bottom-right, bottom-left) of a `w`×`h` rectangle centred
/// on the origin, after rotating and projecting it. Screen coordinates: x right, y down.
pub fn project_corners(w: f32, h: f32, rotation: Rotation) -> [Point; 4] {
    let (hw, hh) = (w / 2.0, h / 2.0);
    let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];

    let (sz, cz) = rotation.z.to_radians().sin_cos();
    let (sy, cy) = rotation.y.to_radians().sin_cos();
    let (sx, cx) = rotation.x.to_radians().sin_cos();
    // Camera distance. Never let it get close enough for a corner to reach the camera.
    let distance = if rotation.perspective > 0.0 {
        Some(rotation.perspective.max(0.8) * w.max(h))
    } else {
        None
    };

    corners.map(|(x, y)| {
        // Z: in-plane, clockwise for positive angles (y points down).
        let (x, y) = (x * cz - y * sz, x * sz + y * cz);
        // Y: positive pushes the right edge away (z grows away from the viewer).
        let (x, z) = (x * cy, x * sy);
        // X: positive pushes the top edge away.
        let (y, z) = (y * cx + z * sx, z * cx - y * sx);
        match distance {
            Some(d) => {
                let scale = d / (d + z);
                (x * scale, y * scale)
            }
            None => (x, y),
        }
    })
}

/// The smallest upright rectangle containing some points.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Bounds {
    pub fn width(&self) -> f32 {
        self.max_x - self.min_x
    }

    pub fn height(&self) -> f32 {
        self.max_y - self.min_y
    }
}

pub fn bounds(points: &[Point]) -> Bounds {
    let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
    let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
    for &(x, y) in points {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    Bounds { min_x, min_y, max_x, max_y }
}

/// A projective transform: maps points of one quadrilateral onto another.
#[derive(Debug, Clone, Copy)]
pub struct Homography([f32; 9]);

impl Homography {
    /// The transform taking each `from[i]` to `to[i]`, or `None` if the quads are degenerate.
    pub fn from_quads(from: [Point; 4], to: [Point; 4]) -> Option<Self> {
        // Standard 8-unknown linear system (h33 = 1), solved by Gaussian elimination.
        let mut m = [[0f64; 9]; 8];
        for i in 0..4 {
            let (x, y) = (f64::from(from[i].0), f64::from(from[i].1));
            let (u, v) = (f64::from(to[i].0), f64::from(to[i].1));
            m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        for col in 0..8 {
            let pivot = (col..8).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
            if m[pivot][col].abs() < 1e-12 {
                return None;
            }
            m.swap(col, pivot);
            for row in 0..8 {
                if row != col {
                    let factor = m[row][col] / m[col][col];
                    for k in col..9 {
                        m[row][k] -= factor * m[col][k];
                    }
                }
            }
        }
        let mut h = [1f32; 9];
        for (i, row) in m.iter().enumerate() {
            h[i] = (row[8] / row[i]) as f32;
        }
        Some(Self(h))
    }

    /// Where a point lands, or `None` if it's behind the camera.
    #[inline]
    pub fn apply(&self, x: f32, y: f32) -> Option<Point> {
        let h = &self.0;
        let w = h[6] * x + h[7] * y + h[8];
        if w <= 0.0 {
            return None;
        }
        let mapped_x = (h[0] * x + h[1] * y + h[2]) / w;
        let mapped_y = (h[3] * x + h[4] * y + h[5]) / w;
        Some((mapped_x, mapped_y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (a.0 - b.0).abs() < 1e-2 && (a.1 - b.1).abs() < 1e-2
    }

    #[test]
    fn homography_maps_corners() {
        let from = [(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)];
        let to = [(10.0, 5.0), (90.0, 20.0), (120.0, 70.0), (-5.0, 60.0)];
        let h = Homography::from_quads(from, to).unwrap();
        for i in 0..4 {
            let mapped = h.apply(from[i].0, from[i].1).unwrap();
            assert!(close(mapped, to[i]), "corner {i}");
        }
    }

    #[test]
    fn flat_projection_is_the_rectangle() {
        let corners = project_corners(200.0, 100.0, Rotation::default());
        assert!(close(corners[0], (-100.0, -50.0)));
        assert!(close(corners[2], (100.0, 50.0)));
    }

    #[test]
    fn tilting_back_narrows_the_top() {
        let rotation = Rotation { x: 30.0, ..Rotation::default() };
        let [tl, tr, br, bl] = project_corners(200.0, 100.0, rotation);
        assert!(tr.0 - tl.0 < br.0 - bl.0);
    }

    #[test]
    fn turning_left_pushes_the_right_edge_away() {
        let rotation = Rotation { y: 30.0, ..Rotation::default() };
        let [tl, tr, br, bl] = project_corners(200.0, 100.0, rotation);
        assert!(br.1 - tr.1 < bl.1 - tl.1);
    }
}
