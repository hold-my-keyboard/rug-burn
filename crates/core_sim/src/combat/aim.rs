//! Pure aiming helpers for bots, crosshairs and tests: how far a weapon reaches, how long a shot
//! flies, where to point at something that moves. No components, no world access.
//!
//! Most main weapons hit what the turret points at: the cannon works out its own arc to the point
//! under the crosshair. A driver only has to lead the target, and to aim a saw blade a little higher
//! because it falls on the way, see [`aim_point`].

use super::tuning::*;
use crate::loadout::{PrimaryWeapon, SecondaryWeapon};
use crate::shells::{Shell, VehicleClass};
use crate::vehicle::Turret;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;

/// Position of the turret's pivot and of the muzzle, and the direction of the barrel, in the world.
pub fn barrel(shell: Shell, turret: &Turret, position: Vec3, rotation: Quat) -> Barrel {
    let spec = shell.spec();
    let pivot =
        position + rotation * (spec.primary_mount + Vec3::Y * GUN_HEIGHT * spec.mount_scale);
    let direction = rotation * turret.local_rotation() * Vec3::NEG_Z;
    Barrel {
        pivot,
        muzzle: pivot + direction * GUN_LENGTH * spec.mount_scale,
        direction,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrel {
    pub pivot: Vec3,
    pub muzzle: Vec3,
    /// Unit length.
    pub direction: Vec3,
}

/// Where a tactical item works, seen from the car that uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// At whoever the driver looks at, once the lock is complete.
    Locked,
    /// In front of the nose.
    Ahead,
    /// All around the car.
    Around,
    /// Left behind at the rear: good against somebody who follows.
    Behind,
}

/// Where a tactical item works.
pub fn reach(item: SecondaryWeapon) -> Reach {
    match item {
        SecondaryWeapon::HomingMissiles => Reach::Locked,
        SecondaryWeapon::RamPlow => Reach::Ahead,
        SecondaryWeapon::EmpShock => Reach::Around,
        SecondaryWeapon::CapMines
        | SecondaryWeapon::GlueDispenser
        | SecondaryWeapon::OilDispenser
        | SecondaryWeapon::SentryTrailer => Reach::Behind,
    }
}

/// Seconds a shot needs to a target that keeps going the way it goes. Weapons that hit at once need
/// none, and a target out of reach has no answer.
pub fn flight_time(
    weapon: PrimaryWeapon,
    shell: Shell,
    charge: f32,
    muzzle: Vec3,
    target: Vec3,
    velocity: Vec3,
) -> Option<f32> {
    let Some(speed) = muzzle_speed(weapon, shell, charge) else {
        return (muzzle.distance(target) <= weapon.spec().range).then_some(0.0);
    };
    if weapon == PrimaryWeapon::Mortar {
        let (point, _) = lead_throw(muzzle, speed, SHELL_GRAVITY, target, velocity)?;
        return solve_throw(muzzle, point, speed, SHELL_GRAVITY).map(|t| t.flat.1);
    }
    let (point, _) = lead_throw(muzzle, speed, SAW_GRAVITY, target, velocity)?;
    solve_throw(muzzle, point, speed, SAW_GRAVITY)
        .map(|throw| throw.flat.1)
        .filter(|time| *time <= SAW_LIFE)
}

/// How fast a shot leaves the muzzle, or `None` for weapons that hit at once. `charge` counts for saw blades
/// only, 0..1.
pub fn muzzle_speed(weapon: PrimaryWeapon, shell: Shell, charge: f32) -> Option<f32> {
    match weapon {
        PrimaryWeapon::Mortar => Some(match shell.class() {
            VehicleClass::Tank => CANNON_SPEED_TANK,
            VehicleClass::Crawler | VehicleClass::BigRig | VehicleClass::Loader => {
                CANNON_SPEED_MIDDLE
            }
            VehicleClass::Buggy | VehicleClass::Muscle => CANNON_SPEED_LIGHT,
        }),
        PrimaryWeapon::SawLauncher => {
            let [tap, full] = SAW_SPEED;
            Some(tap + (full - tap) * charge.clamp(0.0, 1.0))
        }
        _ => None,
    }
}

/// How far a saw has to be charged for a target at this distance: close by a tap does, across the room it
/// takes all of it.
pub fn charge_for(distance: f32) -> f32 {
    ((distance - 70.0) / 180.0).clamp(0.0, 1.0)
}

/// How far a weapon reaches on this shell. A lobbed shell only goes as far as the turret can lift.
pub fn effective_range(weapon: PrimaryWeapon, shell: Shell) -> f32 {
    let reach = weapon.spec().range;
    match (weapon, muzzle_speed(weapon, shell, 1.0)) {
        (PrimaryWeapon::Mortar, Some(speed)) => {
            let lift = shell.spec().turret_limits[2].to_radians().min(FRAC_PI_4);
            reach.min(speed * speed * (2.0 * lift).sin() / SHELL_GRAVITY)
        }
        _ => reach,
    }
}

/// The distance at which a weapon does most of its work: close enough to hit, no closer than
/// needed. Drivers circle at this distance.
pub fn best_distance(weapon: PrimaryWeapon) -> f32 {
    match weapon {
        PrimaryWeapon::NailGatling => 48.0,
        PrimaryWeapon::Mortar => 70.0,
        PrimaryWeapon::RailZapper => 110.0,
        PrimaryWeapon::Torch => 14.0,
        PrimaryWeapon::SawLauncher => 60.0,
    }
}

/// Share of the full damage left at a distance.
pub fn damage_at(weapon: PrimaryWeapon, distance: f32) -> f32 {
    let spec = weapon.spec();
    if distance <= spec.near {
        return 1.0;
    }
    let fade = (distance - spec.near) / (spec.range - spec.near).max(1.0);
    1.0 - (1.0 - spec.far_damage) * fade.min(1.0)
}

/// Where to look so that a shot fired now meets a target that keeps going the way it goes.
pub fn aim_point(
    weapon: PrimaryWeapon,
    shell: Shell,
    charge: f32,
    muzzle: Vec3,
    target: Vec3,
    velocity: Vec3,
) -> Vec3 {
    match (weapon, muzzle_speed(weapon, shell, charge)) {
        (PrimaryWeapon::Mortar, Some(speed)) => {
            lead_throw(muzzle, speed, SHELL_GRAVITY, target, velocity)
                .map_or(target, |(point, _)| point)
        }
        (PrimaryWeapon::SawLauncher, Some(speed)) => {
            lead_throw(muzzle, speed, SAW_GRAVITY, target, velocity)
                .map_or(target, |(point, way)| muzzle + way * muzzle.distance(point))
        }
        (_, Some(speed)) => lead_point(muzzle, speed, target, velocity),
        _ => target,
    }
}

/// The two ways to throw something of a given speed through a point: launch direction (unit
/// length) and seconds of flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub flat: (Vec3, f32),
    pub high: (Vec3, f32),
}

