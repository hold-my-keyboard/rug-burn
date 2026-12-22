//! Cross-sections: the flat outline that is swept along a path or turned around an axis.

use bevy::prelude::*;

/// Corners sharper than this get two vertices with different normals; softer ones are smoothed.
pub const CREASE: f32 = 0.62;

#[derive(Clone, Copy, Debug)]
pub struct ProfilePoint {
    pub p: Vec2,
    /// Which way the surface faces here.
    pub n: Vec2,
    /// Distance along the section in centimetres, for texture coordinates.
    pub u: f32,
}

/// An open line or a closed ring with normals. Counter-clockwise rings face outward; open lines
/// face to the right of the way they run, so a floor that is listed from left to right faces down.
#[derive(Clone, Debug, Default)]
pub struct Profile {
    /// Closed rings repeat their first point at the end, so texture coordinates continue.
    pub points: Vec<ProfilePoint>,
    pub closed: bool,
}

impl Profile {
    pub fn line(points: &[Vec2]) -> Self {
        Self::build(points, false, CREASE)
    }

    /// The ring may be listed in either direction.
    pub fn ring(points: &[Vec2]) -> Self {
        let ring = super::poly::ccw(points.to_vec());
        Self::build(&ring, true, CREASE)
    }

    pub fn ring_with(points: &[Vec2], crease: f32) -> Self {
        let ring = super::poly::ccw(points.to_vec());
        Self::build(&ring, true, crease)
    }

    pub fn line_with(points: &[Vec2], crease: f32) -> Self {
        Self::build(points, false, crease)
    }

    /// The corner positions of a ring, without repeated points: what caps are made from.
    pub fn outline(&self) -> Vec<Vec2> {
        let mut out: Vec<Vec2> = Vec::with_capacity(self.points.len());
        for point in &self.points {
            if out
                .last()
                .is_none_or(|last| last.distance_squared(point.p) > 1e-10)
            {
                out.push(point.p);
            }
        }
        if out.len() > 1 && out[0].distance_squared(out[out.len() - 1]) < 1e-10 {
            out.pop();
        }
        out
    }

    pub fn length(&self) -> f32 {
        self.points.last().map_or(0.0, |p| p.u)
    }

    fn build(points: &[Vec2], closed: bool, crease: f32) -> Self {
        let mut pts: Vec<Vec2> = Vec::with_capacity(points.len());
        for p in points {
            if pts
                .last()
                .is_none_or(|last| last.distance_squared(*p) > 1e-10)
            {
                pts.push(*p);
            }
        }
        if closed && pts.len() > 1 && pts[0].distance_squared(pts[pts.len() - 1]) < 1e-10 {
            pts.pop();
        }
        let n = pts.len();
        if n < 2 {
            return Self::default();
        }
        let segments = if closed { n } else { n - 1 };
        let seg_normal = |i: usize| {
            let t = (pts[(i + 1) % n] - pts[i]).normalize_or_zero();
            Vec2::new(t.y, -t.x)
        };
        let seg_len = |i: usize| pts[(i + 1) % n].distance(pts[i]);
        let cos_crease = crease.cos();
        // For each vertex: the normals before and after it.
        let at = |i: usize| -> (Option<Vec2>, Option<Vec2>) {
            let before = if i > 0 || closed {
                Some(seg_normal((i + segments - 1) % segments))
            } else {
                None
            };
            let after = (i < segments).then(|| seg_normal(i % segments));
            (before, after)
        };
        let creased = |i: usize| match at(i) {
            (Some(a), Some(b)) => a.dot(b) < cos_crease,
            _ => false,
        };
        // Closed rings start at a crease when there is one, so the seam hides in it.
        let start = if closed {
            (0..n).find(|&i| creased(i)).unwrap_or(0)
        } else {
            0
        };
        let mut out = Vec::new();
        let mut u = 0.0;
        let count = if closed { n + 1 } else { n };
        for step in 0..count {
            let i = (start + step) % n;
            if step > 0 {
                u += seg_len((start + step - 1) % n);
            }
            let (before, after) = at(i);
            let first = step == 0;
            let last = closed && step == n;
            let (nb, na) = (before.unwrap_or(Vec2::Y), after.unwrap_or(Vec2::Y));
            let smooth = (nb + na).normalize_or(nb);
            let push = |out: &mut Vec<ProfilePoint>, normal: Vec2| {
                out.push(ProfilePoint {
                    p: pts[i],
                    n: normal,
                    u,
                });
            };
            if closed && (first || last) {
                if creased(i) {
                    push(&mut out, if first { na } else { nb });
                } else {
                    push(&mut out, smooth);
                }
            } else if !closed && first {
                push(&mut out, na);
            } else if !closed && step == n - 1 {
                push(&mut out, nb);
            } else if creased(i) {
                push(&mut out, nb);
                push(&mut out, na);
            } else {
                push(&mut out, smooth);
            }
        }
        Self {
            points: out,
            closed,
        }
    }
}

