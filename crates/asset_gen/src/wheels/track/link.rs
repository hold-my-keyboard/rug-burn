//! One link of a belt.
//!
//! Measured from the pin line: `x` across the belt, `y` towards the wheels, `z` the way the belt moves,
//! so the next link hangs on the pin at `z = +pitch / 2`. The ground is at `y = -pin`, the wheels run on
//! `y = thick - pin`.
//!
//! Four levels of detail are drawn by hand. A simplifier would treat every link differently, and the
//! belt would shimmer when its eight shapes take turns.

use crate::mesh::MeshData;
use crate::wheels::kit::{Profile, chamfer_box, extrude, finish, rounded_rect_outline, slab};
use crate::wheels::rim::hex;
use crate::wheels::section::clip_corners;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// The kind of track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// Cast links with single pins and slanted rubber blocks: the toy tank.
    Cast,
    /// Double tubes joined by connectors, two rubber pads on each: the big one.
    Twin,
    /// Rubber blocks with tall lugs on steel rods: track pods.
    Band,
}

/// The measures of a belt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeltSpec {
    pub kind: LinkKind,
    pub half_width: f32,
    /// Wanted length of a link. The real one is a little different, so that a whole number fits.
    pub pitch: f32,
    pub thick: f32,
    /// Height of the pins over the ground face.
    pub pin: f32,
    /// Height of the guide horns over the running face.
    pub horn: f32,
}

/// The connectors of a twin link: half their height as a share of the thickness of the belt, and half
/// their length as a share of the pitch.
const CONNECTOR: Vec2 = Vec2::new(0.30, 0.33);
/// From the pins to the outer face of the rubber band of a pod, as a share of the thickness.
pub const BAND_SKIN: f32 = 0.22;

impl BeltSpec {
    /// How much longer than high the things are that the teeth of the sprocket grip, half of it. Pins
    /// are round, connectors are not.
    pub fn grip(&self, pitch: f32) -> f32 {
        match self.kind {
            LinkKind::Twin => (pitch * CONNECTOR.y - self.thick * CONNECTOR.x).max(0.0),
            LinkKind::Cast | LinkKind::Band => 0.0,
        }
    }
}

/// The two materials of a link: what sits between two pins, and what sits on a pin.
#[derive(Default)]
pub struct LinkMeshes {
    pub steel: MeshData,
    pub rubber: MeshData,
    /// Steel on the pin at the front end of the link, turned half way between both links.
    pub joint: MeshData,
}

pub fn link(spec: &BeltSpec, pitch: f32, level: usize) -> LinkMeshes {
    match spec.kind {
        LinkKind::Cast => cast(spec, pitch, level),
        LinkKind::Twin => twin(spec, pitch, level),
        LinkKind::Band => band(spec, pitch, level),
    }
}

/// Width of the shoe of a cast link, as a share of the belt. Outside of it run the teeth of the
/// sprocket, which push the ends of the pins.
const CAST_SHOE: f32 = 0.87;

/// Collects boxes and slabs.
#[derive(Default)]
struct Parts(MeshData);

impl Parts {
    /// A box from corner to corner, with cut edges on the finest level.
    fn block(&mut self, lo: Vec3, hi: Vec3, chamfer: f32, level: usize) {
        let half = (hi - lo) * 0.5;
        let cut = if level == 0 { chamfer } else { 0.0 };
        self.add(&solid(half, cut), (lo + hi) * 0.5);
    }

    /// The same twice, on both sides of the middle. `lo.x` and `hi.x` are positive.
    fn pair(&mut self, lo: Vec3, hi: Vec3, chamfer: f32, level: usize) {
        self.block(lo, hi, chamfer, level);
        let (l, h) = (Vec3::new(-hi.x, lo.y, lo.z), Vec3::new(-lo.x, hi.y, hi.z));
        self.block(l, h, chamfer, level);
    }

    fn add(&mut self, mesh: &MeshData, at: Vec3) {
        self.0.append(mesh, Transform::from_translation(at));
    }

