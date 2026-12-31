//! The match in the player's hands: rumble by event.
//!
//! Only on the pad that is in use, and only while the car has the input: a pad that lies on the desk
//! while somebody plays with the mouse stays quiet.

use super::{ActivePad, Grip};
use crate::cli::Args;
use crate::prefs::ControlPrefs;
use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use core_sim::prelude::*;
use std::time::Duration;

/// One push of the two motors: `low` is the heavy one, `high` the fast one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Buzz {
    low: f32,
    high: f32,
    seconds: f32,
}

impl Buzz {
    fn new(low: f32, high: f32, seconds: f32) -> Self {
        Self { low, high, seconds }
    }

    fn scaled(self, by: f32) -> Self {
        Self::new(self.low * by, self.high * by, self.seconds)
    }

    /// Both at once: the stronger wins, motors cannot do more.
    fn with(self, other: Self) -> Self {
        Self {
            low: self.low.max(other.low),
            high: self.high.max(other.high),
            seconds: self.seconds.max(other.seconds),
        }
    }
}

/// The car whose driver holds the pad.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    slot: SlotId,
    mass: f32,
    position: Vec3,
}

/// 0 below `low`, 1 above `high`.
fn share(low: f32, high: f32, x: f32) -> f32 {
    ((x - low) / (high - low)).clamp(0.0, 1.0)
}

/// What an event feels like in this car, if anything.
fn feel(cue: &FxCue, body: &Body) -> Option<Buzz> {
    let own = body.slot;
    let buzz = match *cue {
        FxCue::Fired { slot, weapon, .. } if slot == own => match weapon {
            DamageSource::Primary(PrimaryWeapon::NailGatling) => Buzz::new(0.05, 0.32, 0.06),
            DamageSource::Primary(PrimaryWeapon::Mortar) => Buzz::new(0.9, 0.5, 0.20),
            DamageSource::Primary(PrimaryWeapon::RailZapper) => Buzz::new(0.35, 0.9, 0.16),
            DamageSource::Primary(PrimaryWeapon::Torch) => Buzz::new(0.18, 0.12, 0.09),
            DamageSource::Primary(PrimaryWeapon::SawLauncher) => Buzz::new(0.3, 0.5, 0.12),
            _ => Buzz::new(0.35, 0.3, 0.12),
        },
        FxCue::Hit { victim, amount, .. } if victim == own => {
            let hard = share(0.0, 45.0, amount);
            Buzz::new(0.2 + 0.7 * hard, 0.35 + 0.4 * hard, 0.08 + 0.14 * hard)
        }
        FxCue::Ram { a, b, strength, .. } if a == own || b == Some(own) => {
            let hard = share(1.5, 25.0, strength / body.mass.max(1.0));
            Buzz::new(1.0, 0.4, 0.06 + 0.2 * hard).scaled(hard)
        }
        FxCue::Landed { slot, speed, .. } if slot == own => {
            let hard = share(8.0, 45.0, speed);
            Buzz::new(0.95, 0.25, 0.08 + 0.12 * hard).scaled(hard)
        }
        FxCue::Explosion { point, radius, .. } => {
            let near = 1.0
                - share(
                    radius * 0.7,
                    radius * 3.0 + 20.0,
                    body.position.distance(point),
                );
            Buzz::new(0.9, 0.35, 0.12 + 0.2 * near).scaled(near * near)
        }
        FxCue::Wrecked { slot, .. } if slot == own => Buzz::new(1.0, 1.0, 0.55),
        FxCue::Trick { slot, .. } if slot == own => Buzz::new(0.2, 0.7, 0.18),
        FxCue::Boosted { slot, .. } if slot == own => Buzz::new(0.45, 0.6, 0.25),
        FxCue::TirePopped { slot, .. } if slot == own => Buzz::new(0.6, 0.7, 0.14),
        FxCue::PickedUp { slot, .. } if slot == own => Buzz::new(0.0, 0.35, 0.07),
        FxCue::LockOn { target, .. } if target == own => Buzz::new(0.0, 0.55, 0.10),
        _ => return None,
    };
    (buzz.low.max(buzz.high) > 0.02).then_some(buzz)
}

pub(super) fn rumble(
    args: Res<Args>,
    grip: Res<Grip>,
    pad: Res<ActivePad>,
    prefs: Res<ControlPrefs>,
    seat: Query<&Combatant, With<LocalPlayer>>,
    cars: Query<(&VehicleStats, &Transform), With<LocalVehicle>>,
    mut last: Local<Option<Body>>,
    mut cues: MessageReader<FxCue>,
    mut motors: MessageWriter<GamepadRumbleRequest>,
) {
    if let (Ok(seat), Ok((stats, at))) = (seat.single(), cars.single()) {
        *last = Some(Body {
            slot: seat.slot,
            mass: stats.mass,
            position: at.translation,
        });
    }
    // The car is gone by the time its own wreck is announced, so the last one counts.
    let felt = last.and_then(|body| {
        cues.read()
            .filter_map(|cue| feel(cue, &body))
            .reduce(Buzz::with)
    });
    let strength = prefs.rumble.clamp(0.0, 1.0);
    let (Some(buzz), Some(gamepad)) = (felt, pad.in_use()) else {
        return;
    };
    if strength <= 0.0 || !grip.is_held() || args.scripted() {
        return;
    }
    motors.write(GamepadRumbleRequest::Add {
        duration: Duration::from_secs_f32(buzz.seconds),
        intensity: GamepadRumbleIntensity {
            strong_motor: buzz.low * strength,
            weak_motor: buzz.high * strength,
        },
        gamepad,
    });
}

/// A menu opens or the window loses the focus: the hands are elsewhere.
pub(super) fn hush(
    grip: Res<Grip>,
    pad: Res<ActivePad>,
    mut was_held: Local<bool>,
    mut motors: MessageWriter<GamepadRumbleRequest>,
) {
    let held = grip.is_held();
    if *was_held
        && !held
        && let Some(gamepad) = pad.in_use()
    {
        motors.write(GamepadRumbleRequest::Stop { gamepad });
    }
    *was_held = held;
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Body = Body {
        slot: SlotId(3),
        mass: 50.0,
        position: Vec3::ZERO,
    };

    fn explosion(distance: f32) -> FxCue {
        FxCue::Explosion {
            source: DamageSource::Hazard,
            point: Vec3::X * distance,
            radius: 10.0,
        }
    }

    #[test]
    fn only_what_concerns_the_own_car_is_felt() {
        let landed = |slot: u8, speed: f32| FxCue::Landed {
            slot: SlotId(slot),
            point: Vec3::ZERO,
            speed,
        };
        assert_eq!(feel(&landed(1, 60.0), &BODY), None);
        assert_eq!(feel(&landed(3, 5.0), &BODY), None, "a kerb is not a jump");
        let (soft, hard) = (
            feel(&landed(3, 25.0), &BODY).unwrap(),
            feel(&landed(3, 70.0), &BODY).unwrap(),
        );
        assert!(hard.low > soft.low && hard.seconds > soft.seconds);
    }

    #[test]
    fn explosions_fade_with_distance() {
        let near = feel(&explosion(4.0), &BODY).unwrap();
        let far = feel(&explosion(35.0), &BODY).unwrap();
        assert!(near.low > 0.8 && far.low < 0.3);
        assert_eq!(feel(&explosion(90.0), &BODY), None);
    }

    #[test]
    fn motors_stay_in_their_range() {
        let both = Buzz::new(0.9, 0.2, 0.1).with(Buzz::new(0.4, 1.0, 0.3));
        assert_eq!(both, Buzz::new(0.9, 1.0, 0.3));
    }
}
