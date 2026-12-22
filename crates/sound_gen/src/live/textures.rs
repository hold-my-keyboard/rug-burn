//! The continuous sounds that are not engines or tyres, as data.

use super::noises::*;
use super::tape::TapeSpec;
use super::texture::TextureSpec;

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

    pub fn spec(self) -> &'static TextureSpec {
        match self {
            Self::Torch => &TORCH,
            Self::Fire | Self::OilFire => &FIRE,
            Self::BarrelSpin => &BARREL_SPIN,
            Self::CoilCharge => &COIL_CHARGE,
            Self::CoilHold => &COIL_HOLD,
            Self::SawFlight => &SAW_FLIGHT,
            Self::MissileFlight => &MISSILE_FLIGHT,
            Self::ShellFlight => &SHELL_FLIGHT,
            Self::Boost => &BOOST,
            Self::ShortCircuit | Self::Sputter => &SHORT_CIRCUIT,
            Self::DeskFan => &DESK_FAN,
            Self::RoomTone => &ROOM_TONE,
            Self::Garden => &GARDEN,
            Self::MarbleRoll => &MARBLE_ROLL,
            Self::WoodRoll => &WOOD_ROLL,
            Self::CanRoll | Self::Rattle => &CAN_ROLL,
            Self::BallRoll => &BALL_ROLL,
            Self::Hydraulics => &HYDRAULICS,
            Self::TurretMotor | Self::Servo | Self::Winch => &TURRET_MOTOR,
            Self::Steam | Self::AirCushion => &STEAM,
            Self::Wind => &WIND,
            Self::Scrape | Self::PlasticScrape | Self::PlowScrape => &SCRAPE,
            Self::ZoneHum => &ZONE_HUM,
            Self::ShieldHum => &SHIELD_HUM,
            Self::OverchargeHum => &OVERCHARGE_HUM,
            Self::MissileWarning => &MISSILE_WARNING,
            Self::UnderBedTone | Self::DrawerTone | Self::ClosetTone => &BOX_TONE,
            Self::Clock => &CLOCK,
            Self::Lamp => &LAMP,
            Self::PadHum => &PAD_HUM,
            Self::BoosterHum => &BOOSTER_HUM,
            Self::Turntable => &TURNTABLE,
        }
    }

    /// The recording that plays instead, if it exists: name, loudness in dB, and how far it follows
    /// the pitch. Sounds that must follow a value over a wide range stay synthetic.
    pub fn tape(self) -> Option<TapeSpec> {
        let (name, level, follow) = match self {
            Self::Torch => ("weapon/torch_loop", -17.5, 0.5),
            Self::Fire => ("fire/burn", -21.0, 0.3),
            Self::OilFire => ("weapon/fire_loop", -20.0, 0.3),
            Self::BarrelSpin => ("weapon/gatling_spin", -20.5, 1.0),
            Self::CoilHold => ("weapon/rail_hold", -24.0, 1.0),
            Self::SawFlight => ("weapon/saw_loop", -18.0, 1.0),
            Self::MissileFlight => ("weapon/missile_loop", -17.5, 0.8),
            Self::ShellFlight => ("weapon/shell_whistle", -24.0, 1.0),
            Self::Boost => ("boost/loop", -18.0, 0.6),
            Self::ShortCircuit => ("weapon/emp_fizzle", -21.0, 0.4),
            Self::DeskFan => ("place/fan", -23.0, 0.4),
            Self::RoomTone => ("place/room", -34.0, 0.0),
            Self::Garden => ("place/garden", -27.0, 0.0),
            Self::MarbleRoll => ("prop/marble_roll", -22.0, 0.8),
            Self::WoodRoll => ("prop/pencil_roll", -24.0, 0.8),
            Self::Hydraulics => ("hydraulics/loop", -21.0, 0.8),
            Self::TurretMotor => ("weapon/turret", -21.0, 0.8),
            Self::Servo => ("weapon/sentry_servo", -22.0, 0.8),
            Self::Steam => ("engine/steam", -20.0, 0.3),
            Self::Scrape => ("scrape/metal", -20.0, 0.5),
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
            Self::Rattle => ("engine/rattle", -24.0, 0.4),
            Self::Sputter => ("engine/sputter", -21.0, 0.6),
            Self::AirCushion => ("roll/air_cushion", -24.0, 0.3),
            Self::Winch => ("hydraulics/winch", -23.0, 0.7),
            Self::CoilCharge | Self::CanRoll | Self::BallRoll | Self::Wind | Self::ZoneHum => {
                return None;
            }
        };
        Some(TapeSpec {
            name,
            level,
            follow,
        })
    }
}
