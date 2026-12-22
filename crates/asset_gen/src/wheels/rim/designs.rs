//! The centres of the rims. Radii are shares of the clear space inside the barrel, heights along the
//! axle are measured from the wheel centre, `+X` towards the viewer.

use super::hardware::{bolt, hex, nut, stud};
use super::pressed::Pressed;
use super::{RimSpec, circle_of};
use crate::mesh::MeshData;
use crate::wheels::kit::{Profile, finish};
use crate::wheels::plate::{Cell, Relief, Window, arc, line, plate, sector};
use crate::wheels::stamp::{half_circle, half_window};
use crate::wheels::style::RimDesign;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Where the centre sits in the barrel.
pub struct Layout {
    /// Front of the centre at the hub.
    pub hub: f32,
    /// Front of the centre where it meets the barrel.
    pub edge: f32,
    /// Back of the centre at the hub: the face the brake disc is bolted to.
    pub seat: f32,
    /// The furthest any part of the centre reaches back.
    pub back: f32,
}

pub fn layout(spec: &RimSpec) -> Layout {
    let (b, r) = (spec.bead, spec.radius);
    let x = spec.twin;
    let at = |hub: f32, edge: f32, thick: f32, back: f32| Layout {
        hub: x + hub,
        edge: x + edge,
        seat: x + hub - thick,
        back: x + hub.min(edge) - back,
    };
    match spec.design {
        RimDesign::FiveSpoke => at(b * 0.62, b * 0.34, r * 0.17, r * 0.12),
        RimDesign::DeepDish => at(b * 0.10, b * 0.04, r * 0.12, r * 0.17),
        RimDesign::Mesh => at(b * 0.55, b * 0.66, r * 0.12, r * 0.19),
        RimDesign::WagonSteel => at(b * 0.35, b * 0.42, r * 0.055, r * 0.24),
        RimDesign::BeadLock => at(b * 0.22, b * 0.55, r * 0.11, r * 0.12),
        RimDesign::RcStar => at(b * 0.55, b * 0.80, r * 0.10, r * 0.13),
        RimDesign::TruckHub if spec.twin > 0.0 => at(b * 0.30 - x, -x * 0.65, r * 0.07, 0.08 * r),
        RimDesign::TruckHub => at(b * 1.12, b * 0.30, r * 0.07, 0.08 * r),
    }
}

/// The inside of the barrel from the lip down to the centre, as (radius, height) relative to its tyre.
pub fn dish(spec: &RimSpec) -> Vec<(f32, f32)> {
    let (r, b, t) = (spec.radius, spec.bead, spec.metal());
    let inside = spec.inside();
    let edge = layout(spec).edge - spec.twin;
    match spec.design {
        // Two steps: the lip is a ring of its own, bolted on.
        RimDesign::DeepDish => vec![
            (r - t * 0.7, b * 0.92),
            (r - t, b * 0.80),
            (r - t * 1.05, edge + (b - edge) * 0.42),
            (r - t * 1.3, edge + (b - edge) * 0.36),
            (inside + t * 0.5, edge + (b - edge) * 0.34),
            (inside, edge + (b - edge) * 0.28),
        ],
        RimDesign::TruckHub => vec![
            (r - t * 0.7, b * 0.90),
            (r - t * 1.1, b * 0.70),
            (inside, b * 0.45),
        ],
        _ => vec![
            (r - t * 0.7, b * 0.95),
            (r - t * 1.1, b * 0.84),
            (inside + t * 0.3, edge + (b * 0.84 - edge) * 0.35),
            (inside, edge + (b * 0.84 - edge) * 0.12),
        ],
    }
}

/// Smooth step from 0 at `a` to 1 at `b`.
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The centre and its hardware.
pub fn center(spec: &RimSpec) -> (MeshData, MeshData) {
    let place = layout(spec);
    // The plate runs a little into the metal of the barrel.
    let reach = spec.inside() + spec.metal() * 0.4;
    match spec.design {
        RimDesign::FiveSpoke => five_spoke(spec, &place, reach),
        RimDesign::DeepDish => deep_dish(spec, &place, reach),
        RimDesign::Mesh => mesh(spec, &place, reach),
        RimDesign::WagonSteel => wagon(spec, &place, reach),
        RimDesign::BeadLock => bead_lock(spec, &place, reach),
        RimDesign::TruckHub => truck(spec, &place, reach),
        RimDesign::RcStar => rc_star(spec, &place, reach),
    }
}