    /// A guide horn: a block that gets thinner towards its tip.
    fn horn(&mut self, foot: Vec3, tip: Vec2, height: f32, center: Vec3, level: usize) {
        let half = Vec3::new(foot.x, (height + foot.y) * 0.5, foot.z);
        let mut mesh = solid(half, if level == 0 { foot.x * 0.35 } else { 0.0 });
        for p in &mut mesh.positions {
            let t = (p.y / half.y * 0.5 + 0.5).clamp(0.0, 1.0);
            p.x *= 1.0 + (tip.x / foot.x - 1.0) * t;
            p.z *= 1.0 + (tip.y / foot.z - 1.0) * t;
            p.y += half.y - foot.y;
        }
        self.add(&mesh, center);
    }

    /// An outline drawn in `x` and `z`, standing on the ground face down from `y0` to `y1`.
    fn pad(&mut self, outline: &[Vec2], y0: f32, y1: f32, bevel: f32) {
        let mesh = extrude(outline, -y0, -y1, bevel, 1);
        let turn = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
        self.0.append(&mesh, turn);
    }

    /// An outline drawn in `y` and `z`, from `x0` to `x1`.
    fn slab(&mut self, outline: &[Vec2], x0: f32, x1: f32, bevel: f32) {
        self.0
            .append(&slab(outline, x0, x1, bevel, 1), Transform::IDENTITY);
    }

    fn done(self) -> MeshData {
        finish(&self.0, 30.0)
    }
}

/// A box, with cut edges if there is something to cut.
fn solid(half: Vec3, chamfer: f32) -> MeshData {
    if chamfer > 1e-4 {
        return chamfer_box(half, chamfer);
    }
    let h = half;
    let outline = [
        Vec2::new(-h.x, -h.y),
        Vec2::new(h.x, -h.y),
        Vec2::new(h.x, h.y),
        Vec2::new(-h.x, h.y),
    ];
    extrude(&outline, -h.z, h.z, 0.0, 0)
}

/// The head of a bolt along `X`. A belt has a thousand of them, so nothing about it is rounded.
fn head(radius: f32, from: f32, to: f32) -> MeshData {
    let prism = Profile::new()
        .corner(0.0, from)
        .corner(radius, from)
        .corner(radius, to)
        .corner(0.0, to)
        .close()
        .revolve(6);
    finish(&prism, 20.0)
}

/// The end of a bar around a pin at `(0, z)`, with the web that ties it to the link at `root`.
fn eye(z: f32, radius: f32, root: f32, web: f32, steps: u32) -> Vec<Vec2> {
    let out = z.signum();
    let mut outline: Vec<Vec2> = (0..=steps)
        .map(|k| {
            let turn = PI * k as f32 / steps as f32;
            Vec2::new(radius * turn.cos(), z + out * radius * turn.sin())
        })
        .collect();
    outline.push(Vec2::new(-web, root));
    outline.push(Vec2::new(web, root));
    if out < 0.0 {
        outline.reverse();
    }
    outline
}

/// A bar across half the belt that leans forward towards the middle.
fn slanted(x0: f32, x1: f32, half: f32, lean: f32, shift: f32) -> [Vec2; 4] {
    [
        Vec2::new(x0, shift + lean - half),
        Vec2::new(x1, shift - half),
        Vec2::new(x1, shift + half),
        Vec2::new(x0, shift + lean + half),
    ]
}

/// The outline on the other half of the belt.
fn mirrored(outline: &[Vec2]) -> Vec<Vec2> {
    outline.iter().rev().map(|p| Vec2::new(-p.x, p.y)).collect()
}

