//! Every short sound of the game, by name, with its place in the mix.
//!
//! The table below is the mix: loudness, reach and importance of everything next to each other. When
//! `assets/audio/` has a recording of the name, that one is played, brought to the loudness given
//! here. Without one, the recipe in the last column makes the sound in code. A sound with 0 takes has
//! no recipe: it is an extra that is only heard when somebody recorded it.

mod band;
mod blasts;
mod kit;
mod knocks;
mod nature;
mod signals;

use super::dsp::buf::{fade_out, remove_dc};
use super::dsp::filter::highpass;
use super::dsp::rng::Rng;
use super::dsp::{loudness, secs};
use super::mix::{Blast, Group, Sample};
pub use band::Tune;
use blasts as b;
use knocks as k;
use nature as n;
use signals as s;

/// Everything the mixer has to know about a sound.
pub struct Card {
    /// Name of the recording in `assets/audio/manifest.ron`.
    pub name: &'static str,
    pub group: Group,
    /// Loudness within `reach`, in dB (loudest eighth of a second, weighted like the ear).
    pub level: f32,
    /// Distance in units up to which it is at full loudness. Big sounds carry further.
    pub reach: f32,
    /// 0 = nobody misses it, 9 = must be heard.
    pub priority: u8,
    /// Shortest time in seconds between two of them at the same place.
    pub gap: f32,
    /// Random detune of every play, as a share of the pitch.
    pub wander: f32,
    /// How much of the room it stirs up, 1 = like everything else.
    pub wet: f32,
    /// Versions the recipe makes. 0 = heard only when there is a recording.
    pub takes: u32,
    make: fn(&mut Rng) -> Vec<f32>,
}

impl Card {
    /// Belongs to the screen, not to the room.
    pub fn ui(&self) -> bool {
        !self.group.in_the_room()
    }
}

macro_rules! sounds {
    ($($id:ident $name:literal $group:ident $level:literal $reach:literal $priority:literal
       $gap:literal $wander:literal $wet:literal $takes:literal $make:path;)*) => {
        /// A short sound.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Sfx { $($id,)* }

        impl Sfx {
            pub const ALL: &'static [Self] = &[$(Self::$id,)*];
        }

        static CARDS: [Card; Sfx::ALL.len()] = [$(Card {
            name: $name,
            group: Group::$group,
            level: $level,
            reach: $reach,
            priority: $priority,
            gap: $gap,
            wander: $wander,
            wet: $wet,
            takes: $takes,
            make: $make,
        },)*];
    };
}

