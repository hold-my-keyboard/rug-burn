//! The road's cross-section, and bending things built straight along the road.
//!
//! "Road space" is a straight, level road: `x` to the left, `y` up from the driving surface, `z` the distance
//! along the run. [`Bend`] carries anything built there onto the real road.

use super::route::{RAIL_HEIGHT, Run, Sample};
use crate::mesh::MeshData;
use crate::toys::geom::poly::{arc, offset_left, triangulate};
use crate::toys::geom::{Profile, rounded_corners};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Height of the driving surface above whatever the track lies on.
pub const DECK: f32 = 0.78;
/// Thickness of the road plate.
pub const FLOOR: f32 = 0.36;
/// How far the outer skirts stand out beyond the drivable width, on each side.
pub const OVERHANG: f32 = 1.0;
/// Half the lane of the section as it is drawn below; other widths stretch the floor.
const BASE_HALF: f32 = 5.0;
/// Rounding between the road and the inside of the rails.
const FILLET: f32 = 0.5;
/// Above this height a point belongs to the top of a rail and moves with its height.
const RAIL_FOOT: f32 = 0.7;
/// Middles of the grooves in the road, and of the keels below it.
const GROOVES: [f32; 2] = [3.55, 1.35];
const KEEL: f32 = 2.1;

/// The size of the road at one place.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub half: f32,
    pub rails: [f32; 2],
    /// 1 on the road, falling to almost 0 along an apron: everything is pressed down onto the ground.
    pub squash: f32,
}

impl Shape {
    pub fn of(sample: &Sample) -> Self {
        Self {
            half: sample.width / 2.0,
            rails: sample.rails,
            squash: 1.0,
        }
    }

    /// Moves a point of the drawn section to where it is on a road of this size.
    pub fn apply(&self, p: Vec2) -> Vec2 {
        let edge = BASE_HALF - FILLET - 0.05;
        let x = if p.x.abs() <= edge {
            p.x * (self.half - BASE_HALF + edge) / edge
        } else {
            p.x + (self.half - BASE_HALF) * p.x.signum()
        };
        let rail = self.rails[usize::from(p.x < 0.0)];
        let mut y = p.y;
        if rail < RAIL_HEIGHT {
            // Coming down to an opening: the whole edge flattens.
            y = y.min(0.0) + y.max(0.0) * rail / RAIL_HEIGHT;
        } else if y > RAIL_FOOT {
            y += rail - RAIL_HEIGHT;
        }
        // Along an apron the rails run out sooner than the road itself, or their ends would stand up at the lip
        // like two kerbs.
        y = y.min(0.0) + y.max(0.0) * (0.1 + 0.9 * self.squash);
        Vec2::new(x, (y + DECK) * self.squash - DECK)
    }
}

/// One point of a cross-section.
#[derive(Clone, Copy, Debug)]
pub struct SectionPoint {
    pub p: Vec2,
    pub n: Vec2,
    pub u: f32,
    /// Where the point goes when the outline shrinks by one unit.
    inward: Vec2,
}

/// A closed cross-section, counter-clockwise, ready to be swept.
#[derive(Clone, Debug)]
pub struct Section {
    pub points: Vec<SectionPoint>,
    pub outline: Vec<Vec2>,
}