/// The opening between two spokes whose middles are `half` to each side, from radius `inner` to
/// `outer`. `spoke` is half the width of a spoke at a radius.
fn gap(half: f32, inner: f32, outer: f32, spoke: &dyn Fn(f32) -> f32) -> Vec<Vec2> {
    const STEPS: u32 = 7;
    let edge = |r: f32| (half - (spoke(r) / r).min(0.95).asin()).max(0.01);
    let at = |i: u32| inner + (outer - inner) * i as f32 / STEPS as f32;
    let mut out: Vec<Vec2> = (0..STEPS)
        .map(|i| Vec2::from_angle(-edge(at(i))) * at(i))
        .collect();
    let end = edge(outer);
    out.extend(arc(outer, -end, end, 8));
    out.extend(
        (0..STEPS)
            .rev()
            .map(|i| Vec2::from_angle(edge(at(i))) * at(i)),
    );
    let start = edge(inner);
    let bottom = arc(inner, start, -start, 3);
    out.extend(&bottom[1..3]);
    out
}

/// A hub cap: a low dome with a ring, standing on `x`.
fn cap(radius: f32, x: f32, height: f32) -> MeshData {
    Profile::new()
        .corner(0.0, x - height * 0.5)
        .corner(radius, x - height * 0.5)
        .to(radius, x + height * 0.35)
        .to(radius * 0.93, x + height * 0.55)
        .to(radius * 0.80, x + height * 0.58)
        .to(radius * 0.72, x + height * 0.45)
        .to(radius * 0.62, x + height * 0.62)
        .to(radius * 0.38, x + height * 0.90)
        .corner(0.0, x + height)
        .close()
        .revolve(24)
}

fn five_spoke(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const SPOKES: u32 = 5;
    let half = TAU / SPOKES as f32 * 0.5;
    let r = spec.inside();
    let spoke = |at: f32| r * (0.185 - 0.055 * ease(0.30 * r, 0.85 * r, at));
    let window = Window::new(&gap(half, 0.44 * r, 0.93 * r, &spoke), 0.055 * r);
    let cell = Cell {
        border: sector(0.10 * r, reach, half, 10, 12, 5),
        window: Some(window),
    };
    let front = |p: Vec2| {
        let at = p.length();
        let slope = ease(0.34 * r, 1.0 * r, at);
        let base = place.hub + (place.edge - place.hub) * slope;
        // A ridge along the middle of every spoke, fading out at the hub.
        let off = at * (half - p.to_angle().abs()).sin();
        let ridge = (1.0 - (off / spoke(at)).abs()).max(0.0);
        base + ridge * r * 0.055 * ease(0.32 * r, 0.50 * r, at)
    };
    let back = |p: Vec2| {
        let at = p.length();
        let thick = r * (0.22 - 0.08 * ease(0.3 * r, r, at));
        front(p).min(place.hub) - thick
    };
    let relief = Relief {
        front: &front,
        back: &back,
        bevel: 0.032 * r,
        bevel_steps: 2,
        rows: 2,
    };
    let face = plate(&[cell], SPOKES, &relief);
    let mut hardware = circle_of(&nut(r * 0.062), spec.nuts, r * 0.245, place.hub, 0.0);
    hardware.append(&cap(r * 0.135, place.hub, r * 0.13), Transform::IDENTITY);
    (face, hardware)
}

