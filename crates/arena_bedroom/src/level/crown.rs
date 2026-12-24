//! Convex shapes on which loose things lie still.
//!
//! Where two shapes touch, the physics looks at one face of each, and of a face it takes the first four corners and
//! leaves out the rest. The top of the rug has twelve, so all it knew of the rug was one round corner, less than a
//! hundredth of it. A block anywhere else stood on a single point: it tipped off that, was pushed up at another, and
//! shook for ever.
//!
//! So a wide face with more corners gets a crown. The four corners with the most room between them stay where they are,
//! and the strips outside fall away from them: too little to be seen or felt, but enough to be faces of their own.

use avian3d::parry::shape::ConvexPolyhedron;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Corners of a face that the physics looks at.
const SEEN: usize = 4;
/// It may overlook this much of a face, in square units, or this share of it. Nothing comes to lie on less.
const OVERLOOKED: f32 = 3.0;
const SHARE: f32 = 0.15;
/// How steeply the strips fall away. Faces that differ by less than a degree and a half are one face to the physics, and
/// this is a little more.
const FALL: f32 = 0.03;
/// And how much lower they begin, for corners in the middle of a side.
const SINK: f32 = 0.005;
/// A strip can have too many corners again and gets a crown of its own. No shape needs more turns than this.
const TURNS: usize = 24;

/// The convex hull of these points, made for things to lie on. `matters` says for the direction in which a face looks
/// whether anything can come to lie there; all other faces stay as they are.
pub fn hull(points: &[Vec3], matters: impl Fn(Vec3) -> bool) -> Option<Collider> {
    let mut points = points.to_vec();
    for _ in 0..TURNS {
        let hull = ConvexPolyhedron::from_convex_hull(&points)?;
        let Some((normal, corners)) = overlooked(&hull, &matters) else {
            break;
        };
        points = hull.points().to_vec();
        crown(&mut points, normal, &corners);
    }
    Collider::convex_hull(&points)
}

/// The corners of every face in order, as places in the list of points, and where the face looks.
fn faces(hull: &ConvexPolyhedron) -> impl Iterator<Item = (Vec3, &[u32])> {
    hull.faces().iter().map(|face| {
        let first = face.first_vertex_or_edge as usize;
        let end = first + face.num_vertices_or_edges as usize;
        (face.normal, &hull.vertices_adj_to_face()[first..end])
    })
}

fn area(corners: &[Vec3]) -> f32 {
    let Some((first, rest)) = corners.split_first() else {
        return 0.0;
    };
    let twice: Vec3 = rest
        .windows(2)
        .map(|w| (w[0] - *first).cross(w[1] - *first))
        .sum();
    twice.length() / 2.0
}

/// The face of which the physics overlooks the most, if that is enough to matter.
fn overlooked(
    hull: &ConvexPolyhedron,
    matters: impl Fn(Vec3) -> bool,
) -> Option<(Vec3, Vec<usize>)> {
    let mut worst = OVERLOOKED;
    let mut found = None;
    for (normal, ids) in faces(hull) {
        if ids.len() <= SEEN || !matters(normal) {
            continue;
        }
        let corners: Vec<Vec3> = ids.iter().map(|id| hull.points()[*id as usize]).collect();
        let whole = area(&corners);
        let missing = whole - area(&corners[..SEEN]);
        if missing > worst && missing > whole * SHARE {
            worst = missing;
            found = Some((normal, ids.iter().map(|id| *id as usize).collect()));
        }
    }
    found
}

/// The four corners with the most room between them, in order.
fn widest(corners: &[Vec3], normal: Vec3) -> [usize; SEEN] {
    let n = corners.len();
    let mut best = (0.0, [0, 1, 2, 3]);
    for a in 0..n {
        for c in a + 2..n {
            let across = corners[c] - corners[a];
            let room = |k: usize| across.cross(corners[k] - corners[a]).dot(normal).abs();
            let wider = |x: &usize, y: &usize| room(*x).total_cmp(&room(*y));
            // One corner on each side of the line from a to c.
            let b = (a + 1..c).max_by(wider);
            let d = (c + 1..n).chain(0..a).max_by(wider);
            let (Some(b), Some(d)) = (b, d) else {
                continue;
            };
            if room(b) + room(d) > best.0 {
                best = (room(b) + room(d), [a, b, c, d]);
            }
        }
    }
    best.1
}

