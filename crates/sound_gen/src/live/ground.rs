//! How the wheels meet the ground.

use super::floors::Floor;
use crate::dsp::live::ease;

/// How the wheels of one vehicle meet the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundControls {
    /// Rolling speed in units/s, never negative.
    pub speed: f32,
    /// How much the tyres slide, 0..1.
    pub slip: f32,
    /// Share of the vehicle's weight on the ground: 0 in the air, more than 1 in a landing.
    pub press: f32,
    pub floor: Floor,
    /// 0 = buggy, 1 = tank.
    pub weight: f32,
    /// Axle distance in units: the rear axle meets every joint a little later.
    pub wheelbase: f32,
    /// Share of the tyres that are flat.
    pub flat: f32,
    /// Tracks only: speed difference between the sides, units/s.
    pub turn: f32,
}

impl Default for GroundControls {
    fn default() -> Self {
        Self {
            speed: 0.0,
            slip: 0.0,
            press: 1.0,
            floor: Floor::Hardwood,
            weight: 0.3,
            wheelbase: 3.5,
            flat: 0.0,
            turn: 0.0,
        }
    }
}

/// Speed at which rolling noise reaches its table loudness, units/s.
pub const FULL_SPEED: f32 = 70.0;

/// Slip at which a tyre begins to be heard, and at which it is as loud as it gets.
pub const SLIDES: (f32, f32) = (0.32, 1.0);

/// Share of the way to a new slip after `n` samples. Tyres bite and let go many times a second; to the
/// ear that is one slide, so it goes on for a moment.
pub fn slip_ease(more: bool, n: usize) -> f32 {
    ease(if more { 0.07 } else { 0.32 }, n)
}
