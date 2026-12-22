//! Tests that cars drive on what they see: straight down, the first visible surface and the first
//! collision surface must be at the same height.

use super::check::triangles;
use crate::piece::{Piece, SolidShape};
use bevy::prelude::*;

/// Largest difference that cannot be seen under a wheel.
pub const TOLERANCE: f32 = 0.1;

/// Height at which a ray going down from `from` meets the triangle.
pub fn down(from: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (p, a2, b2, c2) = (from.xz(), a.xz(), b.xz(), c.xz());
    let area = (b2 - a2).perp_dot(c2 - a2);
    if area.abs() < 1e-9 {
        return None;
    }
    let v = (p - a2).perp_dot(c2 - a2) / area;
    let w = (b2 - a2).perp_dot(p - a2) / area;
    let inside = v >= 0.0 && w >= 0.0 && v + w <= 1.0;
    let y = a.y + (b.y - a.y) * v + (c.y - a.y) * w;
    (inside && y <= from.y).then_some(y)
}

fn highest(from: Vec3, all: &[[Vec3; 3]]) -> Option<f32> {
    all.iter().filter_map(|t| down(from, *t)).reduce(f32::max)
}

/// Every visible triangle of a piece in its own frame.
fn seen(piece: &Piece) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    for part in &piece.parts {
        let at = part.transform;
        for t in triangles(&part.mesh) {
            out.push(t.map(|i| at.transform_point(part.mesh.positions[i])));
        }
    }
    out
}

/// Every collision surface as triangles.
fn felt(piece: &Piece) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    for solid in &piece.solids {
        let mut hull = |points: Vec<Vec3>| {
            let points: Vec<Vec3> = points
                .into_iter()
                .map(|p| solid.transform.transform_point(p))
                .collect();
            out.extend(faces(&points));
        };
        match &solid.shape {
            SolidShape::Box { half } => {
                let sign = |i: u32, bit: u32| if i & bit == 0 { -1.0 } else { 1.0 };
                hull(
                    (0..8)
                        .map(|i| *half * Vec3::new(sign(i, 1), sign(i, 2), sign(i, 4)))
                        .collect(),
                );
            }
            SolidShape::Cylinder { radius, height } => hull(
                (0..24)
                    .flat_map(|k| {
                        let (s, c) = (k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                        [-0.5, 0.5].map(|y| Vec3::new(c * radius, y * height, s * radius))
                    })
                    .collect(),
            ),
            SolidShape::Sphere { .. } => {}
            SolidShape::Hull { points } => hull(points.clone()),
            SolidShape::Mesh {
                positions,
                triangles,
            } => out.extend(
                triangles
                    .iter()
                    .map(|t| t.map(|i| solid.transform.transform_point(positions[i as usize]))),
            ),
        }
    }
    out
}

