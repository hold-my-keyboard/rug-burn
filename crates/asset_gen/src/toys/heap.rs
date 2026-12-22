//! Heaps of loose bricks: poured on the floor, or filling a storage bin. Scenery that never moves, so a brick costs
//! a tenth of one that can be thrown around.

use super::bricks::{COLORS, COURSE, GAP, PITCH, STUD_HEIGHT, STUD_RADIUS};
use super::geom::carve::{face, wrap};
use super::geom::poly::{cw, offset_left, rounded_rect};
use super::geom::{Profile, Rng, revolve};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Radius of the balls that stand for a brick while it falls: half its height.
const R: f32 = COURSE / 2.0;
/// Bricks in a heap press into each other a little instead of touching at single points.
const PRESS: f32 = 0.88;

/// How steep the sides of a heap are.
const SLOPE: f32 = 0.55;

/// A brick that has come to rest.
struct Lying {
    studs: UVec2,
    color: usize,
    at: Transform,
}

/// Lets bricks fall one after the other and remembers where they are.
#[derive(Default)]
struct Pour {
    /// Middles of the balls inside the bricks that already lie.
    balls: Vec<Vec3>,
    lying: Vec<Lying>,
}

impl Pour {
    /// The lowest a ball can get at this place.
    fn floor(&self, p: Vec2) -> f32 {
        let reach = 2.0 * R * PRESS;
        self.balls
            .iter()
            .filter_map(|b| {
                let away = b.xz().distance_squared(p);
                (away < reach * reach).then(|| b.y + (reach * reach - away).sqrt())
            })
            .fold(R, f32::max)
    }

    fn drop(&mut self, p: Vec2, studs: UVec2, color: usize, rng: &mut Rng) {
        let half = studs.x as f32 * PITCH / 2.0 - R;
        let along = Vec2::from_angle(rng.range(0.0, PI));
        // Both ends sink until they touch something: the brick leans.
        let (a, b) = (p - along * half, p + along * half);
        let (low, high) = (self.floor(a), self.floor(b));
        let middle = self.floor(p).max((low + high) / 2.0);
        let (from, to) = (a.extend(low), b.extend(high));
        let lean = if half > 0.1 {
            ((to.z - from.z) / (2.0 * half)).clamp(-1.2, 1.2).atan()
        } else {
            rng.bell(0.3)
        };
        let center = Vec3::new(p.x, middle, p.y);
        let yaw = Quat::from_rotation_arc(Vec3::X, Vec3::new(along.x, 0.0, along.y));
        // Studs up, on the side, or upside down.
        let roll = rng.pick(&[0.0, 0.0, 0.0, FRAC_PI_2, -FRAC_PI_2, PI]) + rng.bell(0.16);
        let turn = yaw * Quat::from_rotation_z(lean) * Quat::from_rotation_x(roll);
        let at = Transform::from_translation(center).with_rotation(turn);
        let count = (half / R).ceil() as i32;
        for k in -count..=count {
            let s = half * k as f32 / count.max(1) as f32;
            self.balls.push(at.transform_point(Vec3::X * s));
        }
        self.lying.push(Lying { studs, color, at });
    }

    fn piece(self, detail: Detail, solid: bool) -> Piece {
        let mut out = Piece::default();
        let mut meshes: BTreeMap<usize, MeshData> = BTreeMap::new();
        let mut shapes: BTreeMap<[u32; 2], MeshData> = BTreeMap::new();
        for brick in self.lying {
            if solid {
                let half = Vec3::new(brick.studs.x as f32 * PITCH, COURSE, 2.0 * PITCH) / 2.0;
                let shape = SolidShape::Box { half: half - GAP };
                out.solids.push(crate::piece::Solid {
                    shape,
                    transform: brick.at,
                    ground: GroundSurface::HardPlastic,
                });
            }
            if detail.visuals() {
                let shape = shapes
                    .entry(brick.studs.to_array())
                    .or_insert_with(|| light_brick(brick.studs));
                meshes
                    .entry(brick.color)
                    .or_default()
                    .append(shape, brick.at);
            }
        }
        for (color, mesh) in meshes {
            let plastic = Surface::tinted(SurfaceKind::BrickPlastic, COLORS[color]);
            out.add_part("bricks", mesh, plastic, Transform::IDENTITY);
        }
        out
    }
}

/// A brick around the origin that can be seen from all sides: studs, walls, and tubes in its hollow underside.
fn light_brick(studs: UVec2) -> MeshData {
    let half = studs.as_vec2() * PITCH / 2.0 - Vec2::splat(GAP);
    let (edge, wall) = (0.06, 0.26);
    let outline = rounded_rect(-half, half, 0.12, 1);
    let side = Profile::line_with(
        &[
            Vec2::new(-edge, 0.0),
            Vec2::new(0.0, edge),
            Vec2::new(0.0, COURSE - edge),
            Vec2::new(-edge, COURSE),
        ],
        1.0,
    );
    let mut out = MeshData::default();
    wrap(&mut out, &outline, &side);
    let rim = offset_left(&outline, edge);
    face(&mut out, &rim, &[], COURSE, true);
    // The hollow.
    let inner = half - Vec2::splat(wall);
    let hollow = cw(rounded_rect(-inner, inner, 0.05, 1));
    face(&mut out, &rim, std::slice::from_ref(&hollow), 0.0, false);
    let ceiling = COURSE - 0.4;
    let inside = Profile::line(&[Vec2::new(0.0, 0.0), Vec2::new(0.0, ceiling)]);
    wrap(&mut out, &hollow, &inside);
    face(&mut out, &hollow, &[], ceiling, false);
    let round = |radius: f32, from: f32, to: f32| {
        let line = if to > COURSE {
            // A stud with a soft edge.
            vec![
                Vec2::new(radius, from),
                Vec2::new(radius, to - 0.08),
                Vec2::new(radius - 0.08, to),
                Vec2::new(0.0, to),
            ]
        } else {
            vec![
                Vec2::new(0.0, from),
                Vec2::new(radius, from),
                Vec2::new(radius, to),
            ]
        };
        revolve(&Profile::line_with(&line, 1.0), 10, radius)
            .transformed(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)))
    };
    let stud = round(STUD_RADIUS, COURSE - 0.02, COURSE + STUD_HEIGHT);
    let tube = round(0.62, 0.02, ceiling);
    for x in 0..studs.x {
        for y in 0..studs.y {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) * PITCH - studs.as_vec2() * PITCH / 2.0;
            out.append(&stud, Transform::from_translation(at.extend(0.0)));
            if x > 0 && y > 0 {
                let at = at - Vec2::splat(PITCH / 2.0);
                out.append(&tube, Transform::from_translation(at.extend(0.0)));
            }
        }
    }
    let stand = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let mut out = out.transformed(stand);
    for p in &mut out.positions {
        p.y -= COURSE / 2.0;
    }
    out
}

