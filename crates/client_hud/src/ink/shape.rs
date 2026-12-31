//! Outlines as signed distance fields.
//!
//! Icons are built from a few simple shapes that are added to and cut out of each other. The
//! distance to the resulting outline is stored per texel, so the shader can draw it sharp at any
//! size, with a rim of any width. Positive is inside.

use bevy::prelude::*;

/// One building block. Coordinates are icon units: the icon is 100 wide and high, the middle is
/// (0, 0) and Y points down.
#[derive(Clone, Debug)]
pub enum Shape {
    Disc {
        at: Vec2,
        radius: f32,
    },
    /// A box with rounded corners, turned clockwise by `turn` degrees.
    Slab {
        at: Vec2,
        half: Vec2,
        round: f32,
        turn: f32,
    },
    /// A line with round ends.
    Rod {
        from: Vec2,
        to: Vec2,
        radius: f32,
    },
    /// A closed polygon, grown by `round` with round corners.
    Poly {
        points: Vec<Vec2>,
        round: f32,
    },
    /// Part of a ring, from `start` clockwise over `sweep` degrees; 0 is up.
    Bow {
        at: Vec2,
        radius: f32,
        half_width: f32,
        start: f32,
        sweep: f32,
    },
}

impl Shape {
    /// Distance to the outline, positive inside.
    pub fn depth(&self, p: Vec2) -> f32 {
        match self {
            Self::Disc { at, radius } => radius - p.distance(*at),
            Self::Slab {
                at,
                half,
                round,
                turn,
            } => {
                let local = Vec2::from_angle(-turn.to_radians()).rotate(p - at);
                let q = local.abs() - (*half - Vec2::splat(*round));
                round - q.max(Vec2::ZERO).length() - q.max_element().min(0.0)
            }
            Self::Rod { from, to, radius } => radius - segment(p, *from, *to).sqrt(),
            Self::Poly { points, round } => contour_depth(std::slice::from_ref(points), p) + round,
            Self::Bow {
                at,
                radius,
                half_width,
                start,
                sweep,
            } => {
                let half = (sweep / 2.0).to_radians();
                let middle = start.to_radians() + half;
                // Turn the middle of the bow to the top and fold left onto right.
                let q = Vec2::from_angle(-middle).rotate(p - at);
                let q = Vec2::new(q.x.abs(), -q.y);
                let end = Vec2::new(half.sin(), half.cos());
                let inside = end.y * q.x <= end.x * q.y || half >= std::f32::consts::PI;
                let off = if inside {
                    (q.length() - radius).abs()
                } else {
                    q.distance(end * *radius)
                };
                half_width - off
            }
        }
    }
}

/// Shapes added to and cut out of each other, in order.
#[derive(Clone, Debug, Default)]
pub struct Drawing(Vec<(bool, Shape)>);

impl Drawing {
    pub fn add(mut self, shape: Shape) -> Self {
        self.0.push((true, shape));
        self
    }

    pub fn cut(mut self, shape: Shape) -> Self {
        self.0.push((false, shape));
        self
    }

    pub fn disc(self, x: f32, y: f32, radius: f32) -> Self {
        self.add(disc(x, y, radius))
    }

    pub fn slab(self, x: f32, y: f32, half_x: f32, half_y: f32, round: f32) -> Self {
        self.add(slab(x, y, half_x, half_y, round, 0.0))
    }

    pub fn rod(self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> Self {
        self.add(rod(x0, y0, x1, y1, radius))
    }

    pub fn poly(self, points: &[(f32, f32)], round: f32) -> Self {
        self.add(poly(points, round))
    }

    pub fn depth(&self, p: Vec2) -> f32 {
        self.0.iter().fold(-1.0e4, |depth, (add, shape)| match add {
            true => depth.max(shape.depth(p)),
            false => depth.min(-shape.depth(p)),
        })
    }
}

pub fn disc(x: f32, y: f32, radius: f32) -> Shape {
    Shape::Disc {
        at: Vec2::new(x, y),
        radius,
    }
}

pub fn slab(x: f32, y: f32, half_x: f32, half_y: f32, round: f32, turn: f32) -> Shape {
    Shape::Slab {
        at: Vec2::new(x, y),
        half: Vec2::new(half_x, half_y),
        round,
        turn,
    }
}

pub fn rod(x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> Shape {
    Shape::Rod {
        from: Vec2::new(x0, y0),
        to: Vec2::new(x1, y1),
        radius,
    }
}

pub fn poly(points: &[(f32, f32)], round: f32) -> Shape {
    Shape::Poly {
        points: points.iter().map(|(x, y)| Vec2::new(*x, *y)).collect(),
        round,
    }
}

pub fn bow(x: f32, y: f32, radius: f32, half_width: f32, start: f32, sweep: f32) -> Shape {
    Shape::Bow {
        at: Vec2::new(x, y),
        radius,
        half_width,
        start,
        sweep,
    }
}

/// Squared distance from a point to a line segment.
fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance_squared(a + along * t)
}

/// Distance to a set of closed contours, positive inside. What is inside follows the non-zero rule,
/// as in fonts: holes run the other way round.
pub fn contour_depth(contours: &[Vec<Vec2>], p: Vec2) -> f32 {
    let mut nearest = f32::INFINITY;
    let mut winding = 0;
    for contour in contours {
        let Some(mut a) = contour.last().copied() else {
            continue;
        };
        for &b in contour {
            nearest = nearest.min(segment(p, a, b));
            let side = (b - a).perp_dot(p - a);
            if a.y <= p.y && b.y > p.y && side > 0.0 {
                winding += 1;
            } else if a.y > p.y && b.y <= p.y && side < 0.0 {
                winding -= 1;
            }
            a = b;
        }
    }
    let distance = nearest.sqrt();
    if winding == 0 { -distance } else { distance }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_is_positive_inside_and_exact_at_the_rim() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} is not {b}");
        near(disc(0.0, 0.0, 10.0).depth(Vec2::ZERO), 10.0);
        near(
            slab(0.0, 0.0, 10.0, 5.0, 0.0, 0.0).depth(Vec2::new(12.0, 0.0)),
            -2.0,
        );
        near(
            slab(0.0, 0.0, 10.0, 5.0, 0.0, 90.0).depth(Vec2::new(0.0, 8.0)),
            2.0,
        );
        let square = poly(
            &[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)],
            0.0,
        );
        near(square.depth(Vec2::new(7.0, 0.0)), 3.0);
        near(square.depth(Vec2::new(13.0, 0.0)), -3.0);
        // A quarter ring from 12 to 3 o'clock.
        let quarter = bow(0.0, 0.0, 20.0, 3.0, 0.0, 90.0);
        near(quarter.depth(Vec2::new(14.142_136, -14.142_136)), 3.0);
        assert!(quarter.depth(Vec2::new(-14.0, -14.0)) < 0.0);
        assert!(quarter.depth(Vec2::new(14.0, 14.0)) < 0.0);
    }

    #[test]
    fn cuts_make_holes() {
        let ring = Drawing::default()
            .disc(0.0, 0.0, 20.0)
            .cut(disc(0.0, 0.0, 10.0));
        assert!(ring.depth(Vec2::ZERO) < 0.0);
        assert!(ring.depth(Vec2::new(15.0, 0.0)) > 0.0);
    }
}
