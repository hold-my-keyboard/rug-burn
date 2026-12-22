//! How a projectile moves around its own centre: pure looks, nothing the simulation knows about.

use bevy::prelude::*;
use core_sim::combat::SAW_RADIUS;
use core_sim::prelude::{Projectile, ProjectileKind};
use std::f32::consts::TAU;

/// Things leave the barrel small and have their full size after this many seconds.
const GROW_TIME: f32 = 0.14;
const SMALLEST: f32 = 0.4;
/// Radians per second.
const SHELL_SPIN: f32 = 24.0;
const MISSILE_ROLL: f32 = 2.2;
const MINE_TUMBLE: f32 = 9.0;
/// How far a blade leans to the side, radians: always a little, more after it hit something.
const SAW_SWAY: f32 = 0.05;
const SAW_KNOCK: f32 = 0.42;
/// How fast the lean after a hit dies down, per second.
const SAW_CALM: f32 = 3.5;
/// The pattern on a blade repeats three times per turn. More than this share of it per frame, and
/// the eye would see it stand still or run backwards.
const SAW_PATTERN: f32 = TAU / 3.0;
const MOST_PER_FRAME: f32 = 0.36;
/// Seconds between two flashes of a mine: waiting, and with somebody near.
const BLINK_CALM: f32 = 1.1;
const BLINK_ALARM: f32 = 0.2;
const FLASH: f32 = 0.09;

/// What one projectile looks like in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Relative to the projectile entity.
    pub at: Transform,
    /// Angle of the parts that spin, radians.
    pub spin: f32,
}

/// What has to be remembered between frames.
#[derive(Component, Clone, Debug, Default)]
pub struct Flight {
    age: f32,
    spin: f32,
    /// Size of the wobble after the last knock, 0..1.
    knock: f32,
    bounces: u8,
    /// 1 in the air, 0 when it has come to rest.
    airborne: f32,
    /// Runs from 0 to 1 between two flashes.
    blink: f32,
    /// Whether the signal lamp is on.
    pub lamp: bool,
}

impl Flight {
    pub fn new(shot: &Projectile) -> Self {
        Self {
            // One that was already under way when we first saw it does not grow again.
            age: shot.age,
            knock: 0.5,
            bounces: shot.bounces,
            airborne: 1.0,
            // Neighbouring mines do not blink together.
            blink: f32::from(shot.owner.0) * 0.37 % 1.0,
            ..default()
        }
    }

    /// Moves on by one frame. `alarmed`: somebody came close to a mine.
    pub fn advance(&mut self, shot: &Projectile, velocity: Vec3, alarmed: bool, dt: f32) -> Look {
        self.age += dt;
        let grown = (self.age / GROW_TIME).clamp(0.0, 1.0);
        let size = SMALLEST + (1.0 - SMALLEST) * grown * (2.0 - grown);
        let mut at = Transform::from_scale(Vec3::splat(size));
        match shot.kind {
            ProjectileKind::Shell => self.turn(SHELL_SPIN * dt),
            ProjectileKind::Saw => {
                // Rolling towards -Z is a turn against the X axis.
                self.turn(-visible_roll(velocity.length() / SAW_RADIUS, dt) * dt);
                if shot.bounces != self.bounces {
                    self.bounces = shot.bounces;
                    self.knock = 1.0;
                }
                self.knock *= (-SAW_CALM * dt).exp();
                let lean = SAW_SWAY * (self.age * 5.0).sin()
                    + SAW_KNOCK * self.knock * (self.age * 15.0).sin();
                at = leaning(lean, SAW_RADIUS).with_scale(at.scale);
            }
            ProjectileKind::Missile => {
                self.turn(MISSILE_ROLL * dt);
                at.rotation = Quat::from_rotation_z(self.spin);
            }
            ProjectileKind::Mine => {
                let target = if shot.grounded { 0.0 } else { 1.0 };
                self.airborne += (target - self.airborne) * (1.0 - (-14.0 * dt).exp());
                let tumble = Quat::from_euler(
                    EulerRot::XZY,
                    self.age * MINE_TUMBLE,
                    self.age * MINE_TUMBLE * 0.4,
                    0.0,
                );
                at.rotation = Quat::IDENTITY.slerp(tumble, self.airborne);
                if shot.fuse > 0.0 {
                    // Somebody stepped on it: it swells.
                    at.scale *= 1.0 + 0.12 * (self.age * 60.0).sin().abs();
                }
                self.lamp = self.blinks(shot, alarmed, dt);
            }
            ProjectileKind::GlueGlob | ProjectileKind::OilGlob => {
                let wobble = 0.08 + 0.2 * (-2.0 * self.age).exp();
                let stretch = 1.0 + wobble * (self.age * 19.0).sin();
                at.scale *= Vec3::new(1.0 / stretch.sqrt(), 1.0 / stretch.sqrt(), stretch);
            }
        }
        Look {
            at,
            spin: self.spin,
        }
    }

    fn turn(&mut self, by: f32) {
        self.spin = (self.spin + by) % TAU;
    }

    fn blinks(&mut self, shot: &Projectile, alarmed: bool, dt: f32) -> bool {
        if shot.fuse > 0.0 {
            return true;
        }
        if !shot.armed {
            return false;
        }
        let period = if alarmed { BLINK_ALARM } else { BLINK_CALM };
        self.blink = (self.blink + dt / period) % 1.0;
        self.blink * period < FLASH
    }
}