/// Lowers all but four corners of a face, each by its distance from the part that stays level.
fn crown(points: &mut [Vec3], normal: Vec3, ids: &[usize]) {
    let corners: Vec<Vec3> = ids.iter().map(|id| points[*id]).collect();
    let stay = widest(&corners, normal);
    for k in 0..SEEN {
        let [from, to, next, last] = [0, 1, 2, 3].map(|step| stay[(k + step) % SEEN]);
        let edge = corners[to] - corners[from];
        // What is one face to the physics may still have a ridge from corner to corner, so there are two planes that
        // can meet this side.
        let planes = [next, last].map(|far| {
            let up = edge.cross(corners[far] - corners[from]);
            up.normalize_or(normal)
        });
        let mut i = (from + 1) % corners.len();
        while i != to {
            let beside = corners[i] - corners[from];
            let too_high = planes.map(|up| {
                let out = beside.reject_from(up).reject_from(edge).length();
                beside.dot(up) + SINK + FALL * out
            });
            points[ids[i]] -= normal * too_high[0].max(too_high[1]).max(0.0);
            i = (i + 1) % corners.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use crate::level::world::solid_collider;
    use crate::props::toy_collider;
    use asset_gen::prelude::*;
    use avian3d::parry::shape::SharedShape;

    /// A flat disc with many corners, wide enough to stand on.
    fn plate(corners: usize, radius: f32) -> Vec<Vec3> {
        (0..corners)
            .flat_map(|k| {
                let (sin, cos) = (k as f32 / corners as f32 * std::f32::consts::TAU).sin_cos();
                [0.0, 2.0].map(|y| Vec3::new(cos * radius, y, sin * radius))
            })
            .collect()
    }

    /// Every convex part of a shape.
    fn parts(shape: &SharedShape) -> Vec<&ConvexPolyhedron> {
        match (shape.as_convex_polyhedron(), shape.as_compound()) {
            (Some(hull), _) => vec![hull],
            (_, Some(all)) => {
                let shapes = all.shapes().iter();
                shapes
                    .filter_map(|(_, s)| s.as_convex_polyhedron())
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_crown_is_flat_in_the_middle_and_hardly_lower_at_the_rim() {
        for corners in [5, 8, 12, 16, 20, 32] {
            let points = plate(corners, 10.0);
            let up = |n: Vec3| n.y > 0.85;
            let shape = hull(&points, up).expect("a shape");
            let shape = shape.shape_scaled().as_convex_polyhedron().expect("a hull");
            assert!(overlooked(shape, up).is_none(), "{corners} corners");
            let top = shape.points().iter().filter(|p| p.y > 1.0);
            let (low, high) = top.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            assert_eq!(high, 2.0, "{corners} corners: the top stays where it was");
            assert!(low > 1.75, "{corners} corners: the rim is at {low}");
        }
    }

    #[test]
    fn a_face_with_a_ridge_gets_a_crown_too() {
        // One face to the physics, although its middle is higher than both ends.
        let mut points = plate(4, 10.0);
        points.extend([Vec3::new(5.0, 2.05, 5.0), Vec3::new(-5.0, 2.05, -5.0)]);
        let up = |n: Vec3| n.y > 0.85;
        let plain = ConvexPolyhedron::from_convex_hull(&points).expect("a hull");
        assert!(overlooked(&plain, up).is_some(), "this test needs a ridge");
        let shape = hull(&points, up).expect("a shape");
        let shape = shape.shape_scaled().as_convex_polyhedron().expect("a hull");
        assert!(overlooked(shape, up).is_none());
    }

    #[test]
    fn a_shape_without_wide_faces_of_many_corners_stays_as_it_is() {
        let points = plate(4, 20.0);
        let made = hull(&points, |_| true).expect("a shape");
        let plain = Collider::convex_hull(&points).expect("a shape");
        let [made, plain] = [&made, &plain].map(|c| c.shape_scaled().as_convex_polyhedron());
        assert_eq!(made, plain);
    }

    #[test]
    fn the_physics_sees_everything_that_things_can_lie_on() {
        let level = Level::build(Detail::SolidsOnly);
        for (i, solid) in level.piece.solids.iter().enumerate() {
            let up = |n: Vec3| (solid.transform.rotation * n).y > 0.85;
            let Some(shape) = solid_collider(solid) else {
                continue;
            };
            for part in parts(shape.shape_scaled()) {
                let missing = overlooked(part, up);
                assert!(missing.is_none(), "solid {i} {:?}", solid.transform);
            }
        }
        for def in &level.toys {
            let Some(shape) = toy_collider(def) else {
                continue;
            };
            for part in parts(shape.shape_scaled()) {
                assert!(overlooked(part, |_| true).is_none(), "{}", def.name);
            }
        }
    }
}
