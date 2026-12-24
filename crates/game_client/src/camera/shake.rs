//! Shocks the camera feels: recoil, explosions, landings, collisions.
//!
//! Two parts. *Trauma* is a number from 0 to 1 that events add to and that runs out by itself; its
//! square drives a smooth random wobble, so small things tremble and big ones shake. A *kick* pushes
//! the camera once in the direction of the blow and lets it swing back. Both only move the picture:
//! the aim of the player never shakes.

use super::math::{Spring, smooth, wobble};
use bevy::prelude::*;
use core_sim::prelude::*;

/// Trauma lost per second.
const RECOVERY: f32 = 1.35;
/// The wobble at full trauma: degrees of yaw, pitch and roll, and units of travel.
const WOBBLE_DEGREES: Vec3 = Vec3::new(1.5, 1.7, 2.4);
const WOBBLE_TRAVEL: f32 = 0.24;
/// How fast it wobbles, in swings per second.
const WOBBLE_RATE: f32 = 9.0;
/// How stiff the camera is against kicks. Higher swings back sooner.
const KICK_RATE: f32 = 13.0;
/// Trauma while the boost burns.
const BOOST_RATTLE: f32 = 0.15;
/// Kicks never turn the camera further than this, in radians.
const KICK_TURN: f32 = 0.055;
/// The lens never moves further than this from its place, so that it cannot be shaken into a wall:
/// less than the air the arm keeps around it.
const SHIFT_LIMIT: f32 = 0.38;

/// What one event does to the camera. All directions are those of the picture: x right, y up,
/// z towards the viewer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shock {
    pub trauma: f32,
    /// Trauma that this kind of event never goes beyond, however often it comes.
    pub limit: f32,
    /// Degrees: x tips the view up, y turns it left, z rolls it left.
    pub turn: Vec3,
    pub push: Vec3,
}

impl Shock {
    /// The same thing, felt less.
    pub fn scaled(self, by: f32) -> Self {
        Self {
            trauma: self.trauma * by,
            limit: self.limit * by,
            turn: self.turn * by,
            push: self.push * by,
        }
    }
}

/// The nerves of the camera.
#[derive(Clone, Copy, Debug, Default, Reflect)]
pub struct Shake {
    trauma: f32,
    clock: f32,
    turn: Spring<Vec3>,
    push: Spring<Vec3>,
}

impl Shake {
    pub fn feel(&mut self, shock: &Shock) {
        let limit = shock.limit.clamp(0.0, 1.0);
        self.trauma = self.trauma.max((self.trauma + shock.trauma).min(limit));
        // A critically damped spring that starts with speed v gets v / (e * rate) away.
        let start = std::f32::consts::E * KICK_RATE;
        self.turn.velocity += shock.turn * std::f32::consts::PI / 180.0 * start;
        self.push.velocity += shock.push * start;
    }

    pub fn update(&mut self, dt: f32) {
        self.trauma = (self.trauma - RECOVERY * dt).max(0.0);
        self.clock += dt;
        self.turn.settle(Vec3::ZERO, KICK_RATE, dt);
        self.push.settle(Vec3::ZERO, KICK_RATE, dt);
    }

    /// The boost burns with this strength, 0 to 1.
    pub fn rattle(&mut self, boost: f32) {
        self.trauma = self.trauma.max(BOOST_RATTLE * boost);
    }

    /// Nothing moves any more.
    pub fn rest(&mut self) {
        *self = Self::default();
    }

    /// How to displace the camera, in its own frame. `strength` is the player's setting.
    pub fn offset(&self, strength: f32) -> (Vec3, Quat) {
        if strength <= 0.0 {
            return (Vec3::ZERO, Quat::IDENTITY);
        }
        let amount = self.trauma * self.trauma * strength;
        let time = self.clock * WOBBLE_RATE;
        let lane = |i: u32| wobble(time, i) * amount;
        let kick = self.turn.value.clamp_length_max(KICK_TURN) * strength;
        let shake = Vec3::new(lane(1), lane(0), lane(2))
            * Vec3::new(WOBBLE_DEGREES.y, WOBBLE_DEGREES.x, WOBBLE_DEGREES.z)
            * std::f32::consts::PI
            / 180.0;
        let turn = kick + shake;
        let travel = Vec3::new(lane(3), lane(4), 0.0) * WOBBLE_TRAVEL;
        (
            (self.push.value * strength + travel).clamp_length_max(SHIFT_LIMIT),
            Quat::from_euler(EulerRot::YXZ, turn.y, turn.x, turn.z),
        )
    }
}

