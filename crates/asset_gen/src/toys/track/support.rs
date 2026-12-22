//! What holds the road up: towers that snap together from tubes and collars, clamps that grip a table edge,
//! and plates that hook onto the front of a board.
//!
//! A tower has one post on each side of the road, so cars can drive through below. Posts stand upright and
//! never pass through a lower part of the track: a spiral gets posts that all its turns share.

use super::route::{End, Route, Run, Sample};
use super::section::{Bend, DECK, OVERHANG};
use super::{Clamp, Style, road};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::toys::geom::shapes::{cylinder, extrude, sphere};
use crate::toys::geom::{Profile, revolve, rounded_corners, sweep_ring};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, TAU};

const POST_RADIUS: f32 = 0.62;
/// Space between a post and the road beside it.
const POST_GAP: f32 = 0.32;
const FOOT_RADIUS: f32 = 1.95;
const FOOT_HEIGHT: f32 = 0.5;
/// Length of one tube; a collar covers every joint.
const TUBE: f32 = 10.0;
/// The cross-beam under the road.
const BEAM_HALF: Vec2 = Vec2::new(0.55, 0.32);
const BEAM_DROP: f32 = DECK + 0.30;
/// Cross-bars stay this far above the ground so that every vehicle fits below.
const HEADROOM: f32 = 8.5;
/// The middle of a beam stays this far above the ground.
const LOWEST_BEAM: f32 = 0.45;
/// Posts shorter than this are left out: the road lies on the ground.
const SHORTEST: f32 = 1.4;
/// Towers stand about this far apart.
const SPACING: f32 = 26.0;

/// One upright post.
#[derive(Clone, Copy, Debug)]
struct Post {
    foot: Vec3,
    top: Vec3,
}

/// A place where the road is held.
#[derive(Clone, Debug)]
struct Tower {
    at: Sample,
    posts: [Option<Post>; 2],
    /// How far the beam reaches to the left and to the right.
    reach: [f32; 2],
    /// Level bars between the posts.
    bars: Vec<(Vec3, Vec3)>,
}

/// How far the road spreads to one side (`1` is left), seen from above, along the level direction `across`.
fn spread(at: &Sample, across: Vec3, side: f32) -> f32 {
    let half = at.width / 2.0;
    let rail = at.rails[usize::from(side < 0.0)];
    [
        Vec3::new((half + OVERHANG + 0.13) * side, -DECK, 0.0),
        Vec3::new((half + 0.56) * side, rail, 0.0),
    ]
    .map(|p| (at.point(p) - at.pos).dot(across) * side)
    .into_iter()
    .fold(f32::MIN, f32::max)
}

/// Level direction to the left of the road.
fn across(at: &Sample) -> Vec3 {
    at.left().with_y(0.0).normalize_or(Vec3::X)
}

/// Where along the beam a post has to stand so that it clears the road, however much that leans.
fn reach(at: &Sample, side: f32) -> f32 {
    let across = across(at);
    let wanted = spread(at, across, side) + POST_RADIUS + POST_GAP;
    let (level, lean) = (at.left().dot(across).max(0.4), at.up.dot(across));
    (wanted + BEAM_DROP * lean * side) / level
}

/// Adds towers under every run. `ground` tells the height of what a post at a point stands on, or `None`
/// where nothing may stand.
pub fn add_towers(
    piece: &mut Piece,
    route: &Route,
    style: &Style,
    ground: &dyn Fn(Vec3) -> Option<f32>,
    detail: Detail,
) {
    for run in &route.runs {
        for s in places(run) {
            // A little further on may be free where this spot is not.
            let tower = [0.0, 2.5, -2.5, 5.0, -5.0, 7.5, -7.5]
                .into_iter()
                .map(|d| s + d)
                .filter(|s| (0.0..=run.length()).contains(s))
                .filter_map(|s| tower(route, run.at(s), ground))
                .max_by_key(|t| t.posts.iter().flatten().count());
            if let Some(tower) = tower {
                add_solids(piece, &tower);
                if detail.visuals() {
                    add_visuals(piece, &tower, style);
                }
            }
        }
    }
}

