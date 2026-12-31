//! The continuous sounds that are not engines or tyres, as data.

use super::tape::TapeSpec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureControls {
    pub intensity: f32,
    /// Speed ratio of everything that turns, 1 = as in the table.
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureId {
    /// The torch burning.
    Torch,
    /// A vehicle on fire.
    Fire,
    /// A burning puddle.
    OilFire,
    /// Gatling barrels turning. Pitch = barrel speed.
    BarrelSpin,
    /// Rail coil charging. Pitch rises with the charge.
    CoilCharge,
    /// The coil fully charged, waiting.
    CoilHold,
    /// A saw blade in flight.
    SawFlight,
    MissileFlight,
    /// A heavy shell going past.
    ShellFlight,
    /// Nitro behind the car.
    Boost,
    /// Short-circuits while the electronics are out.
    ShortCircuit,
    /// The oscillating desk fan.
    DeskFan,
    /// Air in the room, always there.
    RoomTone,
    /// Outside, through the open window.
    Garden,
    MarbleRoll,
    WoodRoll,
    CanRoll,
    BallRoll,
    /// Forklift mast and grapple arm.
    Hydraulics,
    /// Tank turret turning.
    TurretMotor,
    /// The small motor of a sentry or of a light gun mount.
    Servo,
    /// Steam from an overheated engine.
    Steam,
    /// Air rushing past at speed and in jumps.
    Wind,
    /// Sheet metal grinding along something hard.
    Scrape,
    /// A plastic body sliding on its side.
    PlasticScrape,
    /// The blade of a plow on the floor.
    PlowScrape,
    /// The capture zone.
    ZoneHum,
    ShieldHum,
    /// Too much power in the weapons.
    OverchargeHum,
    /// A missile is on its way to the player.
    MissileWarning,
    /// The air below the bed.
    UnderBedTone,
    DrawerTone,
    ClosetTone,
    /// The alarm clock on the nightstand.
    Clock,
    /// The desk lamp over the workbench.
    Lamp,
    /// A pickup waiting on its pad.
    PadHum,
    /// A booster pad waiting for somebody.
    BoosterHum,
    /// The turntable of the garage. Pitch = how fast it turns.
    Turntable,
    /// Loose parts on a car that was hit too often.
    Rattle,
    /// A motor that is about to give up.
    Sputter,
    /// The air a hovering car rides on.
    AirCushion,
    /// The cable of a grapple.
    Winch,
}

impl TextureId {
    pub const ALL: [Self; 42] = [
        Self::Torch,
        Self::Fire,
        Self::OilFire,
        Self::BarrelSpin,
        Self::CoilCharge,
        Self::CoilHold,
        Self::SawFlight,
        Self::MissileFlight,
        Self::ShellFlight,
        Self::Boost,
        Self::ShortCircuit,
        Self::DeskFan,
        Self::RoomTone,
        Self::Garden,
        Self::MarbleRoll,
        Self::WoodRoll,
        Self::CanRoll,
        Self::BallRoll,
        Self::Hydraulics,
        Self::TurretMotor,
        Self::Servo,
        Self::Steam,
        Self::Wind,
        Self::Scrape,
        Self::PlasticScrape,
        Self::PlowScrape,
        Self::ZoneHum,
        Self::ShieldHum,
        Self::OverchargeHum,
        Self::MissileWarning,
        Self::UnderBedTone,
        Self::DrawerTone,
        Self::ClosetTone,
        Self::Clock,
        Self::Lamp,
        Self::PadHum,
        Self::BoosterHum,
        Self::Turntable,
        Self::Rattle,
        Self::Sputter,
        Self::AirCushion,
        Self::Winch,
    ];

    /// Its recording: name, loudness in dB, and how far it follows the pitch.
    pub fn tape(self) -> TapeSpec {
        let (name, level, follow) = match self {
            Self::Torch => ("weapon/torch_loop", -17.5, 0.5),
            Self::Fire => ("fire/burn", -21.0, 0.3),
            Self::OilFire => ("weapon/fire_loop", -20.0, 0.3),
            Self::BarrelSpin => ("weapon/gatling_spin", -20.5, 1.0),
            Self::CoilHold => ("weapon/rail_hold", -24.0, 1.0),
            Self::SawFlight => ("weapon/saw_loop", -18.0, 1.0),
            Self::MissileFlight => ("weapon/missile_loop", -17.5, 0.8),
            Self::ShellFlight => ("weapon/shell_whistle", -24.0, 1.0),
            Self::Boost => ("boost/loop", -24.0, 0.6),
            Self::ShortCircuit => ("weapon/emp_fizzle", -21.0, 0.4),
            Self::DeskFan => ("place/fan", -23.0, 0.4),
            Self::RoomTone => ("place/room", -34.0, 0.0),
            Self::Garden => ("place/garden", -27.0, 0.0),
            Self::MarbleRoll => ("prop/marble_roll", -22.0, 0.8),
            Self::WoodRoll => ("prop/pencil_roll", -24.0, 0.8),
            Self::Hydraulics => ("hydraulics/loop", -21.0, 0.8),
            Self::TurretMotor => ("weapon/turret", -21.0, 0.8),
            Self::Servo => ("weapon/sentry_servo", -22.0, 0.8),
            Self::Steam => ("engine/steam", -23.0, 0.3),
            Self::Scrape => ("scrape/metal", -22.5, 0.5),
            Self::PlasticScrape => ("scrape/plastic", -21.0, 0.5),
            Self::PlowScrape => ("weapon/plow_scrape", -19.0, 0.6),
            Self::ShieldHum => ("game/shield_loop", -25.0, 0.8),
            Self::OverchargeHum => ("game/overcharge_loop", -24.0, 0.8),
            Self::MissileWarning => ("weapon/missile_warning", -23.0, 0.5),
            Self::UnderBedTone => ("place/under_bed", -36.0, 0.0),
            Self::DrawerTone => ("place/drawer", -38.0, 0.0),
            Self::ClosetTone => ("place/closet", -38.0, 0.0),
            Self::Clock => ("place/clock", -32.0, 0.0),
            Self::Lamp => ("place/lamp", -42.0, 0.0),
            Self::PadHum => ("game/pad_hum", -33.0, 0.5),
            Self::BoosterHum => ("game/booster_hum", -30.0, 0.5),
            Self::Turntable => ("ui/turntable", -34.0, 0.7),
            Self::Rattle => ("engine/rattle", -26.0, 0.4),
            Self::Sputter => ("engine/sputter", -24.0, 0.6),
            Self::AirCushion => ("roll/air_cushion", -24.0, 0.3),
            Self::Winch => ("hydraulics/winch", -23.0, 0.7),
            Self::CoilCharge => ("weapon/rail_charge", -23.0, 1.0),
            Self::CanRoll => ("prop/can_roll", -23.0, 0.8),
            Self::BallRoll => ("prop/ball_roll", -24.0, 0.8),
            Self::Wind => ("roll/wind", -23.0, 0.5),
            Self::ZoneHum => ("game/zone_hum", -26.0, 0.5),
        };
        TapeSpec {
            name,
            level,
            follow,
        }
    }
}