/// Where the camera is and whose picture it shows.
#[derive(Clone, Copy, Debug)]
pub struct Witness {
    pub eye: Vec3,
    pub rotation: Quat,
    /// The car the camera follows, and what it weighs.
    pub slot: SlotId,
    pub mass: f32,
}

impl Witness {
    /// A blow along a direction in the world, as the picture shows it: pushes that way, and rolls
    /// and tips as if somebody had hit the camera from the other side.
    fn blow(&self, direction: Vec3, push: f32, degrees: f32) -> (Vec3, Vec3) {
        let local = self.rotation.inverse() * direction.normalize_or_zero();
        let turn = Vec3::new(local.z * 0.6 + local.y * 0.4, -local.x * 0.3, -local.x) * degrees;
        (turn, local * push)
    }

    /// 1 inside `near`, 0 beyond `far`.
    fn nearness(&self, point: Vec3, near: f32, far: f32) -> f32 {
        let gone = smooth(near, far, self.eye.distance(point));
        (1.0 - gone) * (1.0 - gone)
    }

    /// What a cue feels like from here.
    pub fn feel(&self, cue: &FxCue) -> Option<Shock> {
        let own = self.slot;
        match *cue {
            FxCue::Fired {
                slot,
                weapon,
                direction,
                ..
            } if slot == own => Some(self.recoil(weapon, direction)),
            FxCue::Explosion { point, radius, .. } => {
                let near = self.nearness(point, radius * 0.8, radius * 4.0 + 45.0);
                let size = smooth(2.0, 22.0, radius);
                let (turn, push) = self.blow(self.eye - point, 0.3 * near, 1.8 * near);
                (near > 0.01).then_some(Shock {
                    trauma: near * (0.35 + 0.5 * size),
                    limit: 0.45 + 0.5 * size,
                    turn,
                    push,
                })
            }
            FxCue::Wrecked { slot, .. } if slot == own => Some(Shock {
                trauma: 0.95,
                limit: 1.0,
                ..default()
            }),
            FxCue::Landed { slot, speed, .. } if slot == own => {
                // The springs take a curb. A fall off the bed is felt, and one off a table more.
                let hard = smooth(14.0, 62.0, speed);
                Some(Shock {
                    trauma: 0.35 * hard,
                    limit: 0.5,
                    turn: Vec3::X * -1.0 * hard,
                    push: Vec3::Y * -0.25 * hard,
                })
            }
            FxCue::Ram {
                a,
                b,
                normal,
                strength,
                ..
            } if a == own || b == Some(own) => {
                // The change of speed is what counts: a buggy flies where a tank only shudders.
                let hard = smooth(3.0, 28.0, strength / self.mass.max(1.0));
                let away = if a == own { normal } else { -normal };
                let (turn, push) = self.blow(away, 0.22 * hard, 1.2 * hard);
                Some(Shock {
                    trauma: 0.4 * hard,
                    limit: 0.55,
                    turn,
                    push,
                })
            }
            FxCue::Hit {
                victim,
                amount,
                point,
                ..
            } if victim == own => {
                let hard = smooth(0.0, 60.0, amount);
                let (turn, push) = self.blow(self.eye - point, 0.2 * hard, 1.6 * hard);
                Some(Shock {
                    trauma: 0.05 + 0.4 * hard,
                    limit: 0.2 + 0.5 * hard,
                    turn,
                    push,
                })
            }
            FxCue::Crushed { victim, by, .. } if by == Some(own) || victim == own => Some(Shock {
                trauma: 0.35,
                limit: 0.6,
                ..default()
            }),
            FxCue::TirePopped { slot, .. } if slot == own => Some(Shock {
                trauma: 0.2,
                limit: 0.45,
                ..default()
            }),
            FxCue::Boosted { slot, .. } if slot == own => Some(Shock {
                trauma: 0.12,
                limit: 0.3,
                push: Vec3::Z * 0.18,
                ..default()
            }),
            _ => None,
        }
    }

