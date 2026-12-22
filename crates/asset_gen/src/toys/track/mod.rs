//! Snap-together orange stunt track.
//!
//! 1. Say where it goes, as a [`Route`]: [`Walk`] lays segments one after the other, [`through`] runs a
//!    smooth road through control points. Positions are on the **driving surface**, which is [`DECK`] above
//!    whatever the track lies on.
//! 2. [`build`] turns the route into a [`Track`]: meshes, solids, towers down to the ground, booster volumes
//!    and the centre line for navigation.
//!
//! ```
//! use asset_gen::prelude::*;
//! use asset_gen::toys::track::{self, End, Style, Walk};
//! use bevy::prelude::*;
//!
//! let route = Walk::new(Vec3::new(-120.0, 53.0, 0.0), -1.57)
//!     .straight(20.0)
//!     .booster(110.0)
//!     .rise(12.0, 50.0)
//!     .right(32.0, 90.0)
//!     .to(Vec3::new(40.0, 75.8, 60.0), 0.0)
//!     .finish()
//!     .with_ends(End::Apron, End::Apron);
//! let track = track::build(&route, &Style::default(), &|_below| Some(0.0), Detail::SolidsOnly);
//! assert!(track.piece.solids.len() > 5 && track.centre.len() > 10);
//! ```

mod booster;
mod road;
mod route;
mod section;
mod settle;
mod spline;
mod support;
mod walk;

pub use route::{
    Bank, DEFAULT_LANE, End, Feature, FeatureKind, LANE_RANGE, RAIL_HEIGHT, Route, Run, Sample,
    Side, Waypoint, launch_speed,
};
pub use section::{DECK, OVERHANG};
pub use spline::{Node, through};
pub use walk::{BOOSTER_LENGTH, Walk};

use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use section::{Bend, Section, Station};

/// Length of the flap at an [`End::Apron`].
pub const APRON: f32 = 6.0;
/// Turn between two rows of the collision mesh, and its longest straight row. Fine enough that wheels feel
/// no facets.
const SOLID_ANGLE: f32 = 0.022;
const SOLID_STEP: f32 = 6.0;
/// Distance between points of the centre line, on straights and at most this much turn apart.
const NAV_STEP: f32 = 12.0;
const NAV_ANGLE: f32 = 0.35;

/// Colours and extras of a track.
#[derive(Clone, Debug)]
pub struct Style {
    pub road: Surface,
    /// Clips, tongues, tower joints, clamps.
    pub clip: Surface,
    /// Pins, screws and switches.
    pub pin: Surface,
    /// Tubes and beams of the towers.
    pub tower: Surface,
    /// Booster housing.
    pub machine: Surface,
    /// Arrows and light strips.
    pub glow: Surface,
    /// Whether towers are built.
    pub towers: bool,
    /// Places where the road is clamped to a table.
    pub clamps: Vec<Clamp>,
}

impl Default for Style {
    fn default() -> Self {
        let plastic = |color| Surface::tinted(SurfaceKind::ColorPlastic, color);
        Self {
            road: Surface::new(SurfaceKind::TrackPlastic),
            clip: plastic([24, 92, 104]),
            pin: plastic([188, 214, 48]),
            tower: plastic([46, 158, 164]),
            machine: plastic([44, 48, 74]),
            glow: Surface::tinted(SurfaceKind::EnergyGlow, [150, 255, 235]),
            towers: true,
            clamps: Vec::new(),
        }
    }
}

/// Two C-clamps, one on each side, where the road crosses the edge of a table it lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clamp {
    /// Which run, and at what distance the edge is.
    pub run: usize,
    pub s: f32,
    /// Thickness of the table top.
    pub thickness: f32,
    /// The table begins here (the road comes in from outside) instead of ending here.
    pub table_ahead: bool,
}