/// A polyline through the given corners with every corner rounded by its own radius (the radius
/// of the first and last corner of an open line is ignored). `segments` per quarter turn.
pub fn rounded_corners(corners: &[(Vec2, f32)], closed: bool, segments: u32) -> Vec<Vec2> {
    let n = corners.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p, radius) = corners[i];
        let edge = !closed && (i == 0 || i == n - 1);
        if edge || radius <= 1e-4 {
            out.push(p);
            continue;
        }
        let prev = corners[(i + n - 1) % n].0;
        let next = corners[(i + 1) % n].0;
        let (to_prev, to_next) = (
            (prev - p).normalize_or_zero(),
            (next - p).normalize_or_zero(),
        );
        let cos = to_prev.dot(to_next).clamp(-1.0, 1.0);
        let angle = cos.acos();
        if angle > std::f32::consts::PI - 0.02 || angle < 0.02 {
            out.push(p);
            continue;
        }
        // The arc may not take more than half of either neighbouring edge.
        let max_reach = ((prev - p).length().min((next - p).length())) * 0.5;
        let reach = (radius / (angle / 2.0).tan()).min(max_reach);
        let radius = reach * (angle / 2.0).tan();
        let a = p + to_prev * reach;
        let b = p + to_next * reach;
        let bisector = (to_prev + to_next).normalize_or_zero();
        let center = p + bisector * (radius / (angle / 2.0).sin());
        let (from, to) = ((a - center).to_angle(), (b - center).to_angle());
        // Take the short way round.
        let mut delta = to - from;
        while delta > std::f32::consts::PI {
            delta -= std::f32::consts::TAU;
        }
        while delta < -std::f32::consts::PI {
            delta += std::f32::consts::TAU;
        }
        let steps = ((delta.abs() / std::f32::consts::FRAC_PI_2) * segments as f32)
            .ceil()
            .max(1.0) as u32;
        for k in 0..=steps {
            let t = from + delta * k as f32 / steps as f32;
            out.push(center + Vec2::from_angle(t) * radius);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_ring_has_four_creased_corners_and_outward_normals() {
        let ring = Profile::ring(&[
            Vec2::new(-1.0, -1.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(-1.0, 1.0),
        ]);
        assert!(ring.closed);
        // Four corners with two normals each; the seam is one of them.
        assert_eq!(ring.points.len(), 8);
        for point in &ring.points {
            let outward = point.p.normalize();
            assert!(point.n.dot(outward) > 0.5, "{point:?}");
        }
        assert!((ring.length() - 8.0).abs() < 1e-4);
    }

    #[test]
    fn rounding_a_corner_keeps_the_normals_smooth() {
        let line = rounded_corners(
            &[
                (Vec2::new(0.0, 0.0), 0.0),
                (Vec2::new(4.0, 0.0), 1.0),
                (Vec2::new(4.0, 4.0), 0.0),
            ],
            false,
            4,
        );
        assert!(line.len() > 5);
        let profile = Profile::line(&line);
        assert_eq!(profile.points.len(), line.len());
    }
}