/// A wheel of this radius tilted sideways around the point where it touches the ground.
fn leaning(angle: f32, radius: f32) -> Transform {
    let rotation = Quat::from_rotation_z(angle);
    let hub = Vec3::Y * radius;
    Transform::from_rotation(rotation).with_translation(rotation * hub - hub)
}

/// The rate at which a fast roll is shown: exact when slow, levelling off before it aliases.
fn visible_roll(rate: f32, dt: f32) -> f32 {
    let limit = MOST_PER_FRAME * SAW_PATTERN / dt.max(1.0 / 400.0);
    limit * (rate / limit).tanh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::prelude::SlotId;

    const DT: f32 = 1.0 / 60.0;

    fn shot(kind: ProjectileKind) -> Projectile {
        Projectile::new(kind, SlotId(2), 1.0)
    }

    #[test]
    fn a_shell_grows_out_of_the_barrel_and_spins() {
        let shell = shot(ProjectileKind::Shell);
        let mut flight = Flight::new(&shell);
        let first = flight.advance(&shell, Vec3::NEG_Z * 200.0, false, DT);
        assert!(first.at.scale.x < 0.7);
        let mut last = first;
        for _ in 0..12 {
            last = flight.advance(&shell, Vec3::NEG_Z * 200.0, false, DT);
        }
        assert_eq!(last.at.scale, Vec3::ONE);
        assert_ne!(first.spin, last.spin);
    }

    #[test]
    fn a_blade_rolls_the_way_it_goes_and_stays_on_the_ground() {
        let saw = shot(ProjectileKind::Saw);
        let mut flight = Flight::new(&saw);
        let look = flight.advance(&saw, Vec3::NEG_Z * 40.0, false, DT);
        // The top of the blade must move forward, towards -Z.
        let top = Quat::from_rotation_x(look.spin) * Vec3::Y;
        assert!(top.z < 0.0);
        for _ in 0..200 {
            let look = flight.advance(&saw, Vec3::NEG_Z * 120.0, false, DT);
            let ground = look.at.translation + look.at.rotation * (Vec3::NEG_Y * SAW_RADIUS);
            assert!(ground.distance(Vec3::NEG_Y * SAW_RADIUS) < 1e-4);
        }
    }

    #[test]
    fn a_blade_sways_more_after_a_bounce() {
        let mut saw = shot(ProjectileKind::Saw);
        let mut flight = Flight::new(&saw);
        let mut widest = |saw: &Projectile, frames: usize| {
            (0..frames)
                .map(|_| {
                    let look = flight.advance(saw, Vec3::NEG_Z * 120.0, false, DT);
                    look.at.rotation.to_euler(EulerRot::XYZ).2.abs()
                })
                .fold(0.0, f32::max)
        };
        widest(&saw, 120);
        let calm = widest(&saw, 60);
        saw.bounces += 1;
        assert!(widest(&saw, 20) > calm * 3.0);
    }

    #[test]
    fn the_shown_roll_never_aliases() {
        for fps in [30.0, 60.0, 144.0] {
            let per_frame = visible_roll(135.0 / SAW_RADIUS, 1.0 / fps) / fps;
            assert!(per_frame > 0.0 && per_frame < SAW_PATTERN / 2.0);
        }
        assert!((visible_roll(5.0, DT) - 5.0).abs() < 0.1);
    }

    #[test]
    fn a_mine_lands_flat_and_blinks_faster_when_somebody_is_near() {
        let mut mine = shot(ProjectileKind::Mine);
        let mut flight = Flight::new(&mine);
        let flying = flight.advance(&mine, Vec3::NEG_Y * 20.0, false, 0.2);
        assert!(flying.at.rotation.angle_between(Quat::IDENTITY) > 0.3);
        let mut resting = flying;
        mine.grounded = true;
        for _ in 0..60 {
            resting = flight.advance(&mine, Vec3::ZERO, false, DT);
        }
        assert!(resting.at.rotation.angle_between(Quat::IDENTITY) < 0.01);
        assert!(!flight.lamp, "not armed yet");

        mine.armed = true;
        let mut flashes = |alarmed: bool| {
            let mut count = 0;
            let mut before = flight.lamp;
            for _ in 0..600 {
                flight.advance(&mine, Vec3::ZERO, alarmed, DT);
                count += u32::from(flight.lamp && !before);
                before = flight.lamp;
            }
            count
        };
        let (calm, alarm) = (flashes(false), flashes(true));
        assert!((8..=10).contains(&calm), "{calm} flashes in ten seconds");
        assert!((45..=51).contains(&alarm), "{alarm} flashes in ten seconds");

        mine.fuse = 0.1;
        flight.advance(&mine, Vec3::ZERO, false, DT);
        assert!(flight.lamp);
    }

    #[test]
    fn a_glob_keeps_its_volume() {
        let glob = shot(ProjectileKind::GlueGlob);
        let mut flight = Flight::new(&glob);
        for _ in 0..100 {
            let size = flight.advance(&glob, Vec3::X, false, DT).at.scale;
            let volume = size.x * size.y * size.z;
            assert!(volume <= 1.001);
            if flight.age > GROW_TIME {
                assert!((volume - 1.0).abs() < 1e-3);
            }
        }
    }
}