fn deep_dish(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const PAIRS: u32 = 6;
    let half = TAU / PAIRS as f32 * 0.5;
    let r = spec.inside();
    // Every spoke is split in two: a narrow slot inside a pair, a wide window between pairs.
    let split = half * 0.34;
    let spoke = |at: f32| r * (0.052 + 0.02 * ease(0.8 * r, 0.42 * r, at));
    let slot = Window::new(&gap(split, 0.52 * r, 0.92 * r, &spoke), 0.024 * r);
    let wide_half = half - split;
    let wide = Window::new(&gap(wide_half, 0.40 * r, 0.92 * r, &spoke), 0.045 * r);
    let turn = Vec2::from_angle(half);
    let turned = |points: &[Vec2]| points.iter().map(|p| turn.rotate(*p)).collect::<Vec<_>>();
    let inner = 0.29 * r;
    let cells = [
        Cell {
            border: sector(inner, reach, split, 8, 4, 2),
            window: Some(slot),
        },
        Cell {
            border: turned(&sector(inner, reach, wide_half, 8, 7, 4)),
            window: Some(wide.turned(turn)),
        },
    ];
    let front = |p: Vec2| {
        let at = p.length();
        let slope = ease(0.36 * r, 0.95 * r, at);
        place.hub + (place.edge - place.hub) * slope - r * 0.05 * (slope * (1.0 - slope)) * 4.0
    };
    let back = |p: Vec2| front(p) - r * 0.15;
    let relief = Relief {
        front: &front,
        back: &back,
        bevel: 0.022 * r,
        bevel_steps: 2,
        rows: 1,
    };
    let mut face = plate(&cells, PAIRS, &relief);
    // The hub is turned: a pad with a rounded edge that stands a little proud of the spokes.
    let top = place.hub + r * 0.022;
    let hub = Profile::new()
        .corner(0.0, place.seat)
        .corner(r * 0.335, place.seat)
        .corner(r * 0.335, place.hub - r * 0.012)
        .to(r * 0.325, place.hub + r * 0.008)
        .to(r * 0.300, top)
        .corner(0.0, top)
        .close()
        .revolve(36);
    face.append(&hub, Transform::IDENTITY);
    let mut hardware = circle_of(&nut(r * 0.050), spec.nuts, r * 0.215, top, 0.0);
    hardware.append(&cap(r * 0.12, top, r * 0.09), Transform::IDENTITY);
    // The ring of small bolts that holds the lip.
    let step = place.edge + (spec.twin + spec.bead - place.edge) * 0.34;
    let ring = spec.inside() + spec.metal() * 0.75;
    hardware.append(
        &circle_of(&bolt(r * 0.024), 30, ring, step, 0.5),
        Transform::IDENTITY,
    );
    (face, hardware)
}

