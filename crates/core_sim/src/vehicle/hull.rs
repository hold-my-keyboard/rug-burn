//! The solid body of a vehicle: collision shape and weight distribution.

use super::handling::Handling;
use super::trample::CrashBox;
use crate::layers::crash_box_layers;
use crate::shells::{DriveKind, HullBox, ShellSpec};
use avian3d::prelude::*;
use bevy::prelude::*;

/// Corners are cut off by this share of the thinnest side, so cars glance off things.
const BEVEL: f32 = 0.35;
/// The bumpers that stand in for the wheels: length and height as shares of the tyre radius. Their
/// underside is at the height of the wheel centre, so everything the wheels can roll over passes
/// below them.
const BUMPER: [f32; 2] = [0.94, 0.72];
/// Bodies slide along walls and over edges; the grip is in the tyres.
const FRICTION: f32 = 0.08;
const BOUNCE: f32 = 0.0;
/// Cars run into each other like a ton and a half of steel: they push, they do not bounce.
const CRASH_BOUNCE: f32 = 0.05;
/// Nothing in the room makes a toy car faster than this, units/s and rad/s. A safety net against
/// glitches in the physics, not a tuning value.
const MAX_SPEED: f32 = 160.0;
const MAX_SPIN: f32 = 10.0;

/// A box with cut corners. Its lower front and rear edges are cut by `chin` (height, length), which
/// lets a car slide up a ramp or a kerb instead of digging its nose in.
fn bevelled_box(shape: &HullBox) -> Option<Collider> {
    let half = shape.half;
    let bevel = half.min_element() * BEVEL;
    let rise = shape.chin.x.max(bevel).min(2.0 * half.y - bevel);
    let run = shape.chin.y.max(bevel).min(half.z * 0.9);
    let mut points = Vec::with_capacity(24);
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            let mut add = |px: f32, py: f32, pz: f32| points.push(Vec3::new(px * x, py, pz * z));
            add(half.x - bevel, -half.y, half.z - run);
            for y in [rise - half.y, half.y - bevel] {
                add(half.x, y, half.z - bevel);
                add(half.x - bevel, y, half.z);
            }
            add(half.x - bevel, half.y, half.z - bevel);
        }
    }
    Collider::convex_hull(&points)
}

/// The collision shape of a shell, see [`hull_shapes`].
pub fn hull_collider(spec: &ShellSpec) -> Collider {
    Collider::compound(hull_shapes(spec))
}

/// The convex parts of a shell's collision shape: its hull boxes, and a bumper per axle in place of
/// the wheels that keeps walls and other cars out of them. The ground under the wheels is not its
/// business. Compound shapes cannot be nested, so whoever needs more than the hull adds to these.
pub fn hull_shapes(spec: &ShellSpec) -> Vec<(Vec3, Quat, Collider)> {
    let mut boxes: Vec<HullBox> = spec.hull.to_vec();
    if matches!(spec.drive, DriveKind::Wheeled | DriveKind::Mecanum) {
        for wheel in spec.wheels.iter().filter(|w| w.pos.x > 0.0) {
            let [length, height] = BUMPER.map(|share| share * wheel.radius);
            boxes.push(HullBox {
                center: Vec3::new(0.0, wheel.pos.y + height / 2.0, wheel.pos.z),
                half: Vec3::new(wheel.pos.x + wheel.width / 2.0, height / 2.0, length),
                chin: Vec2::new(height * 0.5, length * 0.35),
            });
        }
    }
    boxes
        .iter()
        .filter_map(|b| Some((b.center, Quat::IDENTITY, bevelled_box(b)?)))
        .collect()
}

/// Underside of the crash box above the ground at rest.
pub const CRASH_BOX_LOW: f32 = 0.35;

/// The shape that meets other vehicles. Its faces stand upright and reach almost to the ground, so
/// that cars run into each other instead of driving up each other's noses.
pub fn crash_box_collider(spec: &ShellSpec) -> Collider {
    let top = |b: &HullBox| b.center.y + b.half.y;
    let deck = spec.hull.iter().map(top).fold(f32::MAX, f32::min);
    let half = spec.size / 2.0;
    let slab = HullBox {
        center: Vec3::new(0.0, (deck + CRASH_BOX_LOW) / 2.0, 0.0),
        half: Vec3::new(half.x * 0.98, (deck - CRASH_BOX_LOW) / 2.0, half.z * 0.98),
        chin: Vec2::ZERO,
    };
    let upper = spec.hull.iter().filter(|b| top(b) > deck + 0.05);
    let shapes = std::iter::once(&slab)
        .chain(upper)
        .filter_map(|b| {
            let upright = HullBox {
                chin: Vec2::ZERO,
                ..*b
            };
            Some((b.center, Quat::IDENTITY, bevelled_box(&upright)?))
        })
        .collect();
    Collider::compound(shapes)
}

