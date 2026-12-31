//! All engines, one for every shell.
//!
//! Real-size motors on purpose: a child hears a big V8 when the toy goes past, not a wind-up motor.

use crate::dsp::{lerp, smoothstep};

/// Loudness (dB) every engine is brought to: standing still without load, what full speed adds and
/// what full load adds. A real engine spans far more; in a game the player must hear it at idle and
/// still hear everything else at full throttle.
const AT_REST: f32 = -28.5;
const SPEED_ADDS: f32 = 5.5;
const LOAD_ADDS: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineId {
    /// Air-cooled boxer twin with a thin pipe: the buggy.
    AirCooledTwin,
    /// Brushless RC motor, clean and high.
    RcBrushless,
    /// Cross-plane V8 with two exhausts.
    MuscleV8,
    /// High-revving turbo straight six.
    TurboSix,
    /// Big V8 with a Roots blower and short open pipes.
    BlownV8,
    /// Old four-cylinder diesel with whining portal axles.
    OffroadDiesel,
    /// Turbo-diesel straight six with stacks.
    HaulerSix,
    /// Turbo-diesel V8 behind a cab, more clatter.
    CabOverV8,
    /// The spring and the tin gears of a wind-up toy.
    Clockwork,
    /// Twelve-cylinder tank diesel.
    TankTwelve,
    /// Forklift traction motors.
    LiftMotors,
    /// Two ducted fans.
    HoverFans,
}

impl EngineId {
    pub const ALL: [Self; 12] = [
        Self::AirCooledTwin,
        Self::RcBrushless,
        Self::MuscleV8,
        Self::TurboSix,
        Self::BlownV8,
        Self::OffroadDiesel,
        Self::HaulerSix,
        Self::CabOverV8,
        Self::Clockwork,
        Self::TankTwelve,
        Self::LiftMotors,
        Self::HoverFans,
    ];

    /// Decibels above or below the common loudness: heavy engines may dominate a little, thin whines
    /// stay back because they tire the ear.
    pub fn trim(self) -> f32 {
        match self {
            Self::AirCooledTwin => -0.5,
            Self::RcBrushless => -1.0,
            Self::MuscleV8 => 0.5,
            Self::TurboSix => -0.5,
            Self::BlownV8 => 1.5,
            Self::OffroadDiesel => 0.0,
            Self::HaulerSix | Self::CabOverV8 => 1.5,
            Self::Clockwork => -1.0,
            Self::TankTwelve => 2.0,
            Self::LiftMotors => -1.5,
            Self::HoverFans => -0.5,
        }
    }
}

impl EngineId {
    /// Folder of its recordings in `engine/`.
    pub fn recording(self) -> &'static str {
        match self {
            Self::AirCooledTwin => "dustmite",
            Self::RcBrushless => "zipline",
            Self::MuscleV8 => "brickhouse",
            Self::TurboSix => "nightshift",
            Self::BlownV8 => "big_gulch",
            Self::OffroadDiesel => "ridgeback",
            Self::HaulerSix => "longhaul",
            Self::CabOverV8 => "slabside",
            Self::Clockwork => "thimble",
            Self::TankTwelve => "bulwark",
            Self::LiftMotors => "forkful",
            Self::HoverFans => "skiff",
        }
    }

    /// Has an exhaust and a gearbox.
    pub fn burns_fuel(self) -> bool {
        !matches!(
            self,
            Self::RcBrushless | Self::LiftMotors | Self::HoverFans | Self::Clockwork
        )
    }

    /// What it should come out at, at this speed and load, both 0..1.
    pub fn loudness(self, rev: f32, load: f32) -> f32 {
        AT_REST + SPEED_ADDS * rev.powf(0.8) + LOAD_ADDS * load + self.trim()
    }

    /// Loudness at a standstill, 0..1: an electric motor that does not turn only hums.
    pub fn standing(self, rev: f32, pull: f32) -> f32 {
        let still = match self {
            Self::RcBrushless | Self::LiftMotors => 0.4,
            Self::Clockwork => 0.5,
            _ => return 1.0,
        };
        lerp(still, 1.0, smoothstep(0.0, 0.12, rev + 0.1 * pull))
    }
}