fn cast(spec: &BeltSpec, pitch: f32, level: usize) -> LinkMeshes {
    let w = spec.half_width;
    let (ground, run) = (-spec.pin, spec.thick - spec.pin);
    let half = pitch * 0.5;
    let shoe = half - pitch * 0.15;
    let radius = spec.thick * 0.29;
    let mut steel = Parts::default();
    let mut joint = Parts::default();
    let mut rubber = Parts::default();
    let pad_top = ground + spec.thick * 0.42;

    if level == 3 {
        steel.block(
            Vec3::new(-w * CAST_SHOE, ground * 0.55, -half),
            Vec3::new(w * CAST_SHOE, run, half),
            0.0,
            3,
        );
        rubber.block(
            Vec3::new(-w * 0.84, ground, -half * 0.7),
            Vec3::new(w * 0.84, ground * 0.5, half * 0.7),
            0.0,
            3,
        );
        return LinkMeshes {
            steel: steel.done(),
            rubber: rubber.done(),
            joint: MeshData::default(),
        };
    }

    // The shoe: a web right across, two running plates and the foot of the horn.
    let web = spec.thick * 0.16;
    steel.block(
        Vec3::new(-w * 0.85, -web, -shoe),
        Vec3::new(w * 0.85, web, shoe),
        0.0,
        1,
    );
    let edge = w * CAST_SHOE;
    let plate = Vec3::new(w * 0.36, -spec.thick * 0.24, -shoe * 1.02);
    steel.pair(plate, Vec3::new(edge, run, shoe * 1.02), 0.012, level);
    steel.horn(
        Vec3::new(w * 0.15, spec.thick * 0.2, shoe * 0.92),
        Vec2::new(w * 0.055, shoe * 0.42),
        run + spec.horn,
        Vec3::ZERO,
        level,
    );
    if level < 2 {
        // Hinge eyes: three in front, two behind, fitting between those of the next link.
        let steps = if level == 0 { 5 } else { 2 };
        let front = eye(half, radius, shoe * 0.8, web, steps);
        let rear = eye(-half, radius, -shoe * 0.8, web, steps);
        for (outline, spans) in [
            (
                &front,
                [(-0.86, -0.58), (-0.19, 0.19), (0.58, 0.86)].as_slice(),
            ),
            (&rear, [(-0.55, -0.22), (0.22, 0.55)].as_slice()),
        ] {
            for &(from, to) in spans {
                steel.slab(outline, w * from, w * to, 0.0);
            }
        }
    }
    if level == 0 {
        for side in [1.0, -1.0] {
            let head = hex(radius * 0.82, -0.02, w * 0.14);
            let turn = Transform::from_xyz(side * w * 0.86, 0.0, half)
                .with_rotation(Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI }));
            joint.0.append(&head, turn);
        }
    }

    // Slanted rubber, cut by a slit on the finest level.
    let lean = pitch * 0.20;
    let deep = pitch * 0.385;
    let bevel = spec.thick * 0.11;
    let whole = slanted(w * 0.04, edge * 0.985, deep, lean, -lean * 0.5);
    let bars: Vec<Vec<Vec2>> = match level {
        0 => {
            let slit = pitch * 0.022;
            let half = (deep - slit) * 0.5;
            [-1.0f32, 1.0]
                .map(|s| {
                    let shift = -lean * 0.5 + s * (half + slit);
                    clip_corners(
                        &slanted(whole[0].x, whole[1].x, half, lean, shift),
                        bevel * 0.8,
                    )
                })
                .to_vec()
        }
        _ => vec![whole.to_vec()],
    };
    for bar in &bars {
        let bevel = if level < 2 { bevel } else { 0.0 };
        rubber.pad(bar, pad_top, ground, bevel);
        rubber.pad(&mirrored(bar), pad_top, ground, bevel);
    }
    LinkMeshes {
        steel: steel.done(),
        rubber: rubber.done(),
        joint: joint.done(),
    }
}