/// Distances at which a run wants a tower.
fn places(run: &Run) -> Vec<f32> {
    let length = run.length();
    let joints = road::joints(run);
    // Free ends need holding close by; ends that lie on something do not.
    let first = if run.ends[0] == End::Open { 1.6 } else { 9.0 };
    let last = if run.ends[1] == End::Open {
        length - 1.6
    } else {
        length - 9.0
    };
    if last <= first {
        return vec![length / 2.0];
    }
    let count = ((last - first) / SPACING).ceil().max(1.0) as usize;
    let on_pad = |s: f32| super::booster::covers(run, s);
    (0..=count)
        .map(|i| {
            let ideal = first + (last - first) * i as f32 / count as f32;
            if i == 0 || i == count {
                return ideal;
            }
            // Towers look best where two pieces meet.
            joints
                .iter()
                .copied()
                .filter(|j| (j - ideal).abs() < SPACING * 0.3)
                .min_by(|a, b| (a - ideal).abs().total_cmp(&(b - ideal).abs()))
                .unwrap_or(ideal)
        })
        .filter(|s| !on_pad(*s))
        .collect()
}

fn tower(route: &Route, at: Sample, ground: &dyn Fn(Vec3) -> Option<f32>) -> Option<Tower> {
    // Upside down in a loop there is nothing to stand on.
    if at.up.y < -0.2 {
        return None;
    }
    let mut reach = [reach(&at, 1.0), reach(&at, -1.0)];
    let posts = [1.0, -1.0].map(|side| {
        let reach = &mut reach[usize::from(side < 0.0)];
        let top = at.point(Vec3::new(*reach * side, -BEAM_DROP, 0.0));
        let foot = top.with_y(ground(top)?);
        // On the low side of a bank the beam ends before it would go into the ground.
        let falls = -at.left().y * side;
        let missing = foot.y + LOWEST_BEAM - top.y;
        if missing > 0.0 && falls > 0.05 {
            *reach -= missing / falls;
        }
        let free = top.y - foot.y > SHORTEST && !blocked(route, top, foot.y);
        free.then_some(Post { foot, top })
    });
    // Too short a beam holds nothing: the road lies on the ground here.
    let standing = posts.iter().any(Option::is_some) && reach[0] + reach[1] > at.width * 0.4;
    let mut bars = cross_bars(posts);
    bars.retain(|bar| !in_the_way(route, *bar));
    standing.then_some(Tower {
        at,
        posts,
        reach,
        bars,
    })
}

/// Whether a level bar would hang into a lower part of the track or into the cars on it.
fn in_the_way(route: &Route, (a, b): (Vec3, Vec3)) -> bool {
    let along = (b - a).normalize_or(Vec3::X);
    let length = a.distance(b);
    route.runs.iter().any(|run| {
        run.samples.iter().step_by(3).any(|q| {
            if !(-1.5..HEADROOM).contains(&(a.y - q.pos.y)) {
                return false;
            }
            let half = q.width / 2.0 + OVERHANG;
            let d = (q.pos - a).with_y(0.0);
            let s = d.dot(along);
            (-half..length + half).contains(&s) && (d - along * s).length() < 1.0
        })
    })
}

/// Whether an upright post would stand in a lower part of the track.
fn blocked(route: &Route, top: Vec3, ground: f32) -> bool {
    route.runs.iter().any(|run| {
        run.samples.iter().step_by(3).any(|q| {
            if q.pos.y > top.y - 0.6 || q.pos.y < ground - 0.5 {
                return false;
            }
            let d = (top - q.pos).with_y(0.0);
            let across = across(q);
            let along = across.cross(Vec3::Y);
            let room = POST_RADIUS + POST_GAP * 0.5;
            let sideways = d.dot(across);
            d.dot(along).abs() < 1.0
                && sideways < spread(q, across, 1.0) + room
                && -sideways < spread(q, across, -1.0) + room
        })
    })
}

