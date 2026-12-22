//! All engines, one per shell and one in the garden, as data.
//!
//! Real-size numbers on purpose: a child hears a big V8 when the toy goes past, not a wind-up motor.

use super::Instrument;
use super::combustion::{Combustion, CombustionEngine};
use super::electric::{Electric, ElectricDrive};
use super::levels::LevelGrid;
use super::windup::WindUp;
use crate::dsp::{lerp, smoothstep};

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
    /// Somebody mows the lawn outside: one cylinder, far away.
    Mower,
}

impl EngineId {
    pub const ALL: [Self; 13] = [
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
        Self::Mower,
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
            Self::Mower => 0.0,
        }
    }
}

impl EngineId {
    /// Folder of its recordings in `engine/`.
    pub fn recording(self) -> Option<&'static str> {
        Some(match self {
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
            Self::Mower => return None,
        })
    }

    /// Has an exhaust and a gearbox.
    pub fn burns_fuel(self) -> bool {
        self.fuel().is_some()
    }

    fn fuel(self) -> Option<&'static Combustion> {
        Some(match self {
            Self::AirCooledTwin => &AIR_COOLED_TWIN,
            Self::MuscleV8 => &MUSCLE_V8,
            Self::TurboSix => &TURBO_SIX,
            Self::BlownV8 => &BLOWN_V8,
            Self::OffroadDiesel => &OFFROAD_DIESEL,
            Self::HaulerSix => &HAULER_SIX,
            Self::CabOverV8 => &CAB_OVER_V8,
            Self::TankTwelve => &TANK_TWELVE,
            Self::Mower => &MOWER,
            Self::RcBrushless | Self::LiftMotors | Self::HoverFans | Self::Clockwork => {
                return None;
            }
        })
    }

    /// The speed, 0..1, at which this engine fires `hz` times a second. `None` for motors that do not
    /// fire.
    pub fn rev_at(self, hz: f32) -> Option<f32> {
        let spec = self.fuel()?;
        let rpm = hz * 120.0 / spec.firing.len().max(1) as f32;
        Some((rpm - spec.idle) / (spec.redline - spec.idle))
    }

    /// How much of the synthesised engine is mixed under a recorded one. Motors without exhaust have
    /// nothing to add that would fit the recording.
    pub fn underlay(self) -> f32 {
        if self.fuel().is_some() { 0.38 } else { 0.0 }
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

/// Builds an engine at rest.
pub fn build(id: EngineId, levels: LevelGrid, seed: u32) -> Box<dyn Instrument> {
    if let Some(spec) = id.fuel() {
        return Box::new(CombustionEngine::new(spec, levels, seed));
    }
    match id {
        EngineId::Clockwork => Box::new(WindUp::new(levels, seed)),
        EngineId::LiftMotors => Box::new(ElectricDrive::new(&LIFT_MOTORS, levels, seed)),
        EngineId::HoverFans => Box::new(ElectricDrive::new(&HOVER_FANS, levels, seed)),
        _ => Box::new(ElectricDrive::new(&RC_BRUSHLESS, levels, seed)),
    }
}

/// Every 90 degrees, but each bank gets its puffs unevenly: the V8 burble.
const CROSS_PLANE_V8: &[(f32, usize)] = &[
    (0.0, 0),
    (0.125, 1),
    (0.25, 1),
    (0.375, 0),
    (0.5, 1),
    (0.625, 0),
    (0.75, 0),
    (0.875, 1),
];
/// Two opposed cylinders, one bang per turn, left and right in turn.
const TWIN: &[(f32, usize)] = &[(0.0, 0), (0.5, 1)];
const FOUR: &[(f32, usize)] = &[(0.0, 0), (0.25, 1), (0.5, 1), (0.75, 0)];
const SIX: &[(f32, usize)] = &[
    (0.0, 0),
    (0.166_67, 1),
    (0.333_33, 0),
    (0.5, 1),
    (0.666_67, 0),
    (0.833_33, 1),
];
const TWELVE: &[(f32, usize)] = &[
    (0.0, 0),
    (0.083_33, 1),
    (0.166_67, 0),
    (0.25, 1),
    (0.333_33, 0),
    (0.416_67, 1),
    (0.5, 0),
    (0.583_33, 1),
    (0.666_67, 0),
    (0.75, 1),
    (0.833_33, 0),
    (0.916_67, 1),
];

static MUSCLE_V8: Combustion = Combustion {
    idle: 740.0,
    redline: 5900.0,
    firing: CROSS_PLANE_V8,
    header: [0.85, 0.98],
    tail: [2.6, 3.05],
    reflect: [0.45, 0.62],
    pipe_hz: 7000.0,
    bark: 1.0,
    banks: [1.0, 0.68],
    muffler_hz: 3400.0,
    open: 0.42,
    lope: 0.45,
    gas: 0.55,
    grit: 1.4,
    formants: [(95.0, 1.0, 1.4), (420.0, 0.9, 1.7), (1900.0, 0.8, 1.9)],
    intake: (290.0, 1.3, 0.9),
    clatter: 0.16,
    turbo: 0.0,
    blower: 0.0,
    pops: 0.05,
    jake: 0.0,
    gears: 0.3,
};

static BLOWN_V8: Combustion = Combustion {
    idle: 800.0,
    redline: 5100.0,
    firing: CROSS_PLANE_V8,
    header: [0.60, 0.72],
    tail: [1.35, 1.60],
    reflect: [0.50, 0.55],
    pipe_hz: 8000.0,
    bark: 1.3,
    banks: [1.0, 0.8],
    muffler_hz: 5200.0,
    open: 0.70,
    lope: 0.60,
    gas: 0.60,
    grit: 1.9,
    formants: [(75.0, 1.0, 1.5), (330.0, 0.9, 1.6), (1700.0, 0.8, 1.8)],
    intake: (230.0, 1.2, 0.8),
    clatter: 0.18,
    turbo: 0.0,
    blower: 1.0,
    pops: 0.05,
    jake: 0.0,
    gears: 0.4,
};

static AIR_COOLED_TWIN: Combustion = Combustion {
    idle: 980.0,
    redline: 6200.0,
    firing: TWIN,
    header: [0.38, 0.46],
    tail: [0.72, 0.80],
    reflect: [0.50, 0.55],
    pipe_hz: 7000.0,
    bark: 1.1,
    banks: [1.0, 0.75],
    muffler_hz: 3600.0,
    open: 0.55,
    lope: 0.50,
    gas: 0.50,
    grit: 1.6,
    formants: [(150.0, 1.0, 1.4), (640.0, 1.2, 1.8), (2300.0, 0.9, 1.8)],
    intake: (480.0, 1.4, 0.6),
    clatter: 0.45,
    turbo: 0.0,
    blower: 0.0,
    pops: 0.09,
    jake: 0.0,
    gears: 0.6,
};

static TURBO_SIX: Combustion = Combustion {
    idle: 900.0,
    redline: 7900.0,
    firing: SIX,
    header: [0.50, 0.55],
    tail: [2.05, 2.15],
    reflect: [0.50, 0.55],
    pipe_hz: 9000.0,
    bark: 0.9,
    banks: [1.0, 0.86],
    muffler_hz: 4600.0,
    open: 0.45,
    lope: 0.18,
    gas: 0.55,
    grit: 2.1,
    formants: [(170.0, 1.0, 1.3), (720.0, 1.1, 1.6), (2600.0, 0.9, 1.8)],
    intake: (420.0, 1.4, 0.8),
    clatter: 0.12,
    turbo: 1.0,
    blower: 0.0,
    pops: 0.07,
    jake: 0.0,
    gears: 0.4,
};

static OFFROAD_DIESEL: Combustion = Combustion {
    idle: 720.0,
    redline: 3900.0,
    firing: FOUR,
    header: [0.60, 0.70],
    tail: [1.9, 2.1],
    reflect: [0.48, 0.58],
    pipe_hz: 5600.0,
    bark: 0.8,
    banks: [1.0, 0.85],
    muffler_hz: 2700.0,
    open: 0.36,
    lope: 0.30,
    gas: 0.50,
    grit: 1.2,
    formants: [(105.0, 1.0, 1.5), (420.0, 1.0, 1.8), (1800.0, 0.8, 1.7)],
    intake: (250.0, 1.4, 0.6),
    clatter: 0.85,
    turbo: 0.45,
    blower: 0.0,
    pops: 0.0,
    jake: 0.0,
    gears: 1.0,
};

static HAULER_SIX: Combustion = Combustion {
    idle: 560.0,
    redline: 2300.0,
    firing: SIX,
    header: [0.90, 1.02],
    tail: [3.2, 3.5],
    reflect: [0.50, 0.60],
    pipe_hz: 5600.0,
    bark: 0.9,
    banks: [1.0, 0.82],
    muffler_hz: 2900.0,
    open: 0.50,
    lope: 0.18,
    gas: 0.55,
    grit: 1.2,
    formants: [(75.0, 1.0, 1.5), (300.0, 0.9, 1.9), (1500.0, 0.8, 1.8)],
    intake: (160.0, 1.2, 0.5),
    clatter: 1.0,
    turbo: 0.9,
    blower: 0.0,
    pops: 0.0,
    jake: 1.0,
    gears: 0.7,
};

static CAB_OVER_V8: Combustion = Combustion {
    idle: 650.0,
    redline: 2900.0,
    firing: CROSS_PLANE_V8,
    header: [0.60, 0.66],
    tail: [1.75, 1.95],
    reflect: [0.50, 0.55],
    pipe_hz: 5600.0,
    bark: 0.8,
    banks: [1.0, 0.9],
    muffler_hz: 2600.0,
    open: 0.40,
    lope: 0.15,
    gas: 0.50,
    grit: 1.0,
    formants: [(85.0, 1.0, 1.5), (360.0, 1.0, 1.8), (1700.0, 0.8, 1.8)],
    intake: (200.0, 1.3, 0.5),
    clatter: 1.3,
    turbo: 1.2,
    blower: 0.0,
    pops: 0.0,
    jake: 0.6,
    gears: 0.6,
};

static TANK_TWELVE: Combustion = Combustion {
    idle: 520.0,
    redline: 2600.0,
    firing: TWELVE,
    header: [0.80, 0.92],
    tail: [1.4, 1.65],
    reflect: [0.50, 0.55],
    pipe_hz: 5200.0,
    bark: 1.0,
    banks: [1.0, 0.8],
    muffler_hz: 2400.0,
    open: 0.46,
    lope: 0.30,
    gas: 0.60,
    grit: 1.3,
    formants: [(60.0, 1.0, 1.7), (240.0, 0.9, 1.9), (1200.0, 0.8, 1.8)],
    intake: (150.0, 1.2, 0.6),
    clatter: 0.8,
    turbo: 0.8,
    blower: 0.0,
    pops: 0.0,
    jake: 0.0,
    gears: 1.0,
};

static MOWER: Combustion = Combustion {
    idle: 1500.0,
    redline: 3300.0,
    firing: &[(0.0, 0)],
    header: [0.10, 0.10],
    tail: [0.28, 0.28],
    reflect: [0.40, 0.50],
    pipe_hz: 3000.0,
    bark: 0.4,
    banks: [1.0, 0.0],
    muffler_hz: 1500.0,
    open: 0.25,
    lope: 0.20,
    gas: 0.30,
    grit: 0.8,
    formants: [(210.0, 1.0, 1.6), (520.0, 1.2, 1.3), (1400.0, 1.0, 1.1)],
    intake: (380.0, 1.2, 0.4),
    clatter: 0.2,
    turbo: 0.0,
    blower: 0.0,
    pops: 0.0,
    jake: 0.0,
    gears: 0.0,
};

static RC_BRUSHLESS: Electric = Electric {
    rest_hz: 0.0,
    top_hz: 410.0,
    partials: &[
        (1.0, 0.22, 0.2),
        (2.0, 0.40, 0.2),
        (4.0, 0.55, 0.5),
        (7.0, 0.24, 0.5),
        (8.0, 0.22, 0.6),
        (11.0, 0.32, 0.4),
        (10.75, 0.10, 0.4),
        (11.25, 0.10, 0.4),
        (22.0, 0.08, 0.5),
    ],
    twin: 0.0,
    reduction: 8.5,
    wobble: 0.12,
    brush: 0.16,
    pwm_hz: 2000.0,
    pwm: 0.13,
    air: 0.10,
    air_hz: 1400.0,
    skirt_hz: 0.0,
    formants: [(900.0, 1.5, 1.6), (2700.0, 1.6, 1.3), (6500.0, 1.0, 0.7)],
    grit: 0.6,
    servo: 0.16,
};

static LIFT_MOTORS: Electric = Electric {
    rest_hz: 0.0,
    top_hz: 74.0,
    partials: &[
        (1.0, 0.25, 0.0),
        (2.0, 0.35, 0.2),
        (6.0, 0.60, 0.5),
        (12.0, 0.45, 0.6),
        (18.0, 0.24, 0.7),
        (24.0, 0.16, 0.8),
        (11.0, 0.30, 0.2),
        (36.0, 0.08, 0.7),
    ],
    twin: 0.013,
    reduction: 24.0,
    wobble: 0.30,
    brush: 0.12,
    pwm_hz: 1000.0,
    pwm: 0.14,
    air: 0.0,
    air_hz: 500.0,
    skirt_hz: 0.0,
    formants: [(240.0, 1.3, 1.6), (700.0, 1.2, 1.3), (1900.0, 1.0, 1.0)],
    grit: 0.5,
    servo: 0.06,
};

static HOVER_FANS: Electric = Electric {
    rest_hz: 40.0,
    top_hz: 118.0,
    partials: &[
        (1.0, 0.16, 0.1),
        (5.0, 0.42, 0.2),
        (10.0, 0.28, 0.3),
        (15.0, 0.16, 0.3),
        (20.0, 0.08, 0.3),
        (23.0, 0.14, 0.4),
    ],
    twin: 0.021,
    reduction: 5.0,
    wobble: 0.10,
    brush: 0.0,
    pwm_hz: 0.0,
    pwm: 0.0,
    air: 1.1,
    air_hz: 850.0,
    skirt_hz: 24.0,
    formants: [(180.0, 1.0, 1.7), (620.0, 1.0, 1.2), (2400.0, 1.0, 1.0)],
    grit: 0.5,
    servo: 0.05,
};