fn twin(spec: &BeltSpec, pitch: f32, level: usize) -> LinkMeshes {
    let w = spec.half_width;
    let (ground, run) = (-spec.pin, spec.thick - spec.pin);
    let half = pitch * 0.5;
    let shoe = half * 0.80;
    let shoe_w = w * 0.845;
    let mut steel = Parts::default();
    let mut joint = Parts::default();
    let mut rubber = Parts::default();
    let low = -spec.thick * 0.26;

    if level == 3 {
        steel.block(Vec3::new(-w, low, -half), Vec3::new(w, run, half), 0.0, 3);
        rubber.block(
            Vec3::new(-shoe_w, ground, -half * 0.66),
            Vec3::new(shoe_w, low * 0.5, half * 0.66),
            0.0,
            3,
        );
        return LinkMeshes {
            steel: steel.done(),
            rubber: rubber.done(),
            joint: MeshData::default(),
        };
    }

    // Two tubes side by side make a flat, round-edged body.
    if level == 0 {
        let deep = (run - low) * 0.5;
        let tubes: Vec<Vec2> = rounded_rect_outline(Vec2::new(deep, shoe), deep * 0.85, 2)
            .iter()
            .map(|p| *p + Vec2::X * (run + low) * 0.5)
            .collect();
        steel.slab(&tubes, -shoe_w, shoe_w, 0.012);
        // A shallow rib along the middle, between the pads.
        steel.block(
            Vec3::new(-w * 0.055, ground * 0.66, -shoe * 0.72),
            Vec3::new(w * 0.055, 0.0, shoe * 0.72),
            0.0,
            0,
        );
    } else {
        steel.block(
            Vec3::new(-shoe_w, low, -shoe),
            Vec3::new(shoe_w, run, shoe),
            0.0,
            level,
        );
    }

    // On the pins: connectors at both ends and the guide horn in the middle.
    let (tall, reach) = (spec.thick * CONNECTOR.x, pitch * CONNECTOR.y);
    if level == 0 {
        // Nearly half round, with enough of a flat end for the bevel.
        let round = (tall * 0.95).min(tall - 0.02);
        let link: Vec<Vec2> = rounded_rect_outline(Vec2::new(tall, reach), round, 2)
            .iter()
            .map(|p| *p + Vec2::Y * half)
            .collect();
        for side in [1.0f32, -1.0] {
            let (a, b) = (side * w * 0.862, side * (w - 0.015));
            joint.slab(&link, a.min(b), a.max(b), 0.012);
            // The ends of both pins, and the wedge bolt between them.
            for (z, size) in [(-0.6, 0.42), (0.6, 0.42), (0.0, 0.30)] {
                let head = head(tall * size, -0.015, 0.016);
                let turn = Transform::from_xyz(side * (w - 0.015), 0.0, half + z * reach)
                    .with_rotation(Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI }));
                joint.0.append(&head, turn);
            }
        }
    } else if level == 1 {
        joint.pair(
            Vec3::new(w * 0.862, -tall, half - reach),
            Vec3::new(w, tall, half + reach),
            0.0,
            1,
        );
    }
    joint.horn(
        Vec3::new(w * 0.10, spec.thick * 0.22, reach * 0.95),
        Vec2::new(w * 0.04, reach * 0.42),
        run + spec.horn,
        Vec3::Z * half,
        level,
    );

    // Two pads with cut corners.
    let pad = |cut: f32| {
        let (x0, x1, z) = (w * 0.085, w * 0.80, shoe * 0.90);
        let outline = [
            Vec2::new(x0, -z),
            Vec2::new(x1, -z),
            Vec2::new(x1, z),
            Vec2::new(x0, z),
        ];
        if cut > 0.0 {
            clip_corners(&outline, cut)
        } else {
            outline.to_vec()
        }
    };
    let (outline, bevel) = match level {
        0 => (pad(pitch * 0.12), spec.thick * 0.12),
        1 => (pad(0.0), spec.thick * 0.12),
        _ => (pad(0.0), 0.0),
    };
    rubber.pad(&outline, low * 0.6, ground, bevel);
    rubber.pad(&mirrored(&outline), low * 0.6, ground, bevel);
    LinkMeshes {
        steel: steel.done(),
        rubber: rubber.done(),
        joint: joint.done(),
    }
}