/// Solves the launch direction from `from` to `to`, if the point is in reach.
pub fn solve_throw(from: Vec3, to: Vec3, speed: f32, gravity: f32) -> Option<Throw> {
    let offset = to - from;
    let distance = offset.xz().length();
    if distance < 1e-3 {
        return None;
    }
    let (v2, g) = (speed * speed, gravity.max(1e-3));
    let root = v2 * v2 - g * (g * distance * distance + 2.0 * offset.y * v2);
    if root < 0.0 {
        return None;
    }
    let root = root.sqrt();
    let toward = offset.xz() / distance;
    let make = |tan: f32| {
        let angle = tan.atan();
        let direction = Vec3::new(toward.x * angle.cos(), angle.sin(), toward.y * angle.cos());
        (direction, distance / (speed * angle.cos()).max(1e-3))
    };
    Some(Throw {
        flat: make((v2 - root) / (g * distance)),
        high: make((v2 + root) / (g * distance)),
    })
}

/// The launch direction that brings a cannon shell down at `goal`: the flat arc, or as far as it
/// goes when that is out of reach. `rotation` is that of the vehicle, whose turret only lifts so
/// far.
pub fn lob(shell: Shell, from: Vec3, goal: Vec3, rotation: Quat) -> Vec3 {
    let speed = muzzle_speed(PrimaryWeapon::Mortar, shell, 1.0).unwrap_or(CANNON_SPEED_LIGHT);
    let direction = solve_throw(from, goal, speed, SHELL_GRAVITY).map_or_else(
        || {
            let along = (goal - from).normalize_or(rotation * Vec3::NEG_Z);
            let level = along.with_y(0.0).normalize_or(along);
            level * FRAC_PI_4.cos() + Vec3::Y * FRAC_PI_4.sin()
        },
        |throw| throw.flat.0,
    );
    let highest = shell.spec().turret_limits[2].to_radians();
    let local = rotation.inverse() * direction;
    let elevation = local.y.clamp(-1.0, 1.0).asin();
    if elevation <= highest {
        return direction;
    }
    let level = local.with_y(0.0).normalize_or(Vec3::NEG_Z);
    rotation * (level * highest.cos() + Vec3::Y * highest.sin())
}