    /// The kick of the own gun: against the shot, and the picture tips up. Little, because whoever
    /// shoots is aiming.
    fn recoil(&self, weapon: DamageSource, direction: Vec3) -> Shock {
        // Trauma, its limit, units of push and degrees of tip.
        let [trauma, limit, push, degrees] = match weapon {
            DamageSource::Primary(PrimaryWeapon::Mortar) => [0.16, 0.28, 0.18, 1.0],
            DamageSource::Primary(PrimaryWeapon::RailZapper) => [0.13, 0.25, 0.13, 0.8],
            DamageSource::Primary(PrimaryWeapon::SawLauncher) => [0.07, 0.18, 0.07, 0.4],
            // Many small ones: a steady tremble.
            DamageSource::Primary(PrimaryWeapon::NailGatling) => [0.07, 0.15, 0.012, 0.04],
            DamageSource::Primary(PrimaryWeapon::Torch) => [0.06, 0.10, 0.0, 0.0],
            _ => [0.06, 0.16, 0.05, 0.25],
        };
        let (turn, push) = self.blow(-direction, push, degrees);
        Shock {
            trauma,
            limit,
            turn,
            push,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn witness() -> Witness {
        Witness {
            eye: Vec3::new(0.0, 4.0, 12.0),
            rotation: Quat::IDENTITY,
            slot: SlotId(1),
            mass: 50.0,
        }
    }

    fn shot(slot: u8, weapon: PrimaryWeapon) -> FxCue {
        FxCue::Fired {
            slot: SlotId(slot),
            weapon: DamageSource::Primary(weapon),
            muzzle: Vec3::ZERO,
            direction: Vec3::NEG_Z,
        }
    }

    /// The furthest the picture turns and moves in the two seconds after an event.
    fn worst(shock: &Shock, strength: f32) -> (f32, f32) {
        let mut shake = Shake::default();
        shake.feel(shock);
        let mut most = (0.0f32, 0.0f32);
        for _ in 0..120 {
            shake.update(DT);
            let (shift, twist) = shake.offset(strength);
            most.0 = most.0.max(twist.to_axis_angle().1.to_degrees());
            most.1 = most.1.max(shift.length());
        }
        let (shift, twist) = shake.offset(strength);
        assert!(
            shift.length() < 0.01 && twist.to_axis_angle().1 < 1e-3,
            "it ends"
        );
        most
    }

    #[test]
    fn a_cannon_kicks_the_picture_up_and_others_do_not() {
        let shock = witness().feel(&shot(1, PrimaryWeapon::Mortar)).unwrap();
        assert!(shock.turn.x > 0.4 && shock.push.z > 0.1, "{shock:?}");
        let (turn, _) = worst(&shock, 1.0);
        assert!((0.3..2.0).contains(&turn), "{turn} degrees");
        assert_eq!(witness().feel(&shot(2, PrimaryWeapon::Mortar)), None);
    }

    #[test]
    fn a_minute_of_gatling_stays_a_tremble() {
        let shock = witness()
            .feel(&shot(1, PrimaryWeapon::NailGatling))
            .unwrap();
        let mut shake = Shake::default();
        for i in 0..3600 {
            if i % 4 == 0 {
                shake.feel(&shock);
            }
            shake.update(DT);
            let (shift, twist) = shake.offset(1.0);
            assert!(twist.to_axis_angle().1.to_degrees() < 0.3);
            assert!(shift.length() < 0.06);
        }
    }

    #[test]
    fn only_a_real_fall_shakes_the_picture() {
        let landed = |speed: f32| {
            let cue = FxCue::Landed {
                slot: SlotId(1),
                point: Vec3::ZERO,
                speed,
            };
            worst(&witness().feel(&cue).unwrap(), 1.0).0
        };
        // A step of two units, the bed, a table.
        let fall = |height: f32| (2.0 * GRAVITY * height).sqrt();
        let (curb, bed, table) = (fall(2.0), fall(26.0), fall(48.0));
        assert_eq!(landed(curb), 0.0);
        assert!(landed(bed) > 0.3 && landed(table) > landed(bed));
        assert!(landed(table) < 2.0, "{} degrees", landed(table));
    }

    #[test]
    fn explosions_fade_with_distance_and_the_setting_turns_it_all_off() {
        let boom = |z: f32| FxCue::Explosion {
            source: DamageSource::Hazard,
            point: Vec3::new(0.0, 0.0, z),
            radius: 14.0,
        };
        let near = witness().feel(&boom(2.0)).unwrap();
        let far = witness().feel(&boom(-60.0)).unwrap();
        assert!(near.trauma > 3.0 * far.trauma);
        assert_eq!(witness().feel(&boom(-160.0)), None);
        assert_eq!(worst(&near, 0.0), (0.0, 0.0));
        let (turn, push) = worst(&near, 1.0);
        assert!(turn < 6.0 && push < SHIFT_LIMIT + 1e-3, "{turn} {push}");
    }

    #[test]
    fn a_blow_from_the_left_rolls_the_picture() {
        let hit = FxCue::Hit {
            victim: SlotId(1),
            by: None,
            source: DamageSource::Hazard,
            amount: 40.0,
            point: Vec3::new(-6.0, 4.0, 12.0),
            part: PartId::Hood,
            killed: false,
        };
        let shock = witness().feel(&hit).unwrap();
        assert!(shock.push.x > 0.05 && shock.turn.z < -0.5, "{shock:?}");
    }
}