fn band(spec: &BeltSpec, pitch: f32, level: usize) -> LinkMeshes {
    let w = spec.half_width;
    let (ground, run) = (-spec.pin, spec.thick - spec.pin);
    let half = pitch * 0.5;
    let mut steel = Parts::default();
    let mut joint = Parts::default();
    let mut rubber = Parts::default();
    // The band itself is thin; most of the height are the lugs.
    let body = run.min(spec.thick * BAND_SKIN);
    let gap = if level < 2 { pitch * 0.035 } else { 0.0 };
    rubber.block(
        Vec3::new(-w, -body, -half + gap),
        Vec3::new(w, run, half - gap),
        body * 0.35,
        level,
    );
    if level == 3 {
        rubber.block(
            Vec3::new(-w * 0.94, ground, -half * 0.45),
            Vec3::new(w * 0.94, 0.0, half * 0.45),
            0.0,
            3,
        );
        steel.block(
            Vec3::new(-w * 0.10, 0.0, -half * 0.5),
            Vec3::new(w * 0.10, run + spec.horn * 0.7, half * 0.5),
            0.0,
            3,
        );
        return LinkMeshes {
            steel: steel.done(),
            rubber: rubber.done(),
            joint: MeshData::default(),
        };
    }

    // Tall slanted lugs, the left ones half a link behind the right ones.
    let lean = pitch * 0.16;
    let bevel = if level < 2 { pitch * 0.07 } else { 0.0 };
    let lug = |shift: f32| {
        let outline = slanted(w * 0.03, w * 0.97, pitch * 0.19, lean, shift - lean * 0.5);
        if level == 0 {
            clip_corners(&outline, pitch * 0.06)
        } else {
            outline.to_vec()
        }
    };
    rubber.pad(&lug(pitch * 0.23), 0.0, ground, bevel);
    rubber.pad(&mirrored(&lug(-pitch * 0.23)), 0.0, ground, bevel);

    // A rod in every joint, clamped at both ends, and a horn on the inside.
    if level == 0 {
        let rod = body * 0.95;
        let bar: Vec<Vec2> = (0..8)
            .map(|k| Vec2::from_angle(k as f32 / 8.0 * PI * 2.0) * rod + Vec2::Y * half)
            .collect();
        joint.slab(&bar, -w * 1.02, w * 1.02, 0.0);
        for side in [1.0, -1.0] {
            joint.block(
                Vec3::new(side * w * 0.98 - w * 0.05, -body * 1.5, half - pitch * 0.17),
                Vec3::new(side * w * 0.98 + w * 0.05, run * 1.15, half + pitch * 0.17),
                0.008,
                0,
            );
        }
    }
    steel.horn(
        Vec3::new(w * 0.13, spec.thick * 0.2, pitch * 0.30),
        Vec2::new(w * 0.05, pitch * 0.14),
        run + spec.horn,
        Vec3::ZERO,
        level,
    );
    LinkMeshes {
        steel: steel.done(),
        rubber: rubber.done(),
        joint: joint.done(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::kit::{open_edges, signed_volume};

    #[test]
    fn links_are_closed_at_every_level_and_get_simpler() {
        for kind in [LinkKind::Cast, LinkKind::Twin, LinkKind::Band] {
            let spec = BeltSpec {
                kind,
                half_width: 0.4,
                pitch: 0.28,
                thick: 0.15,
                pin: 0.085,
                horn: 0.12,
            };
            let mut before = usize::MAX / 8;
            for level in 0..4 {
                let made = link(&spec, spec.pitch, level);
                let mut count = 0;
                for (name, mesh) in [
                    ("steel", &made.steel),
                    ("rubber", &made.rubber),
                    ("joint", &made.joint),
                ] {
                    assert_eq!(open_edges(mesh), 0, "{kind:?} {name} {level} leaks");
                    assert!(signed_volume(mesh) >= 0.0, "{kind:?} {name} {level}");
                    count += mesh.triangle_count();
                }
                assert!(
                    count * 5 < before * 4,
                    "{kind:?} {level}: {count} of {before}"
                );
                before = count;
                let lowest = made.rubber.bounds().map_or(0.0, |(lo, _)| lo.y);
                assert!(
                    (lowest + spec.pin).abs() < 1e-3,
                    "{kind:?} {level}: {lowest}"
                );
            }
        }
    }
}