/// Height of a car that has been pressed flat, as a share of its size.
const FLAT_HEIGHT: f32 = 0.28;

/// What is left of the crash box of a car that was pressed flat. Only wheels feel it.
pub fn flat_box_collider(spec: &ShellSpec) -> Collider {
    let height = spec.size.y * FLAT_HEIGHT;
    Collider::compound(vec![(
        Vec3::Y * height / 2.0,
        Quat::IDENTITY,
        Collider::cuboid(spec.size.x * 0.9, height, spec.size.z * 0.9),
    )])
}

/// The child entity of a vehicle that carries its crash box.
pub fn crash_box(spec: &ShellSpec) -> impl Bundle {
    (
        Name::new("Crash box"),
        CrashBox::default(),
        crash_box_collider(spec),
        crash_box_layers(),
        Friction::new(FRICTION).with_combine_rule(CoefficientCombine::Min),
        Restitution::new(CRASH_BOUNCE).with_combine_rule(CoefficientCombine::Min),
        Transform::default(),
    )
}

/// Resistance to turning around the body's own axes.
pub fn inertia(spec: &ShellSpec, mass: f32) -> Vec3 {
    let s = spec.size * spec.size;
    let swing = Handling::of(spec.class).swing;
    Vec3::new(s.y + s.z, (s.x + s.z) * swing, s.x + s.y) * (mass / 12.0)
}

/// The rigid body of a shell with this much weight.
pub fn body(spec: &ShellSpec, mass: f32) -> impl Bundle {
    (
        RigidBody::Dynamic,
        hull_collider(spec),
        Mass(mass),
        AngularInertia {
            principal: inertia(spec, mass),
            local_frame: Quat::IDENTITY,
        },
        CenterOfMass(spec.center_of_mass),
        (NoAutoMass, NoAutoAngularInertia, NoAutoCenterOfMass),
        Friction::new(FRICTION).with_combine_rule(CoefficientCombine::Min),
        Restitution::new(BOUNCE).with_combine_rule(CoefficientCombine::Min),
        MaxLinearSpeed(MAX_SPEED),
        MaxAngularSpeed(MAX_SPIN),
        // Two cars that race towards each other must not pass through each other.
        SweptCcd::default().with_filter(CcdFilter::ALL),
        SleepingDisabled,
        CollisionEventsEnabled,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    #[test]
    fn every_hull_builds_and_fits_the_size_box() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            for b in spec.hull {
                assert!(bevelled_box(b).is_some(), "{}", spec.name);
            }
            let aabb = hull_collider(spec).aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
            let half = spec.size / 2.0;
            assert!(
                aabb.max.x <= half.x + 0.05 && aabb.max.z <= half.z + 0.05,
                "{}",
                spec.name
            );
            assert!(
                aabb.min.y > 0.2,
                "{} drags on the ground: {}",
                spec.name,
                aabb.min.y
            );
        }
    }

    #[test]
    fn crash_boxes_of_all_shells_meet_at_the_same_height() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let aabb = crash_box_collider(spec).aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
            assert!((aabb.min.y - CRASH_BOX_LOW).abs() < 0.01, "{}", spec.name);
            assert!(aabb.max.y > 1.3, "{}: {}", spec.name, aabb.max.y);
            assert!(aabb.max.z > spec.size.z * 0.45, "{}", spec.name);
        }
    }

    #[test]
    fn long_bodies_are_harder_to_swing_around() {
        let of = |shell: Shell| inertia(shell.spec(), 100.0);
        assert!(of(Shell::Longhaul).y > of(Shell::Dustmite).y * 3.0);
        assert!(
            Shell::ALL
                .into_iter()
                .all(|s| of(s).cmpgt(Vec3::ZERO).all())
        );
    }
}