fn add_solids(piece: &mut Piece, tower: &Tower) {
    let ground = GroundSurface::HardPlastic;
    for post in tower.posts.iter().flatten() {
        let height = post.top.y - post.foot.y;
        piece.solids.push(Solid {
            shape: SolidShape::Cylinder {
                radius: POST_RADIUS,
                height,
            },
            transform: Transform::from_translation(post.foot + Vec3::Y * height / 2.0),
            ground,
        });
        // The foot is a low cone that wheels can roll over.
        let ring = |radius: f32, y: f32| {
            (0..12).map(move |i| {
                let d = Vec2::from_angle(i as f32 / 12.0 * TAU) * radius;
                Vec3::new(d.x, y, d.y)
            })
        };
        piece.solids.push(Solid {
            shape: SolidShape::Hull {
                points: ring(FOOT_RADIUS, 0.0)
                    .chain(ring(1.1, FOOT_HEIGHT))
                    .collect(),
            },
            transform: Transform::from_translation(post.foot),
            ground,
        });
    }
    let (transform, half) = beam(tower);
    piece.solids.push(Solid {
        shape: SolidShape::Box { half },
        transform,
        ground,
    });
    for &(a, b) in &tower.bars {
        let middle = (a + b) / 2.0;
        piece.solids.push(Solid {
            shape: SolidShape::Box {
                half: Vec3::new(0.3, 0.3, a.distance(b) / 2.0),
            },
            transform: Transform::from_translation(middle).looking_at(b, Vec3::Y),
            ground,
        });
    }
}

/// The cross-beam, from post to post.
fn beam(tower: &Tower) -> (Transform, Vec3) {
    let [left, right] = tower.reach;
    let mut transform = tower.at.transform();
    let middle = Vec3::new((left - right) / 2.0, -BEAM_DROP, 0.0);
    transform.translation = tower.at.point(middle);
    let half = Vec3::new((left + right) / 2.0, BEAM_HALF.y, BEAM_HALF.x);
    (transform, half)
}

/// Level bars between the two posts of a tall tower.
fn cross_bars(posts: [Option<Post>; 2]) -> Vec<(Vec3, Vec3)> {
    let [Some(a), Some(b)] = posts else {
        return Vec::new();
    };
    let (low, high) = (a.foot.y.max(b.foot.y), a.top.y.min(b.top.y));
    let mut out = Vec::new();
    let mut y = low + TUBE;
    while y < high - 2.0 {
        if y - low >= HEADROOM {
            out.push((a.foot.with_y(y), b.foot.with_y(y)));
        }
        y += TUBE;
    }
    out
}