sounds! {
//  id              recording                  group      level  reach pri  gap  wander wet takes recipe
    GatlingShot     "weapon/gatling_shot"      Sfx       -21.0   21.0  4  0.020  0.04  0.8   6    b::gatling_shot;
    GatlingUp       "weapon/gatling_up"        Sfx       -27.0   18.0  2  0.400  0.02  0.6   0    none;
    GatlingDown     "weapon/gatling_down"      Sfx       -28.0   18.0  1  0.400  0.02  0.6   0    none;
    NailHard        "weapon/nail_hard"         Sfx       -26.0   20.0  2  0.030  0.10  1.0   5    k::wood_light;
    NailVehicle     "weapon/nail_vehicle"      Sfx       -24.0   18.0  3  0.030  0.10  0.9   6    k::metal_light;
    NailPlastic     "weapon/nail_plastic"      Sfx       -26.0   18.0  2  0.040  0.10  0.9   5    k::plastic_light;
    NailSoft        "weapon/nail_soft"         Sfx       -29.0   16.0  1  0.050  0.10  0.5   4    k::fabric_light;
    Casing          "weapon/casing"            Sfx       -39.0   14.0  0  0.090  0.08  0.6   4    b::casing;
    CannonShot      "weapon/cannon_shot"       Sfx       -10.0   30.0  7  0.050  0.03  1.6   3    b::cannon_shot;
    CannonTail      "weapon/cannon_tail"       Sfx       -26.0   41.0  3  0.300  0.03  1.0   0    none;
    CannonReload    "weapon/cannon_reload"     Sfx       -27.0   16.0  2  0.200  0.03  0.8   2    b::cannon_reload;
    RailShot        "weapon/rail_shot"         Sfx       -10.5   30.0  7  0.050  0.02  1.5   3    b::rail_shot;
    RailArc         "weapon/rail_arc"          Sfx       -24.0   18.0  2  0.080  0.06  0.8   4    b::rail_arc;
    RailImpact      "weapon/rail_impact"       Sfx       -18.0   23.0  4  0.050  0.05  1.1   4    b::rail_arc;
    RailFizzle      "weapon/rail_fizzle"       Sfx       -23.0   20.0  3  0.200  0.03  0.8   0    none;
    TorchStart      "weapon/torch_start"       Sfx       -19.0   21.0  3  0.200  0.04  0.8   2    b::torch_start;
    TorchEnd        "weapon/torch_end"         Sfx       -25.0   20.0  1  0.200  0.04  0.8   2    b::torch_end;
    TorchSizzle     "weapon/torch_sizzle"      Sfx       -24.0   18.0  1  0.280  0.07  0.6   0    none;
    SawShot         "weapon/saw_shot"          Sfx       -15.0   24.0  5  0.050  0.03  1.2   3    b::saw_shot;
    SawBounce       "weapon/saw_bounce"        Sfx       -19.0   23.0  4  0.050  0.05  1.2   4    b::saw_bounce;
    SawBite         "weapon/saw_bite"          Sfx       -15.0   23.0  5  0.080  0.05  0.8   3    b::saw_bite;
    MissileLock     "weapon/missile_lock"      Ui        -23.0   20.0  7  0.150  0.00  0.0   1    b::missile_lock;
    MissileSeek     "weapon/missile_seek"      Ui        -29.0   20.0  5  0.050  0.00  0.0   0    none;
    MissileLaunch   "weapon/missile_launch"    Sfx       -13.0   27.0  6  0.060  0.04  1.3   3    b::missile_launch;
    MissileBang     "weapon/missile_bang"      Sfx       -10.0   33.0  8  0.060  0.04  1.5   3    b::explosion_medium;
    MineDrop        "weapon/mine_drop"         Sfx       -22.0   20.0  3  0.100  0.05  0.8   3    b::mine_drop;
    MineArm         "weapon/mine_arm"          Sfx       -26.0   20.0  3  0.100  0.00  0.8   1    b::mine_arm;
    MineBeep        "weapon/mine_beep"         Sfx       -25.0   22.0  5  0.060  0.00  0.8   1    b::mine_beep;
    MineBang        "weapon/mine_bang"         Sfx        -9.5   33.0  8  0.060  0.04  1.6   3    b::explosion_medium;
    GlueShot        "weapon/glue_shot"         Sfx       -17.0   21.0  4  0.080  0.05  0.8   3    b::glue_shot;
    GlueSplat       "weapon/glue_splat"        Sfx       -18.0   22.0  3  0.060  0.06  0.9   4    b::glue_splat;
    OilShot         "weapon/oil_shot"          Sfx       -19.0   20.0  3  0.100  0.05  0.8   3    b::oil_shot;
    OilSplat        "weapon/oil_splat"         Sfx       -21.0   21.0  2  0.060  0.06  0.9   4    b::oil_splat;
    OilIgnite       "weapon/oil_ignite"        Sfx       -13.5   26.0  5  0.200  0.04  1.2   3    b::oil_ignite;
    EmpCharge       "weapon/emp_charge"        Sfx       -21.0   21.0  5  0.200  0.02  0.8   1    b::emp_charge;
    EmpPulse        "weapon/emp_pulse"         Sfx        -9.5   37.0  8  0.100  0.02  1.3   2    b::emp_pulse;
    EmpSpark        "weapon/emp_spark"         Sfx       -23.0   20.0  2  0.080  0.06  0.8   4    b::rail_arc;
    PlowThrust      "weapon/plow_thrust"       Sfx       -15.0   23.0  5  0.200  0.04  1.0   2    s::booster;
    PlowSlam        "weapon/plow_slam"         Sfx       -11.0   26.0  6  0.120  0.04  1.2   3    b::plow_slam;
    SentryUnfold    "weapon/sentry_unfold"     Sfx       -17.0   22.0  4  0.200  0.02  0.9   2    b::sentry_unfold;
    SentryShot      "weapon/sentry_shot"       Sfx       -23.0   21.0  3  0.030  0.05  0.8   4    b::sentry_shot;
    SentryAlert     "weapon/sentry_alert"      Sfx       -24.0   21.0  3  0.600  0.02  0.7   0    none;
    SentryExpire    "weapon/sentry_expire"     Sfx       -22.0   22.0  3  0.400  0.02  0.9   0    none;
    WeaponEmpty     "weapon/empty"             Ui        -27.0   20.0  6  0.120  0.04  0.0   2    s::ui_back;
    WeaponReady     "weapon/ready"             Ui        -29.0   20.0  4  0.300  0.02  0.0   0    none;
    WeaponOverheat  "weapon/overheat"          Sfx       -17.0   21.0  6  0.600  0.02  0.7   0    none;

    ExplosionSmall  "explosion/small"          Sfx       -13.0   27.0  6  0.050  0.05  1.4   3    b::explosion_small;
    ExplosionMedium "explosion/medium"         Sfx        -9.5   33.0  8  0.060  0.04  1.6   4    b::explosion_medium;
    ExplosionLarge  "explosion/large"          Sfx        -7.0   39.0  9  0.080  0.03  1.7   3    b::explosion_large;
    ExplosionSub    "explosion/sub"            Sfx       -17.0   41.0  5  0.120  0.03  0.4   0    none;
    Debris          "explosion/debris"         Sfx       -25.0   26.0  2  0.150  0.07  1.0   0    none;
    Ignite          "fire/ignite"              Sfx       -16.0   23.0  5  0.200  0.05  0.9   3    b::oil_ignite;
    FireOut         "fire/out"                 Sfx       -26.0   18.0  1  0.300  0.05  0.6   0    none;

    MetalLight      "hit/metal_light"          Sfx       -24.0   18.0  3  0.030  0.10  0.9   6    k::metal_light;
    MetalHeavy      "hit/metal_heavy"          Sfx       -12.5   25.0  6  0.090  0.06  1.2   5    k::metal_heavy;
    PlasticLight    "hit/plastic_light"        Sfx       -26.0   18.0  2  0.040  0.10  0.9   5    k::plastic_light;
    PlasticHeavy    "hit/plastic_heavy"        Sfx       -16.0   23.0  4  0.090  0.07  1.1   4    k::plastic_heavy;
    WoodLight       "hit/wood_light"           Sfx       -26.0   20.0  2  0.040  0.10  1.0   5    k::wood_light;
    WoodHeavy       "hit/wood_heavy"           Sfx       -16.0   24.0  4  0.090  0.07  1.2   4    k::wood_heavy;
    GlassLight      "hit/glass_light"          Sfx       -27.0   20.0  2  0.040  0.10  1.0   5    k::glass_light;
    GlassHeavy      "hit/glass_heavy"          Sfx       -18.0   23.0  4  0.090  0.06  1.1   4    k::glass_heavy;
    FabricLight     "hit/fabric_light"         Sfx       -29.0   16.0  1  0.050  0.10  0.5   4    k::fabric_light;
    FabricHeavy     "hit/fabric_heavy"         Sfx       -18.0   22.0  3  0.090  0.07  0.6   3    k::fabric_heavy;
    TinLight        "hit/tin_light"            Sfx       -26.0   20.0  2  0.050  0.08  1.0   4    k::tin_light;
    TinHeavy        "hit/tin_heavy"            Sfx       -16.0   24.0  4  0.090  0.06  1.1   3    k::tin_heavy;
    CardboardLight  "hit/cardboard_light"      Sfx       -27.0   18.0  2  0.050  0.09  0.8   4    k::cardboard_light;
    CardboardHeavy  "hit/cardboard_heavy"      Sfx       -17.0   23.0  4  0.090  0.06  1.0   3    k::cardboard_heavy;
    BookLight       "hit/book_light"           Sfx       -26.0   18.0  2  0.060  0.08  1.0   3    k::book_light;
    BookHeavy       "hit/book_heavy"           Sfx       -16.0   25.0  4  0.120  0.06  1.2   3    k::book_heavy;
    BrickLight      "hit/brick_light"          Sfx       -28.0   18.0  2  0.030  0.10  0.9   5    k::brick_light;
    BrickHeavy      "hit/brick_heavy"          Sfx       -16.0   24.0  5  0.120  0.05  1.1   3    k::brick_heavy;
    BlockLight      "hit/block_light"          Sfx       -26.0   20.0  2  0.040  0.10  1.0   5    k::wood_light;
    PencilLight     "hit/pencil_light"         Sfx       -29.0   18.0  1  0.040  0.10  0.9   5    k::wood_light;
    DominoLight     "hit/domino_light"         Sfx       -28.0   18.0  2  0.030  0.10  0.9   5    k::wood_light;
    BallLight       "hit/ball_light"           Sfx       -26.0   20.0  2  0.060  0.08  0.8   4    k::fabric_light;
    Ricochet        "hit/ricochet"             Sfx       -29.0   20.0  2  0.120  0.12  1.2   5    k::ricochet;
    ArmorDull       "hit/armor"                Sfx       -20.0   18.0  5  0.050  0.08  0.5   4    k::armor_dull;
    HitMarker       "hit/marker"               Ui        -28.0   20.0  6  0.045  0.02  0.0   3    k::hit_marker;
    HitMarkerHeavy  "hit/marker_heavy"         Ui        -25.0   20.0  7  0.060  0.02  0.0   2    k::hit_marker;
    HitKill         "hit/kill"                 Ui        -20.0   20.0  9  0.200  0.00  0.0   2    k::hit_kill;

    Wreck           "wreck/big"                Sfx        -7.0   39.0  9  0.100  0.03  1.6   3    k::wreck;
    Crush           "wreck/crush"              Sfx       -10.0   31.0  8  0.200  0.03  1.2   3    k::crush;
    PartTear        "wreck/part_tear"          Sfx       -16.0   23.0  5  0.080  0.06  1.0   3    k::part_tear;
    PartBounce      "wreck/part_bounce"        Sfx       -23.0   22.0  2  0.100  0.08  1.0   4    k::part_bounce;
    Hubcap          "wreck/hubcap"             Sfx       -25.0   22.0  2  0.400  0.05  1.0   0    none;
    Screws          "wreck/screws"             Sfx       -27.0   20.0  1  0.150  0.07  0.9   0    none;
    WreckGlass      "wreck/glass"              Sfx       -24.0   22.0  2  0.150  0.06  1.0   0    none;
    BlockBreak      "prop/letter_block_break"  Sfx       -15.0   24.0  4  0.090  0.06  1.2   3    k::wood_heavy;
    BrickBreak      "prop/brick_break"         Sfx       -15.0   24.0  4  0.090  0.06  1.1   3    k::brick_heavy;
    MarbleBreak     "prop/marble_break"        Sfx       -18.0   23.0  4  0.090  0.06  1.1   4    k::glass_heavy;
    PencilBreak     "prop/pencil_break"        Sfx       -17.0   23.0  4  0.090  0.07  1.1   4    k::wood_heavy;
    BookBreak       "prop/book_break"          Sfx       -16.0   24.0  4  0.120  0.06  1.0   3    k::book_heavy;
    CanBreak        "prop/soda_can_break"      Sfx       -15.0   24.0  5  0.090  0.06  1.0   3    k::tin_heavy;
    DominoBreak     "prop/domino_break"        Sfx       -19.0   22.0  3  0.060  0.08  1.0   5    k::wood_light;
    BoxBreak        "prop/cardboard_break"     Sfx       -17.0   23.0  4  0.090  0.06  0.9   3    k::cardboard_heavy;
    BallBreak       "prop/ball_break"          Sfx       -16.0   23.0  4  0.090  0.05  0.9   3    b::tire_pop;
    BlocksTumble    "prop/blocks_tumble"       Sfx       -22.0   23.0  2  0.800  0.05  1.1   0    none;
    BricksTumble    "prop/bricks_tumble"       Sfx       -23.0   23.0  2  0.800  0.05  1.1   0    none;
    DominoRun       "prop/domino_run"          Sfx       -24.0   22.0  2  1.200  0.04  1.0   0    none;
    TirePop         "wreck/tire_pop"           Sfx       -12.5   25.0  7  0.100  0.04  1.1   3    b::tire_pop;
    LandLight       "land/light"               Sfx       -24.0   18.0  3  0.150  0.07  0.8   4    k::land_light;
    LandHeavy       "land/heavy"               Sfx       -15.0   24.0  5  0.200  0.05  1.1   3    k::land_heavy;
    LandSoftLight   "land/soft_light"          Sfx       -26.0   18.0  3  0.150  0.07  0.6   3    k::fabric_light;
    LandSoftHeavy   "land/soft_heavy"          Sfx       -17.0   23.0  5  0.200  0.05  0.8   3    k::fabric_heavy;
    LandPlasticLight "land/plastic_light"       Sfx       -24.0   18.0  3  0.150  0.07  0.9   4    k::plastic_light;
    LandPlasticHeavy "land/plastic_heavy"       Sfx       -15.0   24.0  5  0.200  0.05  1.1   3    k::plastic_heavy;
    LandBottom      "land/bottom"              Sfx       -19.0   22.0  4  0.300  0.05  0.7   0    none;
    Squeak          "land/squeak"              Sfx       -33.0   14.0  1  0.250  0.12  0.6   5    k::squeak;
    Splash          "roll/splash"              Sfx       -21.0   21.0  3  0.400  0.06  0.8   0    none;
    Unstick         "roll/unstick"             Sfx       -22.0   20.0  3  0.400  0.06  0.5   0    none;
    TrackSqueal     "track/squeal"             Sfx       -22.0   23.0  2  0.700  0.05  1.0   0    none;
    EngineStart     "engine/start"             Sfx       -18.0   22.0  6  0.200  0.00  0.8   0    none;
    EngineStop      "engine/stop"              Sfx       -20.0   21.0  4  0.200  0.00  0.8   0    none;
    Backfire        "engine/backfire"          Sfx       -16.0   23.0  4  0.120  0.06  1.0   0    none;
    BlowOff         "engine/blowoff"           Sfx       -24.0   20.0  3  0.350  0.05  0.7   0    none;
    TurboSpool      "engine/turbo_spool"       Sfx       -29.0   18.0  2  0.900  0.05  0.6   0    none;
    GearShift       "engine/shift"             Sfx       -25.0   18.0  2  0.150  0.05  0.6   0    none;
    AirBrake        "engine/air_brake"         Sfx       -19.0   23.0  4  0.800  0.05  0.9   0    none;
    Hop             "engine/hop"               Sfx       -19.0   21.0  4  0.200  0.04  0.8   0    none;
    Flip            "engine/flip"              Sfx       -20.0   21.0  4  0.400  0.03  0.8   0    none;
    Hitch           "engine/hitch"             Sfx       -19.0   21.0  4  0.400  0.03  0.8   0    none;
    BoostStart      "boost/start"              Sfx       -15.0   23.0  5  0.150  0.04  1.0   0    none;
    BoostEnd        "boost/end"                Sfx       -22.0   22.0  2  0.150  0.04  0.9   0    none;
    LiftStop        "hydraulics/stop"          Sfx       -25.0   20.0  2  0.200  0.04  0.7   0    none;
    LiftGrab        "hydraulics/grab"          Sfx       -19.0   22.0  4  0.200  0.04  0.9   0    none;
    ClawFire        "hydraulics/claw_fire"     Sfx       -17.0   23.0  5  0.200  0.04  1.0   0    none;
    ClawCatch       "hydraulics/claw_catch"    Sfx       -17.0   23.0  5  0.200  0.05  1.0   0    none;
    ClawRelease     "hydraulics/release"       Sfx       -22.0   21.0  4  0.200  0.04  0.8   0    none;
    LiftThrow       "hydraulics/throw"         Sfx       -16.0   23.0  5  0.200  0.04  1.0   0    none;

    PickupRepair    "game/pickup_repair"       Sfx       -18.0   20.0  6  0.200  0.00  0.4   1    s::pickup_repair;
    PickupAmmo      "game/pickup_ammo"         Sfx       -18.0   20.0  6  0.200  0.02  0.4   2    s::pickup_ammo;
    PickupBoost     "game/pickup_boost"        Sfx       -18.0   20.0  6  0.200  0.00  0.4   1    s::pickup_boost;
    PickupOvercharge "game/pickup_overcharge"  Sfx       -16.0   20.0  7  0.200  0.00  0.4   1    s::pickup_overcharge;
    PickupShield    "game/pickup_shield"       Sfx       -17.0   20.0  6  0.200  0.00  0.4   1    s::pickup_shield;
    PadReady        "game/pad_ready"           Sfx       -29.0   22.0  1  0.200  0.00  0.8   1    s::pad_ready;
    Booster         "game/booster_pad"         Sfx       -15.0   23.0  5  0.200  0.04  1.0   2    s::booster;
    Spawn           "game/spawn"               Sfx       -21.0   23.0  4  0.100  0.02  0.8   2    s::spawn;
    PutBack         "game/put_back"            Sfx       -22.0   22.0  5  0.200  0.02  0.6   2    s::spawn;
    ShieldHit       "game/shield_hit"          Sfx       -20.0   21.0  4  0.060  0.05  0.7   3    k::glass_light;
    ShieldEnd       "game/shield_end"          Sfx       -24.0   20.0  3  0.300  0.02  0.6   0    none;
    OverchargeEnd   "game/overcharge_end"      Sfx       -24.0   20.0  3  0.300  0.02  0.6   0    none;
    HeatWarning     "game/heat_warning"        Ui        -28.0   20.0  6  1.000  0.00  0.0   0    none;
    LowHealth       "game/low_health"          Ui        -26.0   20.0  5  0.300  0.00  0.0   1    s::low_health;

    Countdown       "game/countdown"           Announcer -18.0   20.0  9  0.200  0.00  0.0   1    s::countdown;
    Go              "game/go"                  Announcer -13.5   20.0  9  0.500  0.00  0.0   1    s::go;
    ClockTickLoud   "game/clock_tick"          Announcer -24.0   20.0  8  0.300  0.00  0.0   2    n::clock_tick;
    Assist          "game/assist"              Announcer -23.0   20.0  5  0.300  0.00  0.0   1    s::streak;
    Streak          "game/streak"              Announcer -17.0   20.0  8  0.500  0.00  0.0   1    s::streak;
    LeadWon         "game/lead"                Announcer -18.0   20.0  8  0.500  0.00  0.0   1    s::lead_won;
    LeadLost        "game/lead_lost"           Announcer -19.0   20.0  7  0.500  0.00  0.0   1    s::lead_lost;
    ZoneMove        "game/zone_move"           Announcer -18.0   20.0  8  0.500  0.00  0.0   1    s::zone_move;
    ZoneTake        "game/zone_take"           Announcer -17.0   20.0  8  0.500  0.00  0.0   1    s::zone_take;
    ZoneWarn        "game/zone_warn"           Announcer -23.0   20.0  7  0.500  0.00  0.0   1    s::zone_move;
    ZoneLost        "game/zone_lost"           Announcer -20.0   20.0  7  0.500  0.00  0.0   1    s::lead_lost;
    ZoneScore       "game/zone_score"          Announcer -31.0   20.0  3  0.300  0.00  0.0   0    none;
    Gate            "game/gate"                Announcer -24.0   20.0  6  0.200  0.00  0.0   1    s::pad_ready;
    Lap             "game/lap"                 Announcer -18.0   20.0  8  0.500  0.00  0.0   1    s::lap;
    FinalLap        "game/final_lap"           Announcer -17.0   20.0  8  0.500  0.00  0.0   1    s::final_lap;
    Finish          "game/finish"              Announcer -15.0   20.0  9  0.500  0.00  0.0   1    s::final_lap;
    WrongWay        "game/wrong_way"           Announcer -20.0   20.0  7  0.800  0.00  0.0   1    s::ui_error;
    OneMinute       "game/one_minute"          Announcer -19.0   20.0  8  0.500  0.00  0.0   1    s::one_minute;
    SuddenDeath     "game/sudden_death"        Announcer -15.5   20.0  9  0.500  0.00  0.0   1    s::one_minute;
    Overture        "music/countdown"          Music     -14.0   20.0  9  0.500  0.00  0.0   0    none;
    DrumRoll        "music/drum_roll"          Music     -12.0   20.0  9  0.500  0.00  0.0   0    none;
    Victory         "music/victory"            Announcer -12.0   20.0  9  0.500  0.00  0.0   1    s::victory;
    Defeat          "music/defeat"             Announcer -13.0   20.0  9  0.500  0.00  0.0   1    s::defeat;
    Draw            "music/draw"               Announcer -13.0   20.0  9  0.500  0.00  0.0   1    s::match_over;
    MatchEnd        "game/match_end"           Announcer -16.0   20.0  9  0.500  0.00  0.0   1    s::match_over;

    UiHover         "ui/hover"                 Ui        -22.0   20.0  5  0.030  0.03  0.0   4    s::ui_hover;
    UiClick         "ui/click"                 Ui        -17.0   20.0  7  0.030  0.03  0.0   3    s::ui_click;
    UiBack          "ui/back"                  Ui        -17.0   20.0  7  0.050  0.03  0.0   2    s::ui_back;
    UiToggleOn      "ui/toggle_on"             Ui        -18.0   20.0  7  0.050  0.02  0.0   2    s::ui_toggle_on;
    UiToggleOff     "ui/toggle_off"            Ui        -18.0   20.0  7  0.050  0.02  0.0   2    s::ui_toggle_off;
    UiSlide         "ui/slide"                 Ui        -23.0   20.0  5  0.045  0.02  0.0   3    s::ui_slide;
    UiTab           "ui/tab"                   Ui        -18.0   20.0  7  0.050  0.02  0.0   2    s::ui_click;
    UiOpen          "ui/open"                  Ui        -19.0   20.0  7  0.100  0.02  0.0   2    s::ui_toggle_on;
    UiClose         "ui/close"                 Ui        -20.0   20.0  7  0.100  0.02  0.0   2    s::ui_toggle_off;
    UiType          "ui/type"                  Ui        -23.0   20.0  5  0.030  0.06  0.0   4    s::ui_hover;
    CurtainClose    "ui/curtain_close"         Ui        -19.0   20.0  6  0.300  0.02  0.0   2    s::whoosh_in;
    CurtainOpen     "ui/curtain_open"          Ui        -19.0   20.0  6  0.300  0.02  0.0   2    s::whoosh_out;
    UiError         "ui/error"                 Ui        -18.0   20.0  7  0.200  0.00  0.0   1    s::ui_error;
    UiConfirm       "ui/confirm"               Ui        -17.0   20.0  8  0.200  0.00  0.0   1    s::ui_confirm;
    UiToast         "ui/toast"                 Ui        -21.0   20.0  5  0.200  0.00  0.0   1    s::toast;
    Ratchet         "ui/ratchet"               Ui        -22.0   20.0  6  0.150  0.04  0.0   4    s::ratchet;
    PartOn          "ui/part_on"               Ui        -20.0   20.0  7  0.100  0.03  0.0   3    s::part_on;
    PartOff         "ui/part_off"              Ui        -22.0   20.0  6  0.100  0.03  0.0   3    s::part_off;
    PartDrop        "ui/part_drop"             Ui        -20.0   20.0  6  0.080  0.04  0.0   3    k::metal_light;
    Reject          "ui/reject"                Ui        -18.0   20.0  7  0.200  0.00  0.0   1    s::ui_error;
    Shake           "ui/shake"                 Ui        -21.0   20.0  5  0.200  0.04  0.0   0    none;
    Sticker         "ui/sticker"               Ui        -19.0   20.0  6  0.100  0.05  0.0   0    none;
    Save            "ui/save"                  Ui        -17.0   20.0  7  0.200  0.00  0.0   1    s::ui_confirm;
    Delete          "ui/delete"                Ui        -18.0   20.0  7  0.200  0.02  0.0   2    k::cardboard_light;
    Spray           "ui/spray"                 Ui        -18.0   20.0  6  0.250  0.03  0.0   3    s::spray;

    Bird            "place/bird"               Ambience  -34.0   90.0  2  1.000  0.04  1.5   6    n::bird;
    Pigeon          "place/pigeon"             Ambience  -37.0   90.0  2  1.000  0.02  1.5   2    n::pigeon;
    Dog             "place/house_dog"          Ambience  -39.0   90.0  1  1.000  0.03  1.5   2    n::dog;
    HouseKnock      "place/house_door"         Ambience  -36.0   90.0  1  1.000  0.05  1.5   4    n::house_knock;
    HouseCreak      "place/house_creak"        Ambience  -37.0   90.0  1  1.000  0.05  1.3   4    n::house_creak;
    HouseCar        "place/house_car"          Ambience  -37.0   90.0  1  1.000  0.03  1.0   0    none;
}