fn size(rng: &mut Rng) -> UVec2 {
    UVec2::new(rng.pick(&[4, 4, 3, 2, 2]), 2)
}

/// Loose bricks poured on the floor, about `radius` wide in every direction, highest in the middle.
pub fn brick_heap(count: u32, radius: f32, seed: u32, detail: Detail) -> Piece {
    let mut rng = Rng::new(seed ^ 0x4EA9);
    let mut pour = Pour::default();
    for _ in 0..count {
        // A brick that falls on others tumbles on to a lower place: the best of a few tries, where being far out
        // counts as much as being high.
        let mut p = Vec2::ZERO;
        let mut best = f32::MAX;
        for _ in 0..7 {
            let away = radius * rng.range(0.0, 1.0).sqrt();
            let there = Vec2::from_angle(rng.range(0.0, TAU)) * away;
            let score = pour.floor(there) + away * SLOPE + rng.range(0.0, 1.0);
            if score < best {
                (best, p) = (score, there);
            }
        }
        let color = rng.below(COLORS.len() as u32) as usize;
        let studs = size(&mut rng);
        pour.drop(p, studs, color, &mut rng);
    }
    pour.piece(detail, true)
}

/// What can be seen of the bricks in a closed storage bin through its walls: those that lie along them, up to
/// `height`. `half` is the inside of the bin. There are no solids, the bin has them.
pub fn bin_of_bricks(half: Vec2, height: f32, seed: u32, detail: Detail) -> Piece {
    let mut rng = Rng::new(seed ^ 0xB12F);
    let mut pour = Pour::default();
    let around = 2.0 * (half.x + half.y) * 2.0;
    let rows = (height / (COURSE * 0.8)) as u32;
    let per_row = (around / (4.2 * PITCH)) as u32;
    for i in 0..rows * per_row {
        let mut s = rng.range(0.0, around);
        let studs = size(&mut rng);
        let inset = studs.x as f32 * PITCH / 2.0 + rng.range(0.1, 0.8);
        let (w, h) = (half.x - inset, half.y - inset);
        let corners = [(w, -h), (w, h), (-w, h), (-w, -h)];
        let mut p = Vec2::new(w, h);
        for k in 0..4 {
            let (a, b) = (Vec2::from(corners[k]), Vec2::from(corners[(k + 1) % 4]));
            let length = 2.0 * if k % 2 == 0 { half.y } else { half.x };
            if s < length {
                p = a.lerp(b, s / length);
                break;
            }
            s -= length;
        }
        if pour.floor(p) > height - R {
            continue;
        }
        let color = (rng.below(COLORS.len() as u32) as usize + i as usize) % COLORS.len();
        pour.drop(p, studs, color, &mut rng);
    }
    pour.piece(detail, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn a_light_brick_is_closed() {
        for studs in [UVec2::new(4, 2), UVec2::new(2, 2), UVec2::new(3, 2)] {
            let report = analyze(&light_brick(studs));
            println!("light brick {studs}: {report:?}");
            assert_eq!(report.flipped, 0, "{report:?}");
            // Studs and tubes are open where they stand in the brick.
            let feet = studs.element_product() * 10 + (studs.x - 1) * 10;
            assert_eq!(report.open_edges, feet as usize, "{report:?}");
            assert!(report.triangles < 800);
        }
    }

    #[test]
    fn heaps_lie_on_the_floor() {
        let heap = brick_heap(30, 10.0, 3, Detail::Full);
        let mut all = MeshData::default();
        for part in &heap.parts {
            all.append(&part.mesh, part.transform);
        }
        let report = analyze(&all);
        println!("heap: {} triangles, {:.1}", report.triangles, report.size());
        assert!(report.min.y > -0.9, "{report:?}");
        assert!((4.0..14.0).contains(&report.max.y), "{report:?}");
        assert_eq!(heap.solids.len(), 30);
    }

    #[test]
    fn a_bin_is_full_and_nothing_sticks_out() {
        let half = Vec2::new(21.0, 27.0);
        let fill = bin_of_bricks(half, 18.0, 1, Detail::Full);
        let mut triangles = 0;
        for part in &fill.parts {
            let report = analyze(&part.mesh);
            triangles += report.triangles;
            assert!(report.max.x < half.x + 0.6 && report.max.z < half.y + 0.6);
            assert!(report.max.y < 21.0, "{report:?}");
        }
        println!("bin of bricks: {triangles} triangles");
        assert!(triangles < 160_000);
    }
}