/// A point of the centre line, for navigation, race gates and pickups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentrePoint {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    /// Half the drivable width.
    pub half_width: f32,
    pub run: usize,
    /// Distance along its run.
    pub s: f32,
    /// What the road does here, if it is special.
    pub on: Option<FeatureKind>,
}

/// Where a booster pushes: spawn a `Volume` with `VolumeEffect::Booster` here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoosterPad {
    pub transform: Transform,
    pub half: Vec3,
    pub speed: f32,
}

/// A gap in the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub from: Vec3,
    pub to: Vec3,
    /// Speed that lands exactly on the first edge of the far side. Faster is fine.
    pub min_speed: f32,
}

/// Everything [`build`] makes of a route.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// In world coordinates: spawn it with an identity transform. Parts called `Spin_X_*` or `Spin_Y_*` turn
    /// around that axis of their own transform; turning the positive way carries cars forward.
    pub piece: Piece,
    pub centre: Vec<CentrePoint>,
    pub boosters: Vec<BoosterPad>,
    pub jumps: Vec<Jump>,
}

/// Builds a track. `ground` gives the height of the floor or furniture below a point, or `None` where no post
/// may stand. Where a banked curve would sink into it, the road is lifted (see [`Route::resting_on`]).
pub fn build(
    route: &Route,
    style: &Style,
    ground: &dyn Fn(Vec3) -> Option<f32>,
    detail: Detail,
) -> Track {
    let route = &route.clone().resting_on(ground);
    let mut track = Track::default();
    let piece = &mut track.piece;
    for (index, run) in route.runs.iter().enumerate() {
        if run.length() < 1.0 {
            continue;
        }
        piece.solids.push(road_solid(run));
        if detail.visuals() {
            road::add_road(piece, run, style);
        }
        for feature in &run.features {
            if let FeatureKind::Booster { speed } = feature.kind {
                track.boosters.push(booster::pad(run, feature, speed));
                booster::add_solids(piece, run, feature);
                if detail.visuals() {
                    booster::add_visuals(piece, run, feature, style);
                }
            }
        }
        for (end, at_end) in [(run.ends[0], false), (run.ends[1], true)] {
            if let End::Plate { height } = end {
                support::add_plate(piece, run, at_end, height, style, detail);
            }
        }
        track.centre.extend(centre_line(run, index));
    }
    for clamp in &style.clamps {
        if let Some(run) = route.runs.get(clamp.run) {
            support::add_clamp(piece, run, clamp, style, detail);
        }
    }
    if style.towers {
        support::add_towers(piece, route, style, ground, detail);
    }
    for i in 0..route.runs.len().saturating_sub(1) {
        if let Some(min_speed) = route.jump_speed(i) {
            track.jumps.push(Jump {
                from: route.runs[i].end().pos,
                to: route.runs[i + 1].start().pos,
                min_speed,
            });
        }
    }
    track
}

/// The drivable shape of a run: one closed mesh without seams, aprons included.
fn road_solid(run: &Run) -> Solid {
    let section = Section::solid();
    let bend = Bend {
        squash: road::apron_squash,
        ..Bend::new(run, Vec3::ZERO)
    };
    let length = run.length();
    let mut rows = run.stations(0.0, length, SOLID_ANGLE, SOLID_STEP);
    let apron = |i: usize| APRON * i as f32 / 10.0;
    if run.ends[0] == End::Apron {
        rows.splice(0..0, (1..=10).rev().map(|i| -apron(i)));
    }
    if run.ends[1] == End::Apron {
        rows.extend((1..=10).map(|i| length + apron(i)));
    }
    let rows: Vec<Station> = rows.into_iter().map(Station::plain).collect();
    let ring = &section.outline;
    let count = ring.len() as u32;
    let mut positions = Vec::with_capacity(rows.len() * ring.len());
    let mut triangles = Vec::new();
    for row in &rows {
        let (at, shape) = (run.at(row.s), bend.shape(row.s));
        positions.extend(ring.iter().map(|p| at.point(shape.apply(*p).extend(0.0))));
    }
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..count {
            let next = (j + 1) % count;
            let (a, b) = (i * count + j, i * count + next);
            triangles.extend([[a, b, b + count], [a, b + count, a + count]]);
        }
    }
    for (row, forward) in [(0, false), (rows.len() - 1, true)] {
        let base = row as u32 * count;
        for t in crate::toys::geom::poly::triangulate(&[ring]) {
            let [a, b, c] = t.map(|i| base + i);
            triangles.push(if forward { [a, b, c] } else { [a, c, b] });
        }
    }
    Solid {
        shape: SolidShape::Mesh {
            positions,
            triangles,
        },
        transform: Transform::IDENTITY,
        ground: GroundSurface::PlasticTrack,
    }
}