fn add_visuals(piece: &mut Piece, tower: &Tower, style: &Style) {
    let origin = tower.at.pos.with_y(
        tower
            .posts
            .iter()
            .flatten()
            .map(|p| p.foot.y)
            .fold(f32::MAX, f32::min),
    );
    let local = |p: Vec3| p - origin;
    let mut tubes = MeshData::default();
    let mut joints = MeshData::default();

    for post in tower.posts.iter().flatten() {
        let height = post.top.y - post.foot.y;
        let foot = Transform::from_translation(local(post.foot));
        joints.append(&foot_mesh(), foot);
        let count = (height / TUBE).ceil().max(1.0) as u32;
        for i in 0..count {
            let (y0, y1) = (i as f32 * TUBE, ((i + 1) as f32 * TUBE).min(height));
            if y1 - y0 < 0.4 {
                break;
            }
            let tube = fluted_tube(y1 - y0);
            tubes.append(&tube, foot * Transform::from_xyz(0.0, y0, 0.0));
            if i > 0 {
                joints.append(&collar(), foot * Transform::from_xyz(0.0, y0, 0.0));
            }
        }
        // A ball cap where post and beam meet at any angle.
        let cap = Transform::from_translation(local(post.top));
        joints.append(&sphere(0.95, 24), cap);
        if height > 2.4 {
            joints.append(
                &cylinder(0.80, 0.9, 0.1, 24),
                cap * Transform::from_xyz(0.0, -1.35, 0.0),
            );
        }
    }

    // The beam, with a saddle that grips the skirts of the road.
    let (mut at_beam, half) = beam(tower);
    at_beam.translation = local(at_beam.translation);
    tubes.append(&rounded_box(half, 0.14, 3), at_beam);
    let mut turned = tower.at.transform();
    turned.translation = local(tower.at.point(Vec3::Y * -BEAM_DROP));
    for (side, reach) in [(1.0, tower.reach[0]), (-1.0, tower.reach[1])] {
        let x = tower.at.width / 2.0 + OVERHANG + 0.17;
        if reach < x {
            continue;
        }
        // The transform has `+X` on the right.
        let x = -x * side;
        joints.append(
            &rounded_box(Vec3::new(0.16, 0.62, 0.8), 0.08, 2),
            turned * Transform::from_xyz(x, 0.22, 0.0),
        );
    }

    let bars = &tower.bars;
    for (a, b) in bars {
        tubes.append(&rod(local(*a), local(*b), 0.30), Transform::IDENTITY);
    }
    // Thin diagonals between neighbouring bars, the way a crane is braced. Where a bar is missing
    // a lane runs through.
    for pair in bars.windows(2) {
        let ((a0, b0), (a1, b1)) = (pair[0], pair[1]);
        if a1.y - a0.y > TUBE * 1.5 {
            continue;
        }
        tubes.append(&rod(local(a0), local(b1), 0.17), Transform::IDENTITY);
        tubes.append(&rod(local(b0), local(a1), 0.17), Transform::IDENTITY);
    }
    // A beam held on one side only gets a strut.
    if let [Some(post), None] | [None, Some(post)] = tower.posts {
        let drop = (post.top.y - post.foot.y - 1.5).min(4.0);
        if drop > 1.0 {
            let far = tower.at.point(Vec3::Y * -BEAM_DROP);
            let low = post.top - Vec3::Y * drop;
            tubes.append(&rod(local(low), local(far), 0.30), Transform::IDENTITY);
        }
    }
    let at = Transform::from_translation(origin);
    piece.add_part("tower_tubes", tubes, style.tower, at);
    piece.add_part("tower_joints", joints, style.clip, at);
}

/// A tube with four lengthwise flutes, standing on the origin.
fn fluted_tube(height: f32) -> MeshData {
    let ring: Vec<Vec2> = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * TAU;
            let flute = ((a * 4.0).cos() * 0.5 + 0.5).powi(6) * 0.10;
            Vec2::from_angle(a) * (POST_RADIUS - flute)
        })
        .collect();
    sweep_ring(&Profile::ring(&ring), &[0.0, height])
        .transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)))
}

/// Ring over the joint of two tubes, centred on it.
fn collar() -> MeshData {
    let ring = rounded_corners(
        &[
            (Vec2::new(0.5, -0.62), 0.0),
            (Vec2::new(0.76, -0.62), 0.07),
            (Vec2::new(0.76, -0.34), 0.0),
            (Vec2::new(0.88, -0.26), 0.05),
            (Vec2::new(0.88, 0.26), 0.05),
            (Vec2::new(0.76, 0.34), 0.0),
            (Vec2::new(0.76, 0.62), 0.07),
            (Vec2::new(0.5, 0.62), 0.0),
        ],
        true,
        1,
    );
    revolve(&Profile::ring(&ring), 22, 0.88)
}

/// A round foot with a sloping rim and a socket for the tube.
fn foot_mesh() -> MeshData {
    let ring = rounded_corners(
        &[
            (Vec2::new(0.0, 0.0), 0.0),
            (Vec2::new(FOOT_RADIUS, 0.0), 0.05),
            (Vec2::new(FOOT_RADIUS, 0.14), 0.06),
            (Vec2::new(1.25, 0.40), 0.12),
            (Vec2::new(0.98, FOOT_HEIGHT), 0.10),
            (Vec2::new(0.88, 1.35), 0.08),
            (Vec2::new(0.0, 1.35), 0.0),
        ],
        true,
        3,
    );
    let mut out = revolve(&Profile::ring(&ring), 40, FOOT_RADIUS);
    // Six stiffening fins from the rim to the socket.
    for i in 0..6 {
        let fin = extrude(
            &[
                Vec2::new(0.8, 0.2),
                Vec2::new(1.72, 0.2),
                Vec2::new(0.8, 1.12),
            ],
            &[],
            -0.09,
            0.09,
            0.03,
            0.03,
            1,
        );
        let turn = Quat::from_rotation_y((i as f32 + 0.5) / 6.0 * TAU);
        out.append(&fin, Transform::from_rotation(turn));
    }
    out
}

