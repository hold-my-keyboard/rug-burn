//! Where the player listens from, and what distance, direction and speed do to a sound.
//!
//! The room is full of toys that sound like the real thing, so distances count at toy scale too: one
//! unit is about 64 cm to a driver, and sound needs almost a second to cross the bedroom.

use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;
use sound_gen::mix::OPEN;

/// 343 m/s at a scale of 1:64, in units/s.
pub const SPEED_OF_SOUND: f32 = 536.0;
/// Distance at which a sound has the loudness from its table: about where the chase camera is.
pub const NEAR: f32 = 20.0;
/// The ears sit this far on the way from the camera to the car: a camera that swings away or is
/// pressed against a wall must not change the mix much.
const TOWARDS_CAR: f32 = 0.35;
/// A listener that moves faster than this was put somewhere else.
const JUMP: f32 = 420.0;
/// Highest and lowest Doppler shift. More sounds like a cartoon.
const BEND: (f32, f32) = (0.72, 1.38);

/// Where a sound comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// The screen, not the room: menus, music, announcer.
    Flat,
    /// The player's own car: right here, always clear, never bent.
    Own,
    At {
        point: Vec3,
        velocity: Vec3,
    },
}

impl Place {
    /// A place that stands still.
    pub fn fixed(point: Vec3) -> Self {
        Self::At {
            point,
            velocity: Vec3::ZERO,
        }
    }

    pub fn point(&self) -> Option<Vec3> {
        match self {
            Self::At { point, .. } => Some(*point),
            Self::Flat | Self::Own => None,
        }
    }
}

/// What arrives at the ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub gain: f32,
    pub pan: f32,
    pub rate: f32,
    pub cutoff: f32,
    pub send: f32,
    /// Seconds the sound was on its way.
    pub delay: f32,
}

#[derive(Resource, Debug)]
pub struct Ears {
    pub point: Vec3,
    pub velocity: Vec3,
    right: Vec3,
    forward: Vec3,
    fresh: bool,
    /// The listener was put somewhere else in this frame.
    pub jumped: bool,
}

impl Default for Ears {
    fn default() -> Self {
        Self {
            point: Vec3::ZERO,
            velocity: Vec3::ZERO,
            right: Vec3::X,
            forward: Vec3::NEG_Z,
            fresh: true,
            jumped: true,
        }
    }
}

impl Ears {
    /// How a sound arrives. `reach` is the distance up to which it keeps its full loudness (big
    /// sounds carry further), `blocked` how much furniture is in the way, 0..1.
    pub fn hear(&self, place: Place, reach: f32, blocked: f32) -> Heard {
        let (point, velocity) = match place {
            Place::Flat => {
                return Heard {
                    gain: 1.0,
                    pan: 0.0,
                    rate: 1.0,
                    cutoff: OPEN,
                    send: 0.0,
                    delay: 0.0,
                };
            }
            Place::Own => {
                return Heard {
                    gain: 1.0,
                    pan: 0.0,
                    rate: 1.0,
                    cutoff: OPEN,
                    send: 0.16,
                    delay: 0.0,
                };
            }
            Place::At { point, velocity } => (point, velocity),
        };
        let to = point - self.point;
        let distance = to.length();
        let direction = to / distance.max(0.01);
        let falloff = reach / reach.max(distance);

        // Very near sounds are all around the head instead of hard on one side.
        let near = distance / (distance + 7.0);
        let pan = direction.dot(self.right) * near;
        let behind = (-direction.dot(self.forward)).max(0.0) * near;

        let away = velocity.dot(direction);
        let toward = self.velocity.dot(direction);
        let c = SPEED_OF_SOUND;
        let rate = ((c + toward.clamp(-0.5 * c, 0.5 * c)) / (c + away.clamp(-0.5 * c, 0.5 * c)))
            .clamp(BEND.0, BEND.1);

        // Air swallows the highs, a head in the way a little, a wardrobe a lot.
        let air = OPEN * 0.25f32.powf(distance / 320.0) * (1.0 - 0.35 * behind);
        let cutoff = air * (900.0 / air.max(900.0)).powf(blocked);
        Heard {
            gain: falloff * 10f32.powf(-0.35 * blocked),
            pan,
            rate,
            cutoff,
            // The room answers a far sound almost as loudly as a near one.
            send: 0.20 * (1.0 / falloff.max(0.02)).powf(0.55) * (1.0 + 0.6 * blocked),
            delay: ((distance - 45.0) / c).clamp(0.0, 0.4),
        }
    }
}