/// All triangles between three of the points with every other point on one side: more than the faces of
/// the convex hull need, but none that is not on it.
fn faces(points: &[Vec3]) -> Vec<[Vec3; 3]> {
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let t = [points[i], points[j], points[k]];
                let normal = (t[1] - t[0]).cross(t[2] - t[0]);
                // Only faces a ray from above can meet.
                if normal.y.abs() < 1e-3 * normal.length().max(1e-6) {
                    continue;
                }
                let side = |p: &Vec3| normal.dot(*p - t[0]);
                let limit = 1e-3 * normal.length();
                if points.iter().all(|p| side(p) <= limit)
                    || points.iter().all(|p| side(p) >= -limit)
                {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// What [`compare`] found.
pub struct Report {
    /// The share of all spots with a collision surface where eye and wheel agree.
    pub share: f32,
    pub worst: String,
    /// The rectangle seen from above, north on top: `.` agrees, `^` looks higher than it feels, `v` looks
    /// lower, `x` nothing to see, blank: nothing to drive on.
    pub map: String,
}

/// Looks straight down at every `step` of a rectangle in plan. Only what cars touch between the heights
/// `y` and `floor` counts.
pub fn compare(piece: &Piece, [min, max]: [Vec2; 2], [y, floor]: [f32; 2], step: f32) -> Report {
    // Only what lies under the start of the rays and inside the rectangle can be met.
    let near = |all: Vec<[Vec3; 3]>| -> Vec<[Vec3; 3]> {
        let lo = |t: &[Vec3; 3]| t[0].min(t[1]).min(t[2]);
        let hi = |t: &[Vec3; 3]| t[0].max(t[1]).max(t[2]);
        all.into_iter()
            .filter(|t| lo(t).y <= y && lo(t).xz().cmple(max).all() && hi(t).xz().cmpge(min).all())
            .collect()
    };
    let (seen, felt) = (near(seen(piece)), near(felt(piece)));
    let (mut all, mut good, mut worst) = (0u32, 0u32, (0.0f32, String::from("nothing differs")));
    let mut map = String::new();
    let count = ((max - min) / step).ceil().max(Vec2::ONE);
    for j in 0..count.y as u32 {
        for i in 0..count.x as u32 {
            let p = min + (Vec2::new(i as f32, j as f32) + 0.5) / count * (max - min);
            let from = Vec3::new(p.x, y, p.y);
            let Some(solid) = highest(from, &felt).filter(|h| *h >= floor) else {
                map.push(' ');
                continue;
            };
            all += 1;
            let looks = highest(from, &seen).unwrap_or(f32::NEG_INFINITY);
            let off = looks - solid;
            map.push(match off {
                _ if off.abs() <= TOLERANCE => '.',
                f32::NEG_INFINITY => 'x',
                _ if off > 0.0 => '^',
                _ => 'v',
            });
            if off.abs() <= TOLERANCE {
                good += 1;
            } else if off.abs() > worst.0 {
                worst = (
                    off.abs(),
                    format!("at {p:.1}: looks {looks:.2}, feels {solid:.2}"),
                );
            }
        }
        map.push('\n');
    }
    Report {
        share: good as f32 / all.max(1) as f32,
        worst: worst.1,
        map,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::{bounds, catalog};
    use crate::piece::Detail;

    /// Name, the heights between which the surface lies, and the share that must agree. The rest is
    /// edges and seams, where a ray just misses one of the two.
    const DRIVABLE: &[(&str, [f32; 2], f32)] = &[
        ("room", [2.5, -0.5], 0.95),
        ("rug", [2.5, 0.05], 0.97),
        ("dresser", [90.0, 80.0], 0.98),
        ("dresser", [40.0, 24.0], 0.95),
        ("dresser", [18.0, 4.0], 0.95),
        ("desk", [80.0, 70.0], 0.98),
        ("nightstand", [60.0, 45.0], 0.98),
        ("nightstand", [30.0, 10.0], 0.95),
        ("bookshelf", [180.0, 140.0], 0.95),
        ("bookshelf", [140.0, 70.0], 0.95),
        ("bookshelf", [70.0, 38.0], 0.95),
        ("bookshelf", [38.0, 5.0], 0.95),
        // The spindles of the back are one board for the wheels.
        ("chair", [50.0, 43.0], 0.9),
        ("storage_bin", [30.0, 20.0], 0.95),
        ("toy_chest", [50.0, 38.0], 0.98),
        ("closet_loft", [50.0, 38.0], 0.95),
        ("wall_shelf", [0.5, -0.5], 0.95),
    ];

    #[test]
    fn cars_drive_on_what_they_see() {
        let mut bad = Vec::new();
        for (name, level, share) in DRIVABLE {
            let entry = catalog().into_iter().find(|e| e.name == *name);
            let piece = (entry.expect("in the catalog").build)(Detail::Full);
            let (lo, hi) = bounds(&piece).expect("has meshes");
            let mut area = [lo.xz(), hi.xz()];
            if *name == "room" {
                // Inside the skirting; nobody drives in the walls.
                area = [Vec2::new(-236.0, -206.0), Vec2::new(236.0, 206.0)];
            }
            let step = ((area[1] - area[0]).max_element() / 40.0).max(0.5);
            let Report {
                share: got,
                worst,
                map,
            } = compare(&piece, area, *level, step);
            println!("{name} {level:?}: {:.1}% agree, worst {worst}", got * 100.0);
            if got < *share {
                bad.push(format!(
                    "{name} {level:?}: {:.1}%, worst {worst}\n{map}",
                    got * 100.0
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