fn mesh(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const CROSSES: u32 = 10;
    const SIDE: u32 = 6;
    let step = TAU / CROSSES as f32;
    let r = spec.inside();
    let (inner, outer) = (0.34 * r, reach);
    // Spokes run from every foot on the hub to the two neighbouring ends on the rim and cross on
    // the way. Between them are three kinds of openings.
    let on = |radius: f32, turns: f32| Vec2::from_angle(turns * step) * radius;
    let foot = |k: f32| on(inner, k);
    let end = |k: f32| on(outer, k);
    let cross = |k: f32| {
        // The spokes foot 0 -> end 1 and foot 1 -> end 0 meet half way between, on the bisector.
        let (a, b) = (on(inner, -0.5), on(outer, 0.5));
        let t = a.y / (a.y - b.y);
        on(1.0, k) * (a.x + (b.x - a.x) * t)
    };
    let half = 0.042 * r;
    let shrink = |corners: Vec<Vec2>, round: f32| {
        let window = crate::wheels::kit::inset(&corners, half);
        Some(Window::new(&window, round))
    };
    let mut cells = Vec::new();
    // Below a crossing, on the hub.
    let mut low: Vec<Vec2> = line(foot(-0.5), cross(0.0), SIDE).collect();
    low.extend(line(cross(0.0), foot(0.5), SIDE));
    low.extend(&arc(inner, 0.5 * step, -0.5 * step, 6)[..6]);
    cells.push(Cell {
        window: shrink(
            vec![cross(0.0), foot(0.5), foot(0.17), foot(-0.17), foot(-0.5)],
            0.012 * r,
        ),
        border: low,
    });
    // Above a crossing, on the rim.
    let mut high: Vec<Vec2> = line(cross(0.0), end(-0.5), SIDE).collect();
    high.extend(&arc(outer, -0.5 * step, 0.5 * step, 6)[..6]);
    high.extend(line(end(0.5), cross(0.0), SIDE));
    let inside_edge = |k: f32| on(outer - 0.05 * r, k);
    cells.push(Cell {
        window: shrink(
            vec![
                cross(0.0),
                inside_edge(-0.5),
                inside_edge(-0.17),
                inside_edge(0.17),
                inside_edge(0.5),
            ],
            0.016 * r,
        ),
        border: high,
    });
    // The long diamond between two crossings.
    let mut diamond = [foot(0.5), cross(0.0), end(0.5), cross(1.0)];
    let long = (0..4)
        .flat_map(|i| line(diamond[i], diamond[(i + 1) % 4], SIDE))
        .collect();
    diamond[0] *= 1.10;
    diamond[2] *= 0.955;
    cells.push(Cell {
        window: shrink(diamond.to_vec(), 0.02 * r),
        border: long,
    });
    let front = |p: Vec2| {
        let at = p.length();
        place.hub + (place.edge - place.hub) * ease(0.34 * r, r, at)
            - r * 0.10 * (PI * ((at - inner) / (outer - inner)).clamp(0.0, 1.0)).sin()
    };
    let back = |p: Vec2| front(p) - r * 0.11;
    let relief = Relief {
        front: &front,
        back: &back,
        bevel: 0.020 * r,
        bevel_steps: 2,
        rows: 1,
    };
    let mut face = plate(&cells, CROSSES, &relief);
    let hub = Profile::new()
        .corner(0.0, place.seat)
        .corner(inner * 1.10, place.seat)
        .corner(inner * 1.10, place.hub - r * 0.01)
        .to(inner * 1.02, place.hub + r * 0.03)
        .to(inner * 0.60, place.hub + r * 0.05)
        .to(inner * 0.52, place.hub - r * 0.02)
        .corner(0.0, place.hub - r * 0.02)
        .close()
        .revolve(40);
    face.append(&hub, Transform::IDENTITY);
    let mut hardware = circle_of(
        &nut(r * 0.045),
        spec.nuts,
        inner * 0.76,
        place.hub + r * 0.04,
        0.0,
    );
    hardware.append(
        &cap(inner * 0.40, place.hub - r * 0.01, r * 0.08),
        Transform::IDENTITY,
    );
    // Rivets where the spokes end on the barrel.
    hardware.append(
        &circle_of(
            &stud(r * 0.022, -0.02, r * 0.02, 8),
            CROSSES,
            r * 0.965,
            place.edge,
            0.5,
        ),
        Transform::IDENTITY,
    );
    (face, hardware)
}

fn wagon(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const SLOTS: u32 = 8;
    let half = PI / SLOTS as f32;
    let r = spec.inside();
    let (h, e) = (place.hub, place.edge);
    // A dome around the hub, a valley, a flat ridge that carries the slots, and the fall to the barrel.
    let line = [
        (0.10, h),
        (0.335, h),
        (0.365, h - r * 0.012),
        (0.405, h - r * 0.062),
        (0.445, h - r * 0.098),
        (0.485, h - r * 0.104),
        (0.525, h - r * 0.082),
        (0.575, h - r * 0.020),
        (0.610, h + r * 0.016),
        (0.645, h + r * 0.028),
        (0.855, e + r * 0.028),
        (0.890, e + r * 0.012),
        (0.925, e - r * 0.040),
        (0.955, e - r * 0.110),
        (0.975, e - r * 0.160),
    ]
    .map(|(at, x)| (at * r, x));
    let mut line = line.to_vec();
    line.push((reach, e - r * 0.170));
    let bridge = r * 0.105;
    let window = half_window(half, 0.825 * r, 0.675 * r, (bridge, bridge), 0.052 * r);
    let face = Pressed {
        line: &line,
        band: 9,
        thick: r * 0.055,
        count: SLOTS,
        window,
        bevel: r * 0.016,
    }
    .build();
    let mut hardware = circle_of(&nut(r * 0.055), spec.nuts, r * 0.29, place.hub, 0.5);
    // The small polished dome that hides the axle.
    let dome = Profile::new()
        .corner(0.0, place.hub - r * 0.05)
        .corner(r * 0.205, place.hub - r * 0.05)
        .to(r * 0.205, place.hub + r * 0.03)
        .to(r * 0.185, place.hub + r * 0.10)
        .to(r * 0.13, place.hub + r * 0.155)
        .to(r * 0.06, place.hub + r * 0.18)
        .corner(0.0, place.hub + r * 0.185)
        .close()
        .revolve(28);
    hardware.append(&dome, Transform::IDENTITY);
    (face, hardware)
}