impl Section {
    pub fn new(ring: &[Vec2]) -> Self {
        let profile = Profile::ring(ring);
        let outline = profile.outline();
        let shrunk = offset_left(&outline, 0.01);
        let points = profile
            .points
            .iter()
            .map(|point| {
                let nearest = (0..outline.len())
                    .min_by(|&a, &b| {
                        let d = |i: usize| outline[i].distance_squared(point.p);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap_or(0);
                SectionPoint {
                    p: point.p,
                    n: point.n,
                    u: point.u,
                    inward: (shrunk[nearest] - outline[nearest]) / 0.01,
                }
            })
            .collect();
        Self { points, outline }
    }

    /// What the eye sees: grooved floor, rails with a round lip, flanges, skirts and keels.
    pub fn road() -> Self {
        Self::new(&both_sides(&road_half()))
    }

    /// What the cars feel: the same without grooves and undersides.
    pub fn solid() -> Self {
        Self::new(&both_sides(&solid_half()))
    }
}

/// Completes a ring from its right half, listed from the bottom to the top.
fn both_sides(half: &[Vec2]) -> Vec<Vec2> {
    let mirrored = half.iter().rev().map(|p| Vec2::new(-p.x, p.y));
    half.iter().copied().chain(mirrored).collect()
}

fn road_half() -> Vec<Vec2> {
    let h = BASE_HALF;
    let v = Vec2::new;
    let keel = |x: f32, y: f32, r: f32| (v(KEEL + x, y), r);
    let mut ring = rounded_corners(
        &[
            (v(0.0, -FLOOR), 0.0),
            keel(-0.17, -FLOOR, 0.06),
            keel(-0.11, -DECK + 0.05, 0.07),
            keel(0.11, -DECK + 0.05, 0.07),
            keel(0.17, -FLOOR, 0.06),
            (v(h + 0.70, -FLOOR), 0.10),
            (v(h + 0.77, -DECK), 0.07),
            (v(h + OVERHANG, -DECK), 0.07),
            (v(h + OVERHANG, 0.14), 0.10),
            (v(h + 0.36, 0.30), 0.14),
            (v(h + 0.34, RAIL_HEIGHT - 0.43), 0.0),
        ],
        false,
        3,
    );
    ring.remove(0);
    ring.extend(arc(
        v(h + 0.30, RAIL_HEIGHT - 0.26),
        0.26,
        -0.70,
        PI + 0.1,
        8,
    ));
    ring.extend(arc(v(h - FILLET, FILLET), FILLET, 0.0, -FRAC_PI_2, 5));
    for g in GROOVES {
        ring.extend([
            v(g + 0.11, 0.0),
            v(g + 0.055, -0.08),
            v(g - 0.055, -0.08),
            v(g - 0.11, 0.0),
        ]);
    }
    ring
}

fn solid_half() -> Vec<Vec2> {
    let h = BASE_HALF;
    let v = Vec2::new;
    let top = RAIL_HEIGHT;
    let mut ring = vec![
        v(h + OVERHANG, -DECK),
        v(h + OVERHANG, 0.12),
        v(h + 0.36, 0.30),
        v(h + 0.40, top - 0.46),
        v(h + 0.56, top - 0.26),
        v(h + 0.45, top - 0.05),
        v(h + 0.26, top),
        v(h + 0.09, top - 0.10),
        v(h + 0.04, top - 0.28),
    ];
    ring.extend(arc(v(h - FILLET, FILLET), FILLET, 0.0, -FRAC_PI_2, 4));
    ring
}

/// One row of a sweep.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub s: f32,
    /// The outline shrinks by this much: the bevel at the end of a piece.
    pub inset: f32,
    /// Leans the normals along (positive) or against the road, in radians.
    pub tilt: f32,
}

impl Station {
    pub fn plain(s: f32) -> Self {
        Self {
            s,
            inset: 0.0,
            tilt: 0.0,
        }
    }
}

/// Carries road space onto a run. Results are relative to `origin`.
#[derive(Clone, Copy)]
pub struct Bend<'a> {
    pub run: &'a Run,
    pub origin: Vec3,
    /// How much the road is pressed down at a distance (see [`Shape::squash`]).
    pub squash: fn(&Run, f32) -> f32,
}

impl<'a> Bend<'a> {
    pub fn new(run: &'a Run, origin: Vec3) -> Self {
        Self {
            run,
            origin,
            squash: |_, _| 1.0,
        }
    }

    pub fn shape(&self, s: f32) -> Shape {
        Shape {
            squash: (self.squash)(self.run, s),
            ..Shape::of(&self.run.at(s))
        }
    }

    fn on_road(&self, p: Vec2, s: f32) -> Vec3 {
        let q = self.shape(s).apply(p);
        self.run.at(s).point(q.extend(0.0)) - self.origin
    }

