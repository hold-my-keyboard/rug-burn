//! The road itself: pieces of 12 to 20 units, snapped together with tongues, pins and side clips.

use super::route::{End, RAIL_HEIGHT, Run};
use super::section::{Bend, DECK, FLOOR, OVERHANG, Section, Station};
use super::{APRON, Style};
use crate::mesh::MeshData;
use crate::piece::Piece;
use crate::toys::geom::shapes::{cylinder, plate};
use crate::toys::geom::{Profile, poly, rounded_corners, sweep_ring};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;

/// Aimed-for length of one piece.
const PIECE: f32 = 16.0;
/// Bevel at the ends of a piece, and half the gap left between two pieces.
const BEVEL: f32 = 0.04;
const GAP: f32 = 0.015;
/// Turn between two rows of the visible mesh, and the longest straight row.
const MESH_ANGLE: f32 = 0.055;
const MESH_STEP: f32 = 5.0;
/// Distance between the stiffening ribs under and beside the road.
const RIB_SPACING: f32 = 2.5;

/// Where the pieces of a run meet, both ends included. Pads and loops start at a joint.
pub fn joints(run: &Run) -> Vec<f32> {
    let length = run.length();
    let mut marks = vec![0.0];
    for feature in &run.features {
        marks.extend([feature.s0, feature.s1]);
    }
    marks.push(length);
    marks.sort_by(f32::total_cmp);
    marks.dedup_by(|b, a| (*b - *a).abs() < 4.0);
    // The first and last mark are the ends, whatever was near them.
    marks[0] = 0.0;
    if marks.len() == 1 {
        marks.push(length);
    } else {
        let last = marks.len() - 1;
        marks[last] = length;
    }
    let mut out = vec![0.0];
    for pair in marks.windows(2) {
        let count = ((pair[1] - pair[0]) / PIECE).round().max(1.0);
        for i in 1..=count as u32 {
            out.push(pair[0] + (pair[1] - pair[0]) * i as f32 / count);
        }
    }
    out
}

/// How far the road is pressed down along the aprons beyond the ends of a run.
pub fn apron_squash(run: &Run, s: f32) -> f32 {
    let beyond = (-s).max(s - run.length());
    if beyond <= 0.0 {
        return 1.0;
    }
    // Rounded off at the top, then an even slope to the lip.
    let t = (beyond / APRON).min(1.0);
    let round = 0.35;
    let fall = if t < round {
        t * t / (2.0 * round)
    } else {
        t - round / 2.0
    } / (1.0 - round / 2.0);
    1.0 - 0.95 * fall
}

/// Adds the visible road of one run.
pub fn add_road(piece: &mut Piece, run: &Run, style: &Style) {
    let section = Section::road();
    let joints = joints(run);
    for (i, pair) in joints.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let middle = run.at((from + to) / 2.0).pos;
        let bend = Bend::new(run, middle);
        let mut mesh = piece_mesh(&bend, &section, from, to);
        add_ribs(&mut mesh, &bend, from, to);
        let surface = if super::booster::covers(run, (from + to) / 2.0) {
            style.machine
        } else {
            style.road
        };
        piece.add_part("track", mesh, surface, Transform::from_translation(middle));
        if i > 0 {
            add_joint(piece, run, from, style);
        }
    }
    for (end, sign) in [(run.ends[0], -1.0), (run.ends[1], 1.0)] {
        if end != End::Apron {
            continue;
        }
        let (near, far) = if sign < 0.0 {
            (0.0, -APRON)
        } else {
            (run.length(), run.length() + APRON)
        };
        let bend = Bend {
            squash: apron_squash,
            ..Bend::new(run, run.at((near + far) / 2.0).pos)
        };
        let mesh = piece_mesh(&bend, &section, near.min(far), near.max(far));
        let at = Transform::from_translation(bend.origin);
        piece.add_part("track_apron", mesh, style.road, at);
        add_joint(piece, run, near, style);
    }
}

/// One piece of road with bevelled, closed ends.
fn piece_mesh(bend: &Bend, section: &Section, from: f32, to: f32) -> MeshData {
    let (a, b) = (from + GAP, to - GAP);
    let bevel = |s: f32, toward: f32| {
        [
            Station {
                s,
                inset: BEVEL,
                tilt: -FRAC_PI_4 * toward,
            },
            Station {
                s: s + BEVEL * toward,
                inset: 0.0,
                tilt: -0.35 * toward,
            },
            Station::plain(s + 2.5 * BEVEL * toward),
        ]
    };
    let mut rows = bevel(a, 1.0).to_vec();
    let (inner_a, inner_b) = (a + 2.5 * BEVEL, b - 2.5 * BEVEL);
    // An apron tapers although it is straight, so it needs rows of its own.
    let step = if from < 0.0 || to > bend.run.length() + 0.1 {
        0.8
    } else {
        MESH_STEP
    };
    let between = bend.run.stations(inner_a, inner_b, MESH_ANGLE, step);
    rows.extend(
        between[1..between.len() - 1]
            .iter()
            .map(|s| Station::plain(*s)),
    );
    rows.extend(bevel(b, -1.0).into_iter().rev());
    let mut mesh = bend.sweep(section, &rows);
    bend.cap(&mut mesh, section, rows[0], false);
    bend.cap(&mut mesh, section, rows[rows.len() - 1], true);
    mesh
}