fn bead_lock(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const WINDOWS: u32 = 6;
    let half = TAU / WINDOWS as f32 * 0.5;
    let r = spec.inside();
    let bridge = |at: f32| r * (0.13 + 0.03 * ease(0.8 * r, 0.5 * r, at));
    let window = Window::new(&gap(half, 0.54 * r, 0.88 * r, &bridge), 0.055 * r);
    let cell = Cell {
        border: sector(0.22 * r, reach, half, 8, 10, 4),
        window: Some(window),
    };
    let front = |p: Vec2| {
        let at = p.length() / r;
        place.hub + (place.edge - place.hub) * ease(0.42, 1.0, at)
    };
    let back = |p: Vec2| front(p) - r * 0.13;
    let relief = Relief {
        front: &front,
        back: &back,
        bevel: 0.03 * r,
        bevel_steps: 2,
        rows: 1,
    };
    let mut face = plate(&[cell], WINDOWS, &relief);
    // Planetary hub: a stepped drum with its own ring of bolts.
    let (x, h) = (place.hub, r * 0.30);
    let drum = Profile::new()
        .corner(0.0, x - r * 0.05)
        .corner(r * 0.27, x - r * 0.05)
        .to(r * 0.27, x + h * 0.62)
        .to(r * 0.255, x + h * 0.70)
        .corner(r * 0.21, x + h * 0.72)
        .to(r * 0.205, x + h * 0.95)
        .to(r * 0.185, x + h * 1.04)
        .corner(0.0, x + h * 1.04)
        .close()
        .revolve(36);
    face.append(&drum, Transform::IDENTITY);
    let mut hardware = circle_of(&nut(r * 0.048), spec.nuts, r * 0.335, x, 0.5);
    hardware.append(
        &circle_of(&bolt(r * 0.021), 10, r * 0.24, x + h * 0.70, 0.0),
        Transform::IDENTITY,
    );
    hardware.append(
        &hex(r * 0.075, x + h * 0.9, x + h * 1.25),
        Transform::IDENTITY,
    );
    // Bolts of the clamp ring.
    let (lip, t, seat) = (spec.lip(), spec.metal(), spec.radius);
    let bolts = if spec.radius > 0.5 { 24 } else { 16 };
    hardware.append(
        &circle_of(
            &bolt(seat * 0.030),
            bolts,
            seat * 1.003,
            lip + t * 0.60,
            0.0,
        ),
        Transform::IDENTITY,
    );
    (finish(&face, 32.0), hardware)
}

/// The ring that clamps the bead of the tyre on a crawler's rim.
pub fn clamp_ring(spec: &RimSpec) -> MeshData {
    let (lip, t, seat) = (spec.lip(), spec.metal(), spec.radius);
    Profile::new()
        .corner(seat * 0.925, lip - t * 0.9)
        .corner(seat * 1.080, lip - t * 0.9)
        .to(seat * 1.080, lip + t * 0.25)
        .to(seat * 1.060, lip + t * 0.60)
        .to(seat * 0.945, lip + t * 0.60)
        .to(seat * 0.925, lip + t * 0.25)
        .close()
        .revolve(60)
}