/// A round rod between two points.
fn rod(a: Vec3, b: Vec3, radius: f32) -> MeshData {
    let length = a.distance(b);
    let turn = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y));
    cylinder(radius, length, 0.02, 14)
        .transformed(Transform::from_translation(a).with_rotation(turn))
}

/// Two C-clamps that hold the road where it crosses the edge of a table.
pub fn add_clamp(piece: &mut Piece, run: &Run, clamp: &Clamp, style: &Style, detail: Detail) {
    let at = run.at(clamp.s);
    // In the clamp's own space the table lies towards `-z`.
    let facing = if clamp.table_ahead { -1.0 } else { 1.0 };
    let thick = clamp.thickness;
    let v = Vec2::new;
    // Drawn with `x` along the road and `y` up, from the top of the table.
    let bracket = rounded_corners(
        &[
            (v(-3.0, 0.02), 0.08),
            (v(0.12, 0.02), 0.05),
            (v(0.12, -thick - 1.5), 0.12),
            (v(-2.5, -thick - 1.5), 0.10),
            (v(-2.5, -thick - 2.2), 0.20),
            (v(0.85, -thick - 2.2), 0.55),
            (v(0.85, 0.52), 0.35),
            (v(-3.0, 0.52), 0.16),
        ],
        true,
        4,
    );
    for side in [1.0, -1.0] {
        let x = (at.width / 2.0 + OVERHANG + 0.78) * side;
        // From the drawing to the world: along the road, up, across.
        let mut turned = at.transform();
        turned.translation = at.point(Vec3::new(x, -DECK, 0.0));
        turned.rotation *= Quat::from_rotation_y(FRAC_PI_2 * facing);
        let ground = GroundSurface::HardPlastic;
        for (center, half) in [
            (Vec3::new(-1.1, 0.27, 0.0), Vec3::new(1.95, 0.25, 0.55)),
            (
                Vec3::new(0.48, -thick / 2.0 - 0.9, 0.0),
                Vec3::new(0.36, thick / 2.0 + 1.3, 0.55),
            ),
        ] {
            piece.solids.push(Solid {
                shape: SolidShape::Box { half },
                transform: turned * Transform::from_translation(center),
                ground,
            });
        }
        if !detail.visuals() {
            continue;
        }
        let body = extrude(&bracket, &[], -0.55, 0.55, 0.09, 0.09, 2);
        piece.add_part("clamp", body, style.clip, turned);
        // Thumb screw with a pressure pad under the table.
        let mut screw = MeshData::default();
        let place = |y: f32| Transform::from_xyz(-1.55, -thick + y, 0.0);
        screw.append(&cylinder(0.62, 0.26, 0.08, 24), place(-0.27));
        for i in 0..12 {
            screw.append(
                &cylinder(0.33, 0.15, 0.06, 16),
                place(-0.42 - 0.2 * i as f32),
            );
        }
        screw.append(&thumb_wheel(), place(-3.1));
        // An ear that reaches from the bracket to the skirt of the road.
        let ear = rounded_box(Vec3::new(1.0, 0.18, 0.5), 0.07, 2);
        screw.append(&ear, Transform::from_xyz(-1.6, 0.36, 0.5 * side * facing));
        piece.add_part("clamp_screw", screw, style.pin, turned);
    }
}

fn thumb_wheel() -> MeshData {
    let ring: Vec<Vec2> = (0..60)
        .map(|i| {
            let a = i as f32 / 60.0 * TAU;
            Vec2::from_angle(a) * (0.92 + 0.07 * (a * 10.0).cos())
        })
        .collect();
    extrude(&ring, &[], -0.24, 0.24, 0.07, 0.07, 2)
        .transformed(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)))
}