/// Points along a run for bots, closer together in curves.
fn centre_line(run: &Run, index: usize) -> impl Iterator<Item = CentrePoint> + use<> {
    let rows = run.stations(0.0, run.length(), NAV_ANGLE, NAV_STEP);
    let points: Vec<CentrePoint> = rows
        .into_iter()
        .map(|s| {
            let at = run.at(s);
            CentrePoint {
                position: at.pos,
                forward: at.forward,
                up: at.up,
                half_width: at.width / 2.0,
                run: index,
                s,
                on: run
                    .features
                    .iter()
                    .find(|f| s >= f.s0 - 0.5 && s <= f.s1 + 0.5)
                    .map(|f| f.kind),
            }
        })
        .collect();
    points.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    /// Every kind of segment in one track.
    fn grand_tour() -> Route {
        Walk::new(Vec3::new(0.0, 60.0, 0.0), 0.0)
            .straight(20.0)
            .booster(110.0)
            .left(30.0, 90.0)
            .s_bend(-14.0, 50.0)
            .hump(5.0, 50.0)
            .spiral_right(28.0, 450.0, -36.0)
            .width(11.0)
            .loop_the_loop(14.0, 1.0)
            .straight(12.0)
            .kicker(16.0, 45.0)
            .jump(28.0, 6.0, 16.0)
            .straight(8.0)
            .climb_at(0.0, 45.0)
            .straight(10.0)
            .finish()
            .with_ends(End::Apron, End::Plate { height: 4.0 })
            .open_rail(0, Side::Right, 60.0, 80.0)
    }

    #[test]
    fn solids_are_the_same_with_and_without_visuals() {
        let route = grand_tour();
        let style = Style {
            clamps: vec![Clamp {
                run: 0,
                s: 6.0,
                thickness: 4.0,
                table_ahead: false,
            }],
            ..default()
        };
        let full = build(&route, &style, &|_| Some(0.0), Detail::Full);
        let bare = build(&route, &style, &|_| Some(0.0), Detail::SolidsOnly);
        assert!(bare.piece.parts.is_empty() && full.piece.parts.len() > 40);
        assert_eq!(full.piece.solids.len(), bare.piece.solids.len());
        for (a, b) in full.piece.solids.iter().zip(&bare.piece.solids) {
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
        }
        assert_eq!((full.boosters.len(), full.jumps.len()), (1, 1));
        assert!(
            (25.0..90.0).contains(&full.jumps[0].min_speed),
            "{:?}",
            full.jumps
        );
    }

    #[test]
    fn every_visible_part_is_closed_and_faces_outward() {
        let track = build(
            &grand_tour(),
            &Style::default(),
            &|_| Some(0.0),
            Detail::Full,
        );
        let mut triangles = 0;
        for part in &track.piece.parts {
            let report = analyze(&part.mesh);
            triangles += report.triangles;
            assert_eq!(report.bad_numbers, 0, "{} {report:?}", part.name);
            assert_eq!(report.flipped, 0, "{} {report:?}", part.name);
            assert!(report.triangles < 14_000, "{} {report:?}", part.name);
        }
        println!("{} parts, {triangles} triangles", track.piece.parts.len());
    }

    #[test]
    fn a_banked_curve_on_the_floor_does_not_sink_into_it() {
        let route = Walk::new(Vec3::new(0.0, DECK, 0.0), 0.0)
            .straight(18.0)
            .booster(110.0)
            .left(30.0, 90.0)
            .straight(12.0)
            .finish()
            .with_ends(End::Apron, End::Apron);
        let track = build(&route, &Style::default(), &|_| Some(0.0), Detail::Full);
        for part in &track.piece.parts {
            let (lo, _) = part.mesh.transformed(part.transform).bounds().unwrap();
            // The rollers of the booster dip into the floor a little, where nobody sees it.
            assert!(lo.y > -0.17, "{} goes down to {}", part.name, lo.y);
        }
        // The booster stays where it was planned, and the ends stay on the floor.
        let pad = track.boosters[0].transform.translation;
        assert!((pad.z + 25.5).abs() < 0.8, "{pad}");
        let end = track.centre.last().unwrap();
        assert!((end.position.y - DECK).abs() < 1e-3 && end.forward.y.abs() < 1e-3);
    }

    #[test]
    fn an_open_rail_leaves_the_edge_flat() {
        let route = Walk::new(Vec3::ZERO, 0.0)
            .straight(60.0)
            .finish()
            .open_rail(0, Side::Left, 20.0, 40.0);
        let solid = road_solid(&route.runs[0]);
        let SolidShape::Mesh { positions, .. } = &solid.shape else {
            panic!("the road is a mesh");
        };
        let highest = |x: std::ops::Range<f32>, z: std::ops::Range<f32>| {
            positions
                .iter()
                .filter(|p| x.contains(&p.x) && z.contains(&-p.z))
                .map(|p| p.y)
                .fold(f32::MIN, f32::max)
        };
        assert!(highest(-7.0..-4.0, 20.0..40.0) < 0.05);
        assert!(highest(4.0..7.0, 20.0..40.0) > RAIL_HEIGHT - 0.1);
        assert!(highest(-7.0..-4.0, 0.0..15.0) > RAIL_HEIGHT - 0.1);
    }

    #[test]
    fn the_solid_is_closed_and_faces_outward() {
        // The level corrects contacts at the seams of tracks, and that works for such meshes only.
        for run in &grand_tour().runs {
            let SolidShape::Mesh {
                positions,
                triangles,
            } = road_solid(run).shape
            else {
                panic!("the road is a mesh");
            };
            let mut sides: std::collections::BTreeMap<(u32, u32), i32> = default();
            let mut volume = 0.0;
            for t in &triangles {
                let [a, b, c] = t.map(|i| positions[i as usize] - positions[0]);
                volume += a.dot(b.cross(c)) / 6.0;
                for (from, to) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    // Every edge is walked once in each direction.
                    let way = if from < to { 1 } else { -1 };
                    *sides.entry((from.min(to), from.max(to))).or_default() += way;
                }
            }
            assert!(sides.values().all(|ways| *ways == 0));
            assert!(volume > 100.0, "{volume}");
        }
    }

    #[test]
    fn the_collision_mesh_has_no_kinks_a_wheel_could_feel() {
        let route = grand_tour();
        for run in &route.runs {
            let rows = run.stations(0.0, run.length(), SOLID_ANGLE, SOLID_STEP);
            for pair in rows.windows(2) {
                let (a, b) = (run.at(pair[0]), run.at(pair[1]));
                assert!(a.forward.angle_between(b.forward) < 0.045);
                // The surface between two rows stays close to the true road.
                let middle = run.at((pair[0] + pair[1]) / 2.0);
                let chord = (a.pos + b.pos) / 2.0;
                let off = (middle.pos - chord).dot(middle.up).abs();
                assert!(off < 0.02, "{off} at {}", pair[0]);
            }
        }
    }
}