fn truck(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const HOLES: u32 = 10;
    let half = PI / HOLES as f32;
    let r = spec.inside();
    let height = |t: f32| place.hub + (place.edge - place.hub) * t;
    let line = [
        (0.20, 0.0),
        (0.590, 0.0),
        (0.625, 0.03),
        (0.665, 0.12),
        (0.695, 0.22),
        (0.880, 0.86),
        (0.905, 0.93),
        (0.935, 0.985),
        (0.970, 1.0),
    ]
    .map(|(at, t)| (at * r, height(t)));
    let mut line = line.to_vec();
    line.push((reach, height(1.0)));
    let face = Pressed {
        line: &line,
        band: 4,
        thick: r * 0.085,
        count: HOLES,
        window: half_circle(half, 0.7875 * r, 0.072 * r, 8),
        bevel: r * 0.018,
    }
    .build();
    let x = place.hub;
    let mut hardware = circle_of(&nut(r * 0.058), spec.nuts, r * 0.50, x, 0.0);
    // Oil cap: a flanged drum with bolts and a sight glass ring.
    let h = if spec.twin > 0.0 { r * 0.50 } else { r * 0.26 };
    let drum = Profile::new()
        .corner(0.0, x - r * 0.05)
        .corner(r * 0.36, x - r * 0.05)
        .to(r * 0.36, x + r * 0.03)
        .corner(r * 0.345, x + r * 0.045)
        .to(r * 0.265, x + r * 0.05)
        .to(r * 0.25, x + r * 0.08)
        .to(r * 0.235, x + h * 0.78)
        .to(r * 0.205, x + h * 0.94)
        .to(r * 0.12, x + h)
        .corner(0.0, x + h)
        .close()
        .revolve(36);
    hardware.append(&drum, Transform::IDENTITY);
    hardware.append(
        &circle_of(&bolt(r * 0.022), 8, r * 0.31, x + r * 0.047, 0.0),
        Transform::IDENTITY,
    );
    (face, hardware)
}

fn rc_star(spec: &RimSpec, place: &Layout, reach: f32) -> (MeshData, MeshData) {
    const POINTS: u32 = 6;
    let half = TAU / POINTS as f32 * 0.5;
    let r = spec.inside();
    let spoke = |at: f32| r * (0.10 + 0.10 * ease(0.55 * r, 0.95 * r, at));
    let window = Window::new(&gap(half, 0.36 * r, 0.90 * r, &spoke), 0.05 * r);
    let cell = Cell {
        border: sector(0.14 * r, reach, half, 9, 10, 4),
        window: Some(window),
    };
    let front = |p: Vec2| {
        let at = p.length() / r;
        let off = p.length() * (half - p.to_angle().abs()).sin();
        // A shallow trough along every spoke, as if a fingertip had been drawn through it.
        let trough = (1.0 - (off / (spoke(p.length()) * 0.75)).powi(2)).max(0.0);
        place.hub + (place.edge - place.hub) * ease(0.25, 1.0, at)
            - trough * r * 0.03 * ease(0.36, 0.55, at)
    };
    let back = |p: Vec2| front(p) - r * 0.12;
    let relief = Relief {
        front: &front,
        back: &back,
        bevel: 0.035 * r,
        bevel_steps: 2,
        rows: 2,
    };
    let face = plate(&[cell], POINTS, &relief);
    // One big flanged nut holds the whole wheel.
    let x = place.hub;
    let mut hardware = hex(r * 0.175, x - r * 0.05, x + r * 0.24);
    let flange = Profile::new()
        .corner(0.0, x - r * 0.05)
        .corner(r * 0.225, x - r * 0.05)
        .to(r * 0.225, x + r * 0.03)
        .to(r * 0.205, x + r * 0.055)
        .corner(0.0, x + r * 0.055)
        .close()
        .revolve(24);
    hardware.append(&flange, Transform::IDENTITY);
    hardware.append(
        &stud(r * 0.085, x + r * 0.1, x + r * 0.33, 12),
        Transform::IDENTITY,
    );
    (face, hardware)
}