/// Hooks the end of a run onto the front of a board that is level with the road.
pub fn add_plate(
    piece: &mut Piece,
    run: &Run,
    at_end: bool,
    height: f32,
    style: &Style,
    detail: Detail,
) {
    let s = if at_end { run.length() } else { 0.0 };
    let outward = if at_end { 1.0 } else { -1.0 };
    let at = run.at(s);
    let half = at.width / 2.0 + 0.75;
    let height = height.max(1.5);
    let middle = Vec3::new(0.0, -0.08 - height / 2.0, -0.22 * outward);
    let mut transform = at.transform();
    transform.translation = at.point(middle);
    piece.solids.push(Solid {
        shape: SolidShape::Box {
            half: Vec3::new(half, height / 2.0, 0.2),
        },
        transform,
        ground: GroundSurface::HardPlastic,
    });
    if !detail.visuals() {
        return;
    }
    let bend = Bend::new(run, at.pos);
    let mut plate = rounded_box(Vec3::new(half, height / 2.0, 0.2), 0.12, 3)
        .transformed(Transform::from_translation(middle));
    let mut screws = MeshData::default();
    // Brackets that carry the road, and a screw in every corner of the plate.
    let reach = (height - 0.6).min(4.0);
    for x in [-half + 1.3, -half * 0.33, half * 0.33, half - 1.3] {
        let bracket = extrude(
            &[
                Vec2::new(0.0, -0.30),
                Vec2::new(0.0, -0.30 - reach),
                Vec2::new(reach * 0.35, -0.30 - reach * 0.75),
                Vec2::new(reach, -0.30),
            ],
            &[],
            -0.14,
            0.14,
            0.05,
            0.05,
            1,
        );
        // Drawn away from the board; `x` of the drawing runs back along the road.
        let turn = Quat::from_rotation_y(FRAC_PI_2 * outward);
        let place = Transform::from_xyz(x, 0.0, -0.3 * outward).with_rotation(turn);
        plate.append(&bracket, place);
    }
    for x in [-half + 0.7, half - 0.7] {
        for y in [-0.75, -height + 0.55] {
            let turn = Quat::from_rotation_x(-FRAC_PI_2 * outward);
            let place = Transform::from_xyz(x, y, -0.41 * outward).with_rotation(turn);
            screws.append(&super::booster::screw(0.3), place);
        }
    }
    let place = Transform::from_translation(at.pos);
    piece.add_part("track_plate", bend.attach(&plate, s), style.clip, place);
    piece.add_part("track_screws", bend.attach(&screws, s), style.pin, place);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::track::Walk;

    #[test]
    fn parts_are_closed() {
        for (name, mesh) in [
            ("tube", fluted_tube(10.0)),
            ("collar", collar()),
            ("foot", foot_mesh()),
            ("rod", rod(Vec3::ZERO, Vec3::new(3.0, 4.0, 1.0), 0.3)),
            ("wheel", thumb_wheel()),
        ] {
            let report = analyze(&mesh);
            assert_eq!(
                (report.open_edges, report.flipped),
                (0, 0),
                "{name} {report:?}"
            );
        }
    }

    #[test]
    fn posts_keep_out_of_the_turns_below() {
        let route = Walk::new(Vec3::Y * 75.0, 0.0)
            .straight(12.0)
            .spiral_left(24.0, 900.0, -72.0)
            .finish();
        let mut piece = Piece::default();
        add_towers(
            &mut piece,
            &route,
            &Style::default(),
            &|_| Some(0.0),
            Detail::SolidsOnly,
        );
        let posts: Vec<(Vec3, f32)> = piece
            .solids
            .iter()
            .filter_map(|s| match s.shape {
                SolidShape::Cylinder { height, .. } => Some((s.transform.translation, height)),
                _ => None,
            })
            .collect();
        assert!(posts.len() > 12, "{}", posts.len());
        for (middle, height) in posts {
            for q in &route.runs[0].samples {
                let level = (q.pos.y - middle.y).abs() < height / 2.0 - 1.5;
                let apart = (q.pos - middle).with_y(0.0).length();
                assert!(!level || apart > 4.6, "post at {middle} hits {}", q.pos);
            }
        }
    }
}