    /// Bends a mesh built in road space around `z = 0`, placed at distance `s`. Its `x` and `y` are used
    /// as they are. Long meshes need enough rows along `z` to follow a curve.
    pub fn attach(&self, mesh: &MeshData, s: f32) -> MeshData {
        let mut out = mesh.clone();
        for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
            let at = self.run.at(s + p.z);
            *p = at.point(p.with_z(0.0)) - self.origin;
            *n = (at.left() * n.x + at.up * n.y + at.forward * n.z).normalize_or_zero();
        }
        out
    }

    /// Sweeps a section along the stations.
    pub fn sweep(&self, section: &Section, stations: &[Station]) -> MeshData {
        let mut out = MeshData::default();
        let row = section.points.len() as u32;
        for station in stations {
            let at = self.run.at(station.s);
            let (sin, cos) = station.tilt.sin_cos();
            for point in &section.points {
                let p = point.p + point.inward * station.inset;
                // How the surface runs along the road, for normals on twisting and tapering parts.
                let along =
                    self.on_road(point.p, station.s + 0.1) - self.on_road(point.p, station.s - 0.1);
                let flat = at.left() * point.n.x + at.up * point.n.y;
                let normal =
                    flat - at.forward * (flat.dot(along) / along.dot(at.forward).max(1e-4));
                let normal = normal.normalize_or(flat) * cos + at.forward * sin;
                out.vertex(
                    self.on_road(p, station.s),
                    normal.normalize_or_zero(),
                    Vec2::new(point.u, station.s),
                );
            }
        }
        for i in 0..stations.len().saturating_sub(1) as u32 {
            for j in 0..row - 1 {
                let a = i * row + j;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                for t in [[a, b, c], [a, c, d]] {
                    let [p, q, r] = t.map(|k| out.positions[k as usize]);
                    if (q - p).cross(r - p).length_squared() > 1e-12 {
                        out.triangle(t[0], t[1], t[2]);
                    }
                }
            }
        }
        out
    }

    /// Closes the end of a sweep.
    pub fn cap(&self, out: &mut MeshData, section: &Section, station: Station, forward: bool) {
        let ring = offset_left(&section.outline, station.inset);
        let shape = self.shape(station.s);
        let ring: Vec<Vec2> = ring.into_iter().map(|p| shape.apply(p)).collect();
        let at = self.run.at(station.s);
        let base = out.positions.len() as u32;
        for p in &ring {
            let normal = if forward { at.forward } else { -at.forward };
            out.vertex(at.point(p.extend(0.0)) - self.origin, normal, *p);
        }
        for t in triangulate(&[&ring]) {
            let [a, b, c] = t.map(|i| base + i);
            if forward {
                out.triangle(a, b, c);
            } else {
                out.triangle(a, c, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::track::Walk;

    #[test]
    fn the_solid_matches_the_road_you_see() {
        // Heights of both sections across the drivable width.
        let height = |ring: &[Vec2], x: f32| {
            (0..ring.len())
                .filter_map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    let t = (x - a.x) / (b.x - a.x);
                    (0.0..=1.0).contains(&t).then_some(a.y + (b.y - a.y) * t)
                })
                .fold(f32::MIN, f32::max)
        };
        let (road, solid) = (Section::road().outline, Section::solid().outline);
        for i in -59..=59 {
            let x = i as f32 * 0.1;
            let (a, b) = (height(&road, x), height(&solid, x));
            assert!((a - b).abs() < 0.13, "at {x}: road {a}, solid {b}");
        }
    }

    #[test]
    fn a_bent_piece_is_closed_and_faces_outward() {
        let route = Walk::new(Vec3::ZERO, 0.4)
            .spiral_left(26.0, 120.0, 9.0)
            .finish();
        let run = &route.runs[0];
        for section in [Section::road(), Section::solid()] {
            let bend = Bend::new(run, Vec3::ZERO);
            let stations: Vec<Station> = run
                .stations(0.0, run.length(), 0.05, 4.0)
                .into_iter()
                .map(Station::plain)
                .collect();
            let mut mesh = bend.sweep(&section, &stations);
            bend.cap(&mut mesh, &section, stations[0], false);
            bend.cap(&mut mesh, &section, stations[stations.len() - 1], true);
            let report = analyze(&mesh);
            assert_eq!(report.open_edges, 0, "{report:?}");
            assert_eq!(report.flipped, 0, "{report:?}");
            assert!(report.volume > 100.0, "{report:?}");
        }
    }

    #[test]
    fn nothing_stands_up_at_the_lip_of_an_apron() {
        for section in [Section::road(), Section::solid()] {
            for rails in [[RAIL_HEIGHT; 2], [RAIL_HEIGHT, RAIL_HEIGHT + 1.8]] {
                let lip = Shape {
                    half: 5.0,
                    rails,
                    squash: 0.05,
                };
                for p in &section.outline {
                    let y = lip.apply(*p).y + DECK;
                    assert!((-1e-4..0.07).contains(&y), "{p} is {y} above the ground");
                }
            }
        }
    }

    #[test]
    fn narrow_and_wide_roads_keep_their_order() {
        let section = Section::road();
        for half in [3.0, 4.5, 5.5, 7.0] {
            let shape = Shape {
                half,
                rails: [1.45, 2.9],
                squash: 1.0,
            };
            let ring: Vec<Vec2> = section.outline.iter().map(|p| shape.apply(*p)).collect();
            let widest = ring.iter().map(|p| p.x).fold(0.0, f32::max);
            assert!((widest - half - OVERHANG).abs() < 1e-3);
            // The right rail (negative x) is the tall one.
            let top = |side: f32| {
                ring.iter()
                    .filter(|p| p.x * side > 0.0)
                    .map(|p| p.y)
                    .fold(0.0, f32::max)
            };
            assert!((top(1.0) - 1.45).abs() < 0.02 && (top(-1.0) - 2.9).abs() < 0.02);
        }
    }
}
