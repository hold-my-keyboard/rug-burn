//! Every short sound of the game, by name, with its place in the mix.
//!
//! The table below is the mix: loudness, reach and importance of everything next to each other. The sounds themselves are
//! recordings in `assets/audio/` with these names, brought to the loudness given here. One that nobody recorded is silent.

mod tunes;

use super::mix::{Blast, Group};
pub use tunes::Tune;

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
}

impl Card {
    /// Belongs to the screen, not to the room.
    pub fn ui(&self) -> bool {
        !self.group.in_the_room()
    }
}

macro_rules! sounds {
    ($($id:ident $name:literal $group:ident $level:literal $reach:literal $priority:literal
       $gap:literal $wander:literal $wet:literal;)*) => {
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
        },)*];
    };
}

sounds! {
//  id              recording                  group      level  reach pri  gap  wander wet takes recipe
    GatlingShot     "weapon/gatling_shot"      Sfx       -21.0   21.0  4  0.020  0.04  0.8;
    GatlingUp       "weapon/gatling_up"        Sfx       -27.0   18.0  2  0.400  0.02  0.6;
    GatlingDown     "weapon/gatling_down"      Sfx       -28.0   18.0  1  0.400  0.02  0.6;
    NailHard        "weapon/nail_hard"         Sfx       -26.0   20.0  2  0.030  0.10  1.0;
    NailVehicle     "weapon/nail_vehicle"      Sfx       -24.0   18.0  3  0.030  0.10  0.9;
    NailPlastic     "weapon/nail_plastic"      Sfx       -26.0   18.0  2  0.040  0.10  0.9;
    NailSoft        "weapon/nail_soft"         Sfx       -29.0   16.0  1  0.050  0.10  0.5;
    Casing          "weapon/casing"            Sfx       -39.0   14.0  0  0.090  0.08  0.6;
    CannonShot      "weapon/cannon_shot"       Sfx       -10.0   30.0  7  0.050  0.03  1.6;
    CannonTail      "weapon/cannon_tail"       Sfx       -26.0   41.0  3  0.300  0.03  1.0;
    CannonReload    "weapon/cannon_reload"     Sfx       -27.0   16.0  2  0.200  0.03  0.8;
    RailShot        "weapon/rail_shot"         Sfx       -10.5   30.0  7  0.050  0.02  1.5;
    RailArc         "weapon/rail_arc"          Sfx       -24.0   18.0  2  0.080  0.06  0.8;
    RailImpact      "weapon/rail_impact"       Sfx       -18.0   23.0  4  0.050  0.05  1.1;
    RailFizzle      "weapon/rail_fizzle"       Sfx       -23.0   20.0  3  0.200  0.03  0.8;
    TorchStart      "weapon/torch_start"       Sfx       -19.0   21.0  3  0.200  0.04  0.8;
    TorchEnd        "weapon/torch_end"         Sfx       -25.0   20.0  1  0.200  0.04  0.8;
    TorchSizzle     "weapon/torch_sizzle"      Sfx       -24.0   18.0  1  0.280  0.07  0.6;
    SawShot         "weapon/saw_shot"          Sfx       -15.0   24.0  5  0.050  0.03  1.2;
    SawBounce       "weapon/saw_bounce"        Sfx       -19.0   23.0  4  0.050  0.05  1.2;
    SawBite         "weapon/saw_bite"          Sfx       -15.0   23.0  5  0.080  0.05  0.8;
    MissileLock     "weapon/missile_lock"      Ui        -23.0   20.0  7  0.150  0.00  0.0;
    MissileSeek     "weapon/missile_seek"      Ui        -29.0   20.0  5  0.050  0.00  0.0;
    MissileLaunch   "weapon/missile_launch"    Sfx       -13.0   27.0  6  0.060  0.04  1.3;
    MissileBang     "weapon/missile_bang"      Sfx       -11.0   33.0  8  0.060  0.04  1.5;
    MineDrop        "weapon/mine_drop"         Sfx       -22.0   20.0  3  0.100  0.05  0.8;
    MineArm         "weapon/mine_arm"          Sfx       -26.0   20.0  3  0.100  0.00  0.8;
    MineBeep        "weapon/mine_beep"         Sfx       -25.0   22.0  5  0.060  0.00  0.8;
    MineBang        "weapon/mine_bang"         Sfx       -11.5   33.0  8  0.060  0.04  1.6;
    GlueShot        "weapon/glue_shot"         Sfx       -17.0   21.0  4  0.080  0.05  0.8;
    GlueSplat       "weapon/glue_splat"        Sfx       -18.0   22.0  3  0.060  0.06  0.9;
    OilShot         "weapon/oil_shot"          Sfx       -19.0   20.0  3  0.100  0.05  0.8;
    OilSplat        "weapon/oil_splat"         Sfx       -21.0   21.0  2  0.060  0.06  0.9;
    OilIgnite       "weapon/oil_ignite"        Sfx       -13.5   26.0  5  0.200  0.04  1.2;
    EmpCharge       "weapon/emp_charge"        Sfx       -21.0   21.0  5  0.200  0.02  0.8;
    EmpPulse        "weapon/emp_pulse"         Sfx        -9.5   37.0  8  0.100  0.02  1.3;
    EmpSpark        "weapon/emp_spark"         Sfx       -23.0   20.0  2  0.080  0.06  0.8;
    PlowThrust      "weapon/plow_thrust"       Sfx       -15.0   23.0  5  0.200  0.04  1.0;
    PlowSlam        "weapon/plow_slam"         Sfx       -11.0   26.0  6  0.120  0.04  1.2;
    SentryUnfold    "weapon/sentry_unfold"     Sfx       -17.0   22.0  4  0.200  0.02  0.9;
    SentryShot      "weapon/sentry_shot"       Sfx       -23.0   21.0  3  0.030  0.05  0.8;
    SentryAlert     "weapon/sentry_alert"      Sfx       -24.0   21.0  3  0.600  0.02  0.7;
    SentryExpire    "weapon/sentry_expire"     Sfx       -22.0   22.0  3  0.400  0.02  0.9;
    WeaponEmpty     "weapon/empty"             Ui        -27.0   20.0  6  0.120  0.04  0.0;
    WeaponReady     "weapon/ready"             Ui        -29.0   20.0  4  0.300  0.02  0.0;
    WeaponOverheat  "weapon/overheat"          Sfx       -17.0   21.0  6  0.600  0.02  0.7;

    ExplosionSmall  "explosion/small"          Sfx       -14.0   27.0  6  0.050  0.05  1.4;
    ExplosionMedium "explosion/medium"         Sfx       -11.0   33.0  8  0.060  0.04  1.6;
    ExplosionLarge  "explosion/large"          Sfx        -8.0   39.0  9  0.080  0.03  1.7;
    ExplosionSub    "explosion/sub"            Sfx       -17.0   41.0  5  0.120  0.03  0.4;
    Debris          "explosion/debris"         Sfx       -27.0   26.0  2  0.150  0.07  1.0;
    Ignite          "fire/ignite"              Sfx       -16.0   23.0  5  0.200  0.05  0.9;
    FireOut         "fire/out"                 Sfx       -26.0   18.0  1  0.300  0.05  0.6;

    MetalLight      "hit/metal_light"          Sfx       -24.0   18.0  3  0.030  0.10  0.9;
    MetalHeavy      "hit/metal_heavy"          Sfx       -12.5   25.0  6  0.090  0.06  1.2;
    PlasticLight    "hit/plastic_light"        Sfx       -26.0   18.0  2  0.040  0.10  0.9;
    PlasticHeavy    "hit/plastic_heavy"        Sfx       -16.0   23.0  4  0.090  0.07  1.1;
    WoodLight       "hit/wood_light"           Sfx       -26.0   20.0  2  0.040  0.10  1.0;
    WoodHeavy       "hit/wood_heavy"           Sfx       -16.0   24.0  4  0.090  0.07  1.2;
    GlassLight      "hit/glass_light"          Sfx       -27.0   20.0  2  0.040  0.10  1.0;
    GlassHeavy      "hit/glass_heavy"          Sfx       -18.0   23.0  4  0.090  0.06  1.1;
    FabricLight     "hit/fabric_light"         Sfx       -29.0   16.0  1  0.050  0.10  0.5;
    FabricHeavy     "hit/fabric_heavy"         Sfx       -18.0   22.0  3  0.090  0.07  0.6;
    TinLight        "hit/tin_light"            Sfx       -26.0   20.0  2  0.050  0.08  1.0;
    TinHeavy        "hit/tin_heavy"            Sfx       -16.0   24.0  4  0.090  0.06  1.1;
    CardboardLight  "hit/cardboard_light"      Sfx       -27.0   18.0  2  0.050  0.09  0.8;
    CardboardHeavy  "hit/cardboard_heavy"      Sfx       -17.0   23.0  4  0.090  0.06  1.0;
    BookLight       "hit/book_light"           Sfx       -26.0   18.0  2  0.060  0.08  1.0;
    BookHeavy       "hit/book_heavy"           Sfx       -16.0   25.0  4  0.120  0.06  1.2;
    BrickLight      "hit/brick_light"          Sfx       -28.0   18.0  2  0.030  0.10  0.9;
    BrickHeavy      "hit/brick_heavy"          Sfx       -16.0   24.0  5  0.120  0.05  1.1;
    BlockLight      "hit/block_light"          Sfx       -26.0   20.0  2  0.040  0.10  1.0;
    PencilLight     "hit/pencil_light"         Sfx       -29.0   18.0  1  0.040  0.10  0.9;
    DominoLight     "hit/domino_light"         Sfx       -28.0   18.0  2  0.030  0.10  0.9;
    BallLight       "hit/ball_light"           Sfx       -26.0   20.0  2  0.060  0.08  0.8;
    Ricochet        "hit/ricochet"             Sfx       -29.0   20.0  2  0.120  0.12  1.2;
    ArmorDull       "hit/armor"                Sfx       -20.0   18.0  5  0.050  0.08  0.5;
    HitMarker       "hit/marker"               Ui        -28.0   20.0  6  0.045  0.02  0.0;
    HitMarkerHeavy  "hit/marker_heavy"         Ui        -25.0   20.0  7  0.060  0.02  0.0;
    HitKill         "hit/kill"                 Ui        -20.0   20.0  9  0.200  0.00  0.0;

    Wreck           "wreck/big"                Sfx        -8.0   39.0  9  0.100  0.03  1.6;
    Crush           "wreck/crush"              Sfx       -10.0   31.0  8  0.200  0.03  1.2;
    PartTear        "wreck/part_tear"          Sfx       -16.0   23.0  5  0.080  0.06  1.0;
    PartBounce      "wreck/part_bounce"        Sfx       -23.0   22.0  2  0.100  0.08  1.0;
    Hubcap          "wreck/hubcap"             Sfx       -25.0   22.0  2  0.400  0.05  1.0;
    Screws          "wreck/screws"             Sfx       -27.0   20.0  1  0.150  0.07  0.9;
    WreckGlass      "wreck/glass"              Sfx       -24.0   22.0  2  0.150  0.06  1.0;
    BlockBreak      "prop/letter_block_break"  Sfx       -15.0   24.0  4  0.090  0.06  1.2;
    BrickBreak      "prop/brick_break"         Sfx       -15.0   24.0  4  0.090  0.06  1.1;
    MarbleBreak     "prop/marble_break"        Sfx       -18.0   23.0  4  0.090  0.06  1.1;
    PencilBreak     "prop/pencil_break"        Sfx       -17.0   23.0  4  0.090  0.07  1.1;
    BookBreak       "prop/book_break"          Sfx       -16.0   24.0  4  0.120  0.06  1.0;
    CanBreak        "prop/soda_can_break"      Sfx       -15.0   24.0  5  0.090  0.06  1.0;
    DominoBreak     "prop/domino_break"        Sfx       -19.0   22.0  3  0.060  0.08  1.0;
    BoxBreak        "prop/cardboard_break"     Sfx       -17.0   23.0  4  0.090  0.06  0.9;
    BallBreak       "prop/ball_break"          Sfx       -16.0   23.0  4  0.090  0.05  0.9;
    BlocksTumble    "prop/blocks_tumble"       Sfx       -22.0   23.0  2  0.800  0.05  1.1;
    BricksTumble    "prop/bricks_tumble"       Sfx       -23.0   23.0  2  0.800  0.05  1.1;
    DominoRun       "prop/domino_run"          Sfx       -24.0   22.0  2  1.200  0.04  1.0;
    TirePop         "wreck/tire_pop"           Sfx       -12.5   25.0  7  0.100  0.04  1.1;
    LandLight       "land/light"               Sfx       -24.0   18.0  3  0.150  0.07  0.8;
    LandHeavy       "land/heavy"               Sfx       -15.0   24.0  5  0.200  0.05  1.1;
    LandSoftLight   "land/soft_light"          Sfx       -26.0   18.0  3  0.150  0.07  0.6;
    LandSoftHeavy   "land/soft_heavy"          Sfx       -17.0   23.0  5  0.200  0.05  0.8;
    LandPlasticLight "land/plastic_light"       Sfx       -24.0   18.0  3  0.150  0.07  0.9;
    LandPlasticHeavy "land/plastic_heavy"       Sfx       -15.0   24.0  5  0.200  0.05  1.1;
    LandBottom      "land/bottom"              Sfx       -19.0   22.0  4  0.300  0.05  0.7;
    Squeak          "land/squeak"              Sfx       -33.0   14.0  1  0.250  0.12  0.6;
    Splash          "roll/splash"              Sfx       -21.0   21.0  3  0.400  0.06  0.8;
    Unstick         "roll/unstick"             Sfx       -22.0   20.0  3  0.400  0.06  0.5;
    TrackSqueal     "track/squeal"             Sfx       -22.0   23.0  2  0.700  0.05  1.0;
    EngineStart     "engine/start"             Sfx       -22.0   22.0  6  0.200  0.00  0.8;
    EngineStop      "engine/stop"              Sfx       -20.0   21.0  4  0.200  0.00  0.8;
    Backfire        "engine/backfire"          Sfx       -16.0   23.0  4  0.120  0.06  1.0;
    BlowOff         "engine/blowoff"           Sfx       -24.0   20.0  3  0.350  0.05  0.7;
    TurboSpool      "engine/turbo_spool"       Sfx       -29.0   18.0  2  0.900  0.05  0.6;
    GearShift       "engine/shift"             Sfx       -25.0   18.0  2  0.150  0.05  0.6;
    AirBrake        "engine/air_brake"         Sfx       -19.0   23.0  4  0.800  0.05  0.9;
    Hop             "engine/hop"               Sfx       -19.0   21.0  4  0.200  0.04  0.8;
    Flip            "engine/flip"              Sfx       -20.0   21.0  4  0.400  0.03  0.8;
    Hitch           "engine/hitch"             Sfx       -19.0   21.0  4  0.400  0.03  0.8;
    BoostStart      "boost/start"              Sfx       -15.0   23.0  5  0.150  0.04  1.0;
    BoostEnd        "boost/end"                Sfx       -22.0   22.0  2  0.150  0.04  0.9;
    LiftStop        "hydraulics/stop"          Sfx       -25.0   20.0  2  0.200  0.04  0.7;
    LiftGrab        "hydraulics/grab"          Sfx       -19.0   22.0  4  0.200  0.04  0.9;
    ClawFire        "hydraulics/claw_fire"     Sfx       -17.0   23.0  5  0.200  0.04  1.0;
    ClawCatch       "hydraulics/claw_catch"    Sfx       -17.0   23.0  5  0.200  0.05  1.0;
    ClawRelease     "hydraulics/release"       Sfx       -22.0   21.0  4  0.200  0.04  0.8;
    LiftThrow       "hydraulics/throw"         Sfx       -16.0   23.0  5  0.200  0.04  1.0;

    PickupRepair    "game/pickup_repair"       Sfx       -18.0   20.0  6  0.200  0.00  0.4;
    PickupAmmo      "game/pickup_ammo"         Sfx       -18.0   20.0  6  0.200  0.02  0.4;
    PickupBoost     "game/pickup_boost"        Sfx       -18.0   20.0  6  0.200  0.00  0.4;
    PickupOvercharge "game/pickup_overcharge"  Sfx       -16.0   20.0  7  0.200  0.00  0.4;
    PickupShield    "game/pickup_shield"       Sfx       -17.0   20.0  6  0.200  0.00  0.4;
    PadReady        "game/pad_ready"           Sfx       -29.0   22.0  1  0.200  0.00  0.8;
    Booster         "game/booster_pad"         Sfx       -15.0   23.0  5  0.200  0.04  1.0;
    Spawn           "game/spawn"               Sfx       -26.0   23.0  4  0.100  0.02  0.8;
    PutBack         "game/put_back"            Sfx       -22.0   22.0  5  0.200  0.02  0.6;
    ShieldHit       "game/shield_hit"          Sfx       -20.0   21.0  4  0.060  0.05  0.7;
    ShieldEnd       "game/shield_end"          Sfx       -24.0   20.0  3  0.300  0.02  0.6;
    OverchargeEnd   "game/overcharge_end"      Sfx       -24.0   20.0  3  0.300  0.02  0.6;
    HeatWarning     "game/heat_warning"        Ui        -28.0   20.0  6  1.000  0.00  0.0;
    LowHealth       "game/low_health"          Ui        -26.0   20.0  5  0.300  0.00  0.0;

    Countdown       "game/countdown"           Announcer -21.0   20.0  9  0.200  0.00  0.0;
    Go              "game/go"                  Announcer -15.5   20.0  9  0.500  0.00  0.0;
    ClockTickLoud   "game/clock_tick"          Announcer -24.0   20.0  8  0.300  0.00  0.0;
    Assist          "game/assist"              Announcer -23.0   20.0  5  0.300  0.00  0.0;
    Streak          "game/streak"              Announcer -17.0   20.0  8  0.500  0.00  0.0;
    LeadWon         "game/lead"                Announcer -18.0   20.0  8  0.500  0.00  0.0;
    LeadLost        "game/lead_lost"           Announcer -19.0   20.0  7  0.500  0.00  0.0;
    ZoneMove        "game/zone_move"           Announcer -18.0   20.0  8  0.500  0.00  0.0;
    ZoneTake        "game/zone_take"           Announcer -17.0   20.0  8  0.500  0.00  0.0;
    ZoneWarn        "game/zone_warn"           Announcer -23.0   20.0  7  0.500  0.00  0.0;
    ZoneLost        "game/zone_lost"           Announcer -20.0   20.0  7  0.500  0.00  0.0;
    ZoneScore       "game/zone_score"          Announcer -31.0   20.0  3  0.300  0.00  0.0;
    Gate            "game/gate"                Announcer -24.0   20.0  6  0.200  0.00  0.0;
    Lap             "game/lap"                 Announcer -18.0   20.0  8  0.500  0.00  0.0;
    FinalLap        "game/final_lap"           Announcer -17.0   20.0  8  0.500  0.00  0.0;
    Finish          "game/finish"              Announcer -15.0   20.0  9  0.500  0.00  0.0;
    WrongWay        "game/wrong_way"           Announcer -20.0   20.0  7  0.800  0.00  0.0;
    OneMinute       "game/one_minute"          Announcer -19.0   20.0  8  0.500  0.00  0.0;
    SuddenDeath     "game/sudden_death"        Announcer -15.5   20.0  9  0.500  0.00  0.0;
    Overture        "music/countdown"          Music     -14.0   20.0  9  0.500  0.00  0.0;
    DrumRoll        "music/drum_roll"          Music     -12.0   20.0  9  0.500  0.00  0.0;
    Victory         "music/victory"            Announcer -12.0   20.0  9  0.500  0.00  0.0;
    Defeat          "music/defeat"             Announcer -13.0   20.0  9  0.500  0.00  0.0;
    Draw            "music/draw"               Announcer -13.0   20.0  9  0.500  0.00  0.0;
    MatchEnd        "game/match_end"           Announcer -16.0   20.0  9  0.500  0.00  0.0;

    UiHover         "ui/hover"                 Ui        -22.0   20.0  5  0.030  0.03  0.0;
    UiClick         "ui/click"                 Ui        -17.0   20.0  7  0.030  0.03  0.0;
    UiBack          "ui/back"                  Ui        -17.0   20.0  7  0.050  0.03  0.0;
    UiToggleOn      "ui/toggle_on"             Ui        -18.0   20.0  7  0.050  0.02  0.0;
    UiToggleOff     "ui/toggle_off"            Ui        -18.0   20.0  7  0.050  0.02  0.0;
    UiSlide         "ui/slide"                 Ui        -23.0   20.0  5  0.045  0.02  0.0;
    UiTab           "ui/tab"                   Ui        -18.0   20.0  7  0.050  0.02  0.0;
    UiOpen          "ui/open"                  Ui        -19.0   20.0  7  0.100  0.02  0.0;
    UiClose         "ui/close"                 Ui        -20.0   20.0  7  0.100  0.02  0.0;
    UiType          "ui/type"                  Ui        -23.0   20.0  5  0.030  0.06  0.0;
    CurtainClose    "ui/curtain_close"         Ui        -22.0   20.0  6  0.300  0.02  0.0;
    CurtainOpen     "ui/curtain_open"          Ui        -24.0   20.0  6  0.300  0.02  0.0;
    UiError         "ui/error"                 Ui        -18.0   20.0  7  0.200  0.00  0.0;
    UiConfirm       "ui/confirm"               Ui        -17.0   20.0  8  0.200  0.00  0.0;
    UiToast         "ui/toast"                 Ui        -21.0   20.0  5  0.200  0.00  0.0;
    Ratchet         "ui/ratchet"               Ui        -22.0   20.0  6  0.150  0.04  0.0;
    PartOn          "ui/part_on"               Ui        -20.0   20.0  7  0.100  0.03  0.0;
    PartOff         "ui/part_off"              Ui        -22.0   20.0  6  0.100  0.03  0.0;
    PartDrop        "ui/part_drop"             Ui        -20.0   20.0  6  0.080  0.04  0.0;
    Reject          "ui/reject"                Ui        -18.0   20.0  7  0.200  0.00  0.0;
    Shake           "ui/shake"                 Ui        -21.0   20.0  5  0.200  0.04  0.0;
    Sticker         "ui/sticker"               Ui        -19.0   20.0  6  0.100  0.05  0.0;
    Save            "ui/save"                  Ui        -17.0   20.0  7  0.200  0.00  0.0;
    Delete          "ui/delete"                Ui        -18.0   20.0  7  0.200  0.02  0.0;
    Spray           "ui/spray"                 Ui        -18.0   20.0  6  0.250  0.03  0.0;

    Bird            "place/bird"               Ambience  -34.0   90.0  2  1.000  0.04  1.5;
    Pigeon          "place/pigeon"             Ambience  -37.0   90.0  2  1.000  0.02  1.5;
    Dog             "place/house_dog"          Ambience  -39.0   90.0  1  1.000  0.03  1.5;
    HouseKnock      "place/house_door"         Ambience  -36.0   90.0  1  1.000  0.05  1.5;
    HouseCreak      "place/house_creak"        Ambience  -37.0   90.0  1  1.000  0.05  1.3;
    HouseCar        "place/house_car"          Ambience  -37.0   90.0  1  1.000  0.03  1.0;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_sound_has_a_name_of_its_own() {
        let names: HashSet<_> = Sfx::ALL.iter().map(|sfx| sfx.card().name).collect();
        assert_eq!(names.len(), Sfx::ALL.len());
        let songs: HashSet<_> = Tune::ALL.iter().map(|tune| tune.name()).collect();
        assert_eq!(songs.len(), Tune::ALL.len());
        assert!(names.is_disjoint(&songs));
    }

    #[test]
    fn nothing_in_the_table_is_louder_than_a_blast_or_too_quiet_to_hear() {
        for sfx in Sfx::ALL {
            let card = sfx.card();
            assert!((-45.0..=-6.0).contains(&card.level), "{}", card.name);
            assert!(card.reach > 0.0 && card.priority <= 9, "{}", card.name);
        }
    }
}