/// Stiffening ribs: triangles outside the rails and webs under the floor.
fn add_ribs(mesh: &mut MeshData, bend: &Bend, from: f32, to: f32) {
    let count = ((to - from - 2.8) / RIB_SPACING).round().max(1.0);
    let (first, last) = (from + 1.4, to - 1.4);
    for i in 0..=count as u32 {
        let s = first + (last - first) * i as f32 / count;
        let shape = bend.shape(s);
        let half = shape.half;
        let mut rib = MeshData::default();
        let web = [
            Vec2::new(-(half + 0.74), -FLOOR + 0.01),
            Vec2::new(-(half + 0.74), -DECK + 0.10),
            Vec2::new(-(half - 0.6), -DECK + 0.24),
            Vec2::new(half - 0.6, -DECK + 0.24),
            Vec2::new(half + 0.74, -DECK + 0.10),
            Vec2::new(half + 0.74, -FLOOR + 0.01),
        ];
        fin(&mut rib, &web, 0.09, false);
        for (side, rail) in [(1.0, shape.rails[0]), (-1.0, shape.rails[1])] {
            if rail < RAIL_HEIGHT * 0.95 {
                continue;
            }
            let gusset = [
                Vec2::new((half + 0.30) * side, 0.88),
                Vec2::new((half + 0.30) * side, 0.15),
                Vec2::new((half + 0.93) * side, 0.13),
            ];
            fin(&mut rib, &gusset, 0.08, true);
        }
        mesh.append(&bend.attach(&rib, s), Transform::IDENTITY);
    }
}

/// A thin plate standing across the road. With `open_back` its first two edges are inside other parts and
/// left out.
fn fin(out: &mut MeshData, outline: &[Vec2], half_thickness: f32, open_back: bool) {
    let ring = poly::ccw(outline.to_vec());
    let triangles = poly::triangulate(&[&ring]);
    for z in [half_thickness, -half_thickness] {
        let base = out.positions.len() as u32;
        for p in &ring {
            out.vertex(p.extend(z), Vec3::Z * z.signum(), *p);
        }
        for t in &triangles {
            let [a, b, c] = t.map(|i| base + i);
            if z > 0.0 {
                out.triangle(a, b, c);
            } else {
                out.triangle(a, c, b);
            }
        }
    }
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        // Edges that lie in the floor or in the rail are never seen.
        let hidden = if open_back {
            (a.x - b.x).abs() < 1e-3
        } else {
            a.y > -FLOOR && b.y > -FLOOR
        };
        if hidden {
            continue;
        }
        let corners = [
            a.extend(half_thickness),
            a.extend(-half_thickness),
            b.extend(-half_thickness),
            b.extend(half_thickness),
        ];
        let length = a.distance(b);
        let w = half_thickness * 2.0;
        out.quad(
            corners,
            [
                Vec2::ZERO,
                Vec2::new(w, 0.0),
                Vec2::new(w, length),
                Vec2::new(0.0, length),
            ],
        );
    }
}