/// Where to aim a straight shot of constant speed so that it meets a moving target.
pub fn lead_point(from: Vec3, speed: f32, target: Vec3, velocity: Vec3) -> Vec3 {
    let offset = target - from;
    let a = velocity.length_squared() - speed * speed;
    let b = 2.0 * offset.dot(velocity);
    let c = offset.length_squared();
    let time = if a.abs() < 1e-4 {
        if b.abs() < 1e-6 { 0.0 } else { -c / b }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            0.0
        } else {
            let root = disc.sqrt();
            let (t0, t1) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
            let (first, second) = (t0.min(t1), t0.max(t1));
            if first > 0.0 { first } else { second }
        }
    };
    target + velocity * time.max(0.0)
}

/// The same for a thrown shell that falls on the way. Returns the point it will meet the target at
/// and the launch direction.
pub fn lead_throw(
    from: Vec3,
    speed: f32,
    gravity: f32,
    target: Vec3,
    velocity: Vec3,
) -> Option<(Vec3, Vec3)> {
    // The flight time depends on the point and the point on the flight time: a few rounds settle it.
    let mut point = target;
    let mut direction = None;
    for _ in 0..4 {
        let throw = solve_throw(from, point, speed, gravity)?;
        direction = Some(throw.flat.0);
        point = target + velocity * throw.flat.1;
    }
    direction.map(|d| (point, d))
}

/// Whether a point is inside a cone around `forward` with `half_angle` radians to each side.
pub fn in_cone(origin: Vec3, forward: Vec3, point: Vec3, half_angle: f32) -> bool {
    let offset = point - origin;
    let length = offset.length();
    length < 1e-4 || forward.normalize_or_zero().dot(offset / length) >= half_angle.cos()
}