/// Follows the camera and the player's car.
pub fn follow(
    time: Res<Time>,
    mut ears: ResMut<Ears>,
    camera: Query<&GlobalTransform, With<GameCamera>>,
    car: Query<(&GlobalTransform, &avian3d::prelude::LinearVelocity), With<LocalVehicle>>,
) {
    let Ok(eye) = camera.single() else { return };
    let car = car.single().ok();
    let point = car.map_or(eye.translation(), |(body, _)| {
        eye.translation().lerp(body.translation(), TOWARDS_CAR)
    });
    let dt = time.delta_secs();
    if dt > 0.0 {
        let moved = (point - ears.point) / dt;
        // The car's own speed is steadier than the difference between two frames.
        let speed = car.map_or(moved, |(_, v)| v.0);
        ears.jumped = ears.fresh || moved.length() > JUMP;
        if ears.jumped {
            ears.velocity = Vec3::ZERO;
            ears.fresh = false;
        } else {
            let ease = 1.0 - (-dt / 0.12).exp();
            let velocity = ears.velocity;
            ears.velocity = velocity.lerp(speed, ease);
        }
    }
    ears.point = point;
    ears.right = eye.right().into();
    ears.forward = eye.forward().into();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Place {
        Place::fixed(Vec3::new(x, 0.0, z))
    }

    #[test]
    fn twice_as_far_is_half_as_loud_beyond_the_near_field() {
        let ears = Ears::default();
        let gain = |d: f32| ears.hear(at(0.0, -d), NEAR, 0.0).gain;
        assert_eq!(gain(10.0), 1.0);
        assert!((gain(40.0) / gain(80.0) - 2.0).abs() < 1e-3);
    }

    #[test]
    fn right_is_right() {
        let ears = Ears::default();
        assert!(ears.hear(at(50.0, 0.0), NEAR, 0.0).pan > 0.8);
        assert!(ears.hear(at(-50.0, 0.0), NEAR, 0.0).pan < -0.8);
        assert!(ears.hear(at(0.0, -50.0), NEAR, 0.0).pan.abs() < 1e-3);
    }

    #[test]
    fn a_car_coming_closer_is_higher_and_one_leaving_lower() {
        let ears = Ears::default();
        let car = |vz| Place::At {
            point: Vec3::new(0.0, 0.0, -60.0),
            velocity: Vec3::new(0.0, 0.0, vz),
        };
        assert!(ears.hear(car(80.0), NEAR, 0.0).rate > 1.15);
        assert!(ears.hear(car(-80.0), NEAR, 0.0).rate < 0.9);
        // Side by side at the same speed nothing is bent.
        let along = Ears {
            velocity: Vec3::new(0.0, 0.0, 80.0),
            ..Default::default()
        };
        assert!((along.hear(car(80.0), NEAR, 0.0).rate - 1.0).abs() < 1e-3);
    }

    #[test]
    fn furniture_muffles() {
        let ears = Ears::default();
        let free = ears.hear(at(0.0, -60.0), NEAR, 0.0);
        let hidden = ears.hear(at(0.0, -60.0), NEAR, 1.0);
        assert!(hidden.cutoff < 1000.0 && free.cutoff > 10_000.0);
        assert!(hidden.gain < 0.5 * free.gain);
    }
}