/// What holds two pieces together at distance `s`: a tongue with four pins and a clip on each side.
fn add_joint(piece: &mut Piece, run: &Run, s: f32, style: &Style) {
    let at = run.at(s);
    let bend = Bend::new(run, at.pos);
    let mut dark = MeshData::default();
    let half = at.width / 2.0;

    // The tongue sits under the floor, between the keels.
    let ring = poly::rounded_rect(
        Vec2::new(-1.7, -FLOOR - 0.24),
        Vec2::new(1.7, -FLOOR + 0.02),
        0.07,
        2,
    );
    let rows: Vec<f32> = (0..=6).map(|i| -2.7 + 0.9 * i as f32).collect();
    let tongue = sweep_ring(&Profile::ring(&ring), &rows);
    dark.append(&bend.attach(&tongue, s), Transform::IDENTITY);

    // Clips hold the flanges of both pieces.
    for (side, rail) in [(1.0, at.rails[0]), (-1.0, at.rails[1])] {
        if rail < RAIL_HEIGHT * 0.95 {
            continue;
        }
        let x = |x: f32| (half + x) * side;
        let ring = rounded_corners(
            &[
                (Vec2::new(x(0.30), 0.86), 0.0),
                (Vec2::new(x(0.30), 0.20), 0.0),
                (Vec2::new(x(OVERHANG - 0.05), 0.05), 0.0),
                (Vec2::new(x(OVERHANG - 0.05), -DECK + 0.08), 0.0),
                (Vec2::new(x(OVERHANG + 0.13), -DECK + 0.08), 0.05),
                (Vec2::new(x(OVERHANG + 0.13), 0.28), 0.12),
                (Vec2::new(x(0.54), 0.44), 0.12),
                (Vec2::new(x(0.48), 0.86), 0.05),
            ],
            true,
            2,
        );
        let clip = sweep_ring(&Profile::ring(&ring), &[-1.05, -0.5, 0.0, 0.5, 1.05]);
        dark.append(&bend.attach(&clip, s), Transform::IDENTITY);
        // Three ridges for the thumb.
        for k in -1..=1 {
            let ridge = crate::mesh::rounded_box(Vec3::new(0.09, 0.26, 0.08), 0.05, 1);
            let place = Vec3::new(x(OVERHANG + 0.13), -0.24, k as f32 * 0.36);
            let ridge = ridge.transformed(Transform::from_translation(place));
            dark.append(&bend.attach(&ridge, s), Transform::IDENTITY);
        }
    }
    let place = Transform::from_translation(at.pos);
    piece.add_part("track_clip", dark, style.clip, place);

    let mut pins = MeshData::default();
    for x in [-0.95, 0.95] {
        for z in [-1.4, 1.4] {
            // A flat button on the road, and the mushroom head that snaps in below.
            let mut pin =
                cylinder(0.40, 0.12, 0.05, 20).transformed(Transform::from_xyz(0.0, -0.075, 0.0));
            pin.append(&star_button(), Transform::from_xyz(0.0, 0.044, 0.0));
            pin.append(
                &cylinder(0.34, 0.14, 0.06, 16),
                Transform::from_xyz(0.0, -FLOOR - 0.36, 0.0),
            );
            let pin = pin.transformed(Transform::from_xyz(x, 0.0, z));
            pins.append(&bend.attach(&pin, s), Transform::IDENTITY);
        }
    }
    piece.add_part("track_pin", pins, style.pin, place);
}

/// A tiny raised star, the mark on every pin.
fn star_button() -> MeshData {
    plate(&poly::star(5, 0.21, 0.10), &[], 0.02, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::track::Walk;

    #[test]
    fn pieces_have_a_handy_length_and_cover_the_run() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .straight(37.0)
            .booster(110.0)
            .left(30.0, 90.0)
            .finish();
        let run = &route.runs[0];
        let joints = joints(run);
        assert_eq!(joints[0], 0.0);
        assert!((joints[joints.len() - 1] - run.length()).abs() < 1e-3);
        for pair in joints.windows(2) {
            assert!((11.0..=24.0).contains(&(pair[1] - pair[0])), "{joints:?}");
        }
        // The booster is a piece of its own.
        assert!(joints.iter().any(|j| (j - 37.0).abs() < 0.3));
    }

    #[test]
    fn a_piece_is_closed_within_budget_and_faces_outward() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .left(30.0, 90.0)
            .finish()
            .with_ends(End::Apron, End::Open);
        let run = &route.runs[0];
        let section = Section::road();
        let bend = Bend::new(run, Vec3::ZERO);
        let mesh = piece_mesh(&bend, &section, 0.0, 16.0);
        let report = analyze(&mesh);
        assert_eq!(report.open_edges, 0, "{report:?}");
        assert_eq!(report.flipped, 0, "{report:?}");
        assert!(report.triangles < 6000, "{}", report.triangles);
        let apron = Bend {
            squash: apron_squash,
            ..bend
        };
        let mesh = piece_mesh(&apron, &section, -APRON, 0.0);
        let report = analyze(&mesh);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        // The lip is thin and lies on the ground.
        let lip = mesh
            .positions
            .iter()
            .filter(|p| run.start().forward.dot(**p - run.start().pos) < -APRON + 0.2)
            .map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!((-DECK..-DECK + 0.2).contains(&lip), "{lip}");
    }

    #[test]
    fn joints_are_solid_little_parts() {
        let route = Walk::new(Vec3::ZERO, 0.0).left(40.0, 60.0).finish();
        let mut piece = Piece::default();
        add_joint(&mut piece, &route.runs[0], 16.0, &Style::default());
        for part in &piece.parts {
            let report = analyze(&part.mesh);
            assert_eq!(report.flipped, 0, "{} {report:?}", part.name);
            assert_eq!(report.open_edges, 0, "{} {report:?}", part.name);
        }
    }
}