/// Whether missiles start locking on to a point: in range and near the middle of the driver's view
/// ([`DriveInput::aim`](crate::vehicle::DriveInput::aim)). A clear line of sight is needed too.
pub fn can_lock(origin: Vec3, aim: Vec3, point: Vec3) -> bool {
    origin.distance(point) <= SecondaryWeapon::HomingMissiles.spec().range
        && in_cone(origin, aim, point, LOCK_CONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(from: Vec3, direction: Vec3, speed: f32, gravity: f32, time: f32) -> Vec3 {
        from + direction * speed * time + Vec3::NEG_Y * 0.5 * gravity * time * time
    }

    #[test]
    fn a_solved_throw_lands_on_the_target() {
        let (from, to) = (Vec3::new(0.0, 3.0, 0.0), Vec3::new(-60.0, 0.5, -90.0));
        let throw = solve_throw(from, to, 110.0, 55.0).unwrap();
        for (direction, time) in [throw.flat, throw.high] {
            let landed = fly(from, direction, 110.0, 55.0, time);
            assert!(landed.distance(to) < 0.05, "{landed} vs {to}");
        }
        assert!(throw.flat.1 < throw.high.1);
        assert!(solve_throw(Vec3::ZERO, Vec3::new(0.0, 0.0, -900.0), 100.0, 55.0).is_none());
    }

    #[test]
    fn leading_meets_a_target_that_runs() {
        let (from, target) = (Vec3::ZERO, Vec3::new(40.0, 0.0, -80.0));
        let velocity = Vec3::new(30.0, 0.0, 0.0);
        let aim = lead_point(from, 260.0, target, velocity);
        let time = aim.distance(from) / 260.0;
        assert!((target + velocity * time).distance(aim) < 0.01);

        let (point, direction) = lead_throw(from, 150.0, 55.0, target, velocity).unwrap();
        let time = solve_throw(from, point, 150.0, 55.0).unwrap().flat.1;
        assert!(fly(from, direction, 150.0, 55.0, time).distance(point) < 1.0);
        assert!((target + velocity * time).distance(point) < 1.0);
    }

    #[test]
    fn guns_reach_further_on_bigger_shells() {
        let speed = |s| muzzle_speed(PrimaryWeapon::Mortar, s, 1.0).unwrap();
        assert!(speed(Shell::Thimble) > speed(Shell::BigGulch));
        assert!(speed(Shell::BigGulch) > speed(Shell::Dustmite));
        assert!(muzzle_speed(PrimaryWeapon::RailZapper, Shell::Thimble, 1.0).is_none());
        for shell in Shell::ALL {
            for weapon in PrimaryWeapon::ALL {
                let range = effective_range(weapon, shell);
                assert!(
                    range >= best_distance(weapon),
                    "{weapon:?} on {shell:?}: {range}"
                );
            }
        }
    }

    #[test]
    fn nails_fade_with_distance_and_rails_do_not() {
        let nails = |d| damage_at(PrimaryWeapon::NailGatling, d);
        assert_eq!(nails(10.0), 1.0);
        assert!(nails(150.0) < nails(100.0));
        assert_eq!(damage_at(PrimaryWeapon::RailZapper, 400.0), 1.0);
    }

    #[test]
    fn flight_times_grow_with_distance() {
        let time = |w, distance: f32| {
            let target = Vec3::new(0.0, 1.0, -distance);
            flight_time(w, Shell::Brickhouse, 1.0, Vec3::Y * 2.0, target, Vec3::ZERO)
        };
        assert_eq!(time(PrimaryWeapon::RailZapper, 90.0), Some(0.0));
        assert_eq!(time(PrimaryWeapon::Torch, 90.0), None);
        for weapon in [PrimaryWeapon::Mortar, PrimaryWeapon::SawLauncher] {
            assert!(time(weapon, 30.0).unwrap() < time(weapon, 90.0).unwrap());
            assert!(time(weapon, 30.0).unwrap() > 0.05);
        }
    }

    #[test]
    fn cones_and_locks() {
        let ahead = Vec3::new(5.0, 0.0, -100.0);
        assert!(in_cone(Vec3::ZERO, Vec3::NEG_Z, ahead, 0.2));
        assert!(!in_cone(
            Vec3::ZERO,
            Vec3::NEG_Z,
            Vec3::new(60.0, 0.0, -100.0),
            0.2
        ));
        assert!(can_lock(Vec3::ZERO, Vec3::NEG_Z, ahead));
        assert!(!can_lock(Vec3::ZERO, Vec3::NEG_Z, ahead * 5.0));
        assert!(!can_lock(Vec3::ZERO, Vec3::Z, ahead));
    }
}
