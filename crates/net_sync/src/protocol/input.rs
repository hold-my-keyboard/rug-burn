//! The driver's wishes as they travel from the client to the server.
//!
//! [`DriveCmd`] is [`DriveInput`] rounded to bytes. Both sides drive the car with the rounded
//! numbers (the client converts its own input too), so a prediction and the server's result agree
//! about what the player asked for.

use crate::wire::{pack_angle, pack_signed_unit, unpack_angle, unpack_signed_unit};
use bevy::ecs::entity::{EntityMapper, MapEntities};
use bevy::prelude::*;
use core_sim::prelude::{DriveInput, MatchPhase};
use serde::{Deserialize, Serialize};

const HANDBRAKE: u8 = 1;
const BOOST: u8 = 1 << 1;
const FIRE_PRIMARY: u8 = 1 << 2;
const FIRE_SECONDARY: u8 = 1 << 3;
const ACTION: u8 = 1 << 4;
const FLIP: u8 = 1 << 5;
const JUMP: u8 = 1 << 6;
const GUIDE: u8 = 1 << 7;
const PITCH_RANGE: f32 = std::f32::consts::FRAC_PI_2;

/// One tick of input, in a few bytes. The default is "hands off the wheel".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub struct DriveCmd {
    pub throttle: i8,
    pub steer: i8,
    pub strafe: i8,
    pub pitch: i8,
    /// One bit per button.
    pub buttons: u8,
    pub aim_yaw: u16,
    pub aim_pitch: i16,
    pub heading_yaw: u16,
    pub heading_pitch: i16,
}

impl MapEntities for DriveCmd {
    fn map_entities<E: EntityMapper>(&mut self, _: &mut E) {}
}

impl From<DriveInput> for DriveCmd {
    fn from(input: DriveInput) -> Self {
        let mut buttons = 0;
        for (on, bit) in [
            (input.handbrake, HANDBRAKE),
            (input.boost, BOOST),
            (input.fire_primary, FIRE_PRIMARY),
            (input.fire_secondary, FIRE_SECONDARY),
            (input.action, ACTION),
            (input.flip, FLIP),
            (input.jump, JUMP),
            (input.guide, GUIDE),
        ] {
            if on {
                buttons |= bit;
            }
        }
        let pitch = |angle: f32| {
            let angle = if angle.is_finite() { angle } else { 0.0 };
            (angle.clamp(-PITCH_RANGE, PITCH_RANGE) / PITCH_RANGE * 32767.0).round() as i16
        };
        Self {
            throttle: pack_signed_unit(input.throttle),
            steer: pack_signed_unit(input.steer),
            strafe: pack_signed_unit(input.strafe),
            pitch: pack_signed_unit(input.pitch),
            buttons,
            aim_yaw: pack_angle(input.aim_yaw),
            aim_pitch: pitch(input.aim_pitch),
            heading_yaw: pack_angle(input.heading_yaw),
            heading_pitch: pitch(input.heading_pitch),
        }
    }
}

impl From<DriveCmd> for DriveInput {
    fn from(cmd: DriveCmd) -> Self {
        let pressed = |bit| cmd.buttons & bit != 0;
        let pitch = |steps: i16| f32::from(steps.max(-32767)) / 32767.0 * PITCH_RANGE;
        Self {
            throttle: unpack_signed_unit(cmd.throttle),
            steer: unpack_signed_unit(cmd.steer),
            strafe: unpack_signed_unit(cmd.strafe),
            pitch: unpack_signed_unit(cmd.pitch),
            handbrake: pressed(HANDBRAKE),
            boost: pressed(BOOST),
            fire_primary: pressed(FIRE_PRIMARY),
            fire_secondary: pressed(FIRE_SECONDARY),
            action: pressed(ACTION),
            flip: pressed(FLIP),
            jump: pressed(JUMP),
            aim_yaw: unpack_angle(cmd.aim_yaw),
            aim_pitch: pitch(cmd.aim_pitch),
            guide: pressed(GUIDE),
            heading_yaw: unpack_angle(cmd.heading_yaw),
            heading_pitch: pitch(cmd.heading_pitch),
        }
    }
}

/// Before the green light and after the final whistle a driver may look around and nothing else.
/// Both sides apply this, so that a held throttle bites in the same tick on both.
pub fn allowed(input: DriveInput, phase: MatchPhase) -> DriveInput {
    if phase == MatchPhase::Live {
        return input;
    }
    DriveInput {
        aim_yaw: input.aim_yaw,
        aim_pitch: input.aim_pitch,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_survives_the_trip_within_rounding() {
        let input = DriveInput {
            throttle: 0.8,
            steer: -0.35,
            strafe: 0.0,
            pitch: 0.6,
            jump: true,
            handbrake: true,
            boost: false,
            fire_primary: true,
            fire_secondary: false,
            action: true,
            flip: false,
            aim_yaw: -2.5,
            aim_pitch: 0.3,
            guide: true,
            heading_yaw: 1.2,
            heading_pitch: -0.7,
        };
        let back = DriveInput::from(DriveCmd::from(input));
        assert!((back.throttle - input.throttle).abs() < 0.01);
        assert!((back.steer - input.steer).abs() < 0.01);
        assert!((back.aim_yaw - input.aim_yaw).abs() < 1e-3);
        assert!((back.aim_pitch - input.aim_pitch).abs() < 1e-3);
        assert!(back.handbrake && back.fire_primary && back.action && back.jump);
        assert!((back.pitch - input.pitch).abs() < 0.01);
        assert!(back.guide && back.heading().distance(input.heading()) < 1e-3);
        assert!(!back.boost && !back.fire_secondary && !back.flip);
    }

    #[test]
    fn rounding_is_idempotent() {
        // The client drives with the rounded numbers: rounding twice must change nothing.
        let once = DriveCmd::from(DriveInput {
            throttle: 0.123,
            steer: 0.777,
            aim_yaw: 1.234,
            aim_pitch: -0.4,
            ..default()
        });
        assert_eq!(DriveCmd::from(DriveInput::from(once)), once);
    }

    #[test]
    fn nobody_drives_before_the_green_light() {
        let input = DriveInput {
            throttle: 1.0,
            fire_primary: true,
            aim_yaw: 1.5,
            ..default()
        };
        let waiting = allowed(input, MatchPhase::Countdown);
        assert!(waiting.throttle == 0.0 && !waiting.fire_primary && waiting.aim_yaw == 1.5);
        assert_eq!(allowed(input, MatchPhase::Live), input);
        assert_eq!(allowed(input, MatchPhase::Over).throttle, 0.0);
    }

    #[test]
    fn nonsense_input_is_made_harmless() {
        let cmd = DriveCmd::from(DriveInput {
            throttle: f32::NAN,
            steer: 1.0e9,
            aim_yaw: f32::INFINITY,
            aim_pitch: f32::NAN,
            ..default()
        });
        let back = DriveInput::from(cmd);
        assert!(back.throttle == 0.0 && back.steer == 1.0);
        assert!(back.aim_yaw.is_finite() && back.aim_pitch.is_finite());
        let wild = DriveCmd {
            throttle: i8::MIN,
            aim_pitch: i16::MIN,
            ..default()
        };
        let back = DriveInput::from(wild);
        assert!(back.throttle >= -1.0 && back.aim_pitch >= -PITCH_RANGE);
    }
}