/// For sounds that exist only as recordings.
fn none(_: &mut Rng) -> Vec<f32> {
    Vec::new()
}

impl Sfx {
    pub fn card(self) -> &'static Card {
        &CARDS[self as usize]
    }

    /// What it is to the mixer, which plays only a few blasts at full loudness at once.
    pub fn blast(self) -> Blast {
        match self {
            Self::ExplosionSmall
            | Self::ExplosionMedium
            | Self::ExplosionLarge
            | Self::MissileBang
            | Self::MineBang
            | Self::EmpPulse
            | Self::OilIgnite
            | Self::Wreck
            | Self::Crush => Blast::Bang,
            Self::ExplosionSub => Blast::Bass,
            _ => Blast::No,
        }
    }

    /// Makes one version of the sound. The same number always gives the same sound.
    pub fn synthesise(self, take: u32) -> Vec<f32> {
        let card = self.card();
        let mut buf = (card.make)(&mut Rng::named(card.name, take));
        remove_dc(&mut buf);
        highpass(&mut buf, 22.0);
        // Cut the silence at the end: a voice that plays nothing is a voice missing elsewhere.
        let peak = buf.iter().fold(1e-9f32, |m, x| m.max(x.abs()));
        let end = buf.iter().rposition(|x| x.abs() > peak * 4e-4).unwrap_or(0);
        buf.truncate(end + secs(0.004));
        let tail = secs(0.004).min(buf.len());
        fade_out(&mut buf, tail);
        buf
    }

    /// Like [`Sfx::synthesise`], ready to play at 0 dB.
    pub fn sample(self, take: u32) -> Sample {
        let buf = self.synthesise(take);
        let loud = loudness::loudest(&buf, loudness::FAST);
        Sample::pack(&buf, false, super::dsp::SR).at_loudness(loud)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::buf::peak;

    #[test]
    fn every_recipe_makes_a_clean_sound() {
        for sfx in Sfx::ALL {
            for take in 0..sfx.card().takes {
                let buf = sfx.synthesise(take);
                let name = sfx.card().name;
                assert!(buf.iter().all(|x| x.is_finite()), "{name}");
                assert!(peak(&buf) > 0.02, "{name} is silent");
                assert!(buf.len() > secs(0.01) && buf.len() < secs(3.6), "{name}");
                // Ends without a click.
                assert!(buf[buf.len() - 1].abs() < 0.002 * peak(&buf), "{name}");
            }
        }
    }

    #[test]
    fn takes_differ_and_repeat() {
        let one = Sfx::MetalHeavy.synthesise(0);
        assert_eq!(one, Sfx::MetalHeavy.synthesise(0));
        assert_ne!(one, Sfx::MetalHeavy.synthesise(1));
    }

    #[test]
    fn hits_and_shots_start_at_once() {
        for sfx in [
            Sfx::GatlingShot,
            Sfx::CannonShot,
            Sfx::RailShot,
            Sfx::MetalHeavy,
            Sfx::MetalLight,
            Sfx::ExplosionLarge,
            Sfx::UiClick,
            Sfx::HitMarker,
        ] {
            let buf = sfx.synthesise(0);
            let loud = 0.25 * peak(&buf);
            let first = buf.iter().position(|x| x.abs() > loud).unwrap_or(buf.len());
            assert!(
                first < secs(0.006),
                "{} after {first} samples",
                sfx.card().name
            );
        }
    }

    #[test]
    fn a_heavier_hit_is_darker_than_a_light_one() {
        let bright = |sfx: Sfx| loudness::brightness(&sfx.synthesise(0));
        for (light, heavy) in [
            (Sfx::MetalLight, Sfx::MetalHeavy),
            (Sfx::WoodLight, Sfx::WoodHeavy),
            (Sfx::PlasticLight, Sfx::PlasticHeavy),
            (Sfx::FabricLight, Sfx::FabricHeavy),
        ] {
            assert!(bright(light) > bright(heavy), "{}", light.card().name);
        }
    }
}
