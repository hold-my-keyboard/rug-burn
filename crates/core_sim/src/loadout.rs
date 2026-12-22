//! What a player builds in the garage: shell, drivetrain, weapons, power core and paint.
//!
//! A [`Loadout`] is plain data. It saves to JSON or RON for people, and to a compact byte code for
//! the network and for sharing.

mod factory;

use crate::shells::{DriveKind, Shell, VehicleClass};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Tyres and tracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum Drivetrain {
    /// Most grip on hardwood and plastic track. Slips on carpet and spills.
    #[default]
    Slick,
    /// Spiked foam. Ignores carpet drag, climbs books, lower top speed.
    Knobby,
    /// Tracks, or track pods on wheeled shells. Pivots on the spot, cannot be popped, heavy.
    Treads,
    /// Air cushion. Only on hover shells.
    HoverPads,
}

impl Drivetrain {
    pub const ALL: [Self; 4] = [Self::Slick, Self::Knobby, Self::Treads, Self::HoverPads];

    pub fn label(self) -> &'static str {
        match self {
            Self::Slick => "Slick Rubber",
            Self::Knobby => "Spiked Foam",
            Self::Treads => "Tank Treads",
            Self::HoverPads => "Hover Pads",
        }
    }

    pub fn fits(self, shell: Shell) -> bool {
        match shell.spec().drive {
            DriveKind::Wheeled => matches!(self, Self::Slick | Self::Knobby | Self::Treads),
            DriveKind::Mecanum => matches!(self, Self::Slick | Self::Knobby),
            DriveKind::Tracked => self == Self::Treads,
            DriveKind::Hover => self == Self::HoverPads,
        }
    }

    pub fn cost(self) -> Budget {
        match self {
            Self::Slick => Budget::new(1.0, 2.0, 0.0),
            Self::Knobby => Budget::new(2.0, 3.0, 0.5),
            Self::Treads => Budget::new(9.0, 4.0, 1.0),
            Self::HoverPads => Budget::new(2.0, 6.0, 2.0),
        }
    }
}

/// The main weapon on the roof or turret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum PrimaryWeapon {
    /// Rapid-fire BBs and nails.
    #[default]
    NailGatling,
    /// High-explosive cannon. A lobbed mortar on light shells, a flat-shooting gun on tanks.
    Mortar,
    /// Charged rail-coil. Instant, pierces, very hot.
    RailZapper,
    /// Flamethrower. Short range, sets things alight.
    Torch,
    /// Throws bouncing saw blades.
    SawLauncher,
}

impl PrimaryWeapon {
    pub const ALL: [Self; 5] = [
        Self::NailGatling,
        Self::Mortar,
        Self::RailZapper,
        Self::Torch,
        Self::SawLauncher,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::NailGatling => "Nail Gatling",
            Self::Mortar => "HE Cannon",
            Self::RailZapper => "Rail-Coil Zapper",
            Self::Torch => "Torch",
            Self::SawLauncher => "Sawblade Launcher",
        }
    }

    /// File stem of the model: `assets/models/weapons/<slug>.glb`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::NailGatling => "nail_gatling",
            Self::Mortar => "he_cannon",
            Self::RailZapper => "rail_zapper",
            Self::Torch => "torch",
            Self::SawLauncher => "saw_launcher",
        }
    }

    pub fn cost(self) -> Budget {
        match self {
            Self::NailGatling => Budget::new(4.0, 3.0, 4.0),
            Self::Mortar => Budget::new(8.0, 3.0, 3.0),
            Self::RailZapper => Budget::new(5.0, 8.0, 5.0),
            Self::Torch => Budget::new(4.0, 2.0, 6.0),
            Self::SawLauncher => Budget::new(6.0, 4.0, 2.0),
        }
    }
}

/// The tactical item on the bumper, rear or rack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum SecondaryWeapon {
    #[default]
    HomingMissiles,
    CapMines,
    GlueDispenser,
    OilDispenser,
    EmpShock,
    /// Passive plow with spikes: more ram damage, less taken from the front.
    RamPlow,
    /// Big rigs only: drops the towed trailer, which becomes a sentry gun.
    SentryTrailer,
}

impl SecondaryWeapon {
    pub const ALL: [Self; 7] = [
        Self::HomingMissiles,
        Self::CapMines,
        Self::GlueDispenser,
        Self::OilDispenser,
        Self::EmpShock,
        Self::RamPlow,
        Self::SentryTrailer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HomingMissiles => "Homing Micro-Missiles",
            Self::CapMines => "Proximity Cap-Mines",
            Self::GlueDispenser => "Glue Dispenser",
            Self::OilDispenser => "Oil Dispenser",
            Self::EmpShock => "EMP Static Shock",
            Self::RamPlow => "Ramming Plow",
            Self::SentryTrailer => "Sentry Trailer",
        }
    }

    /// File stem of the model: `assets/models/weapons/<slug>.glb`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::HomingMissiles => "homing_missiles",
            Self::CapMines => "cap_mines",
            Self::GlueDispenser => "glue_dispenser",
            Self::OilDispenser => "oil_dispenser",
            Self::EmpShock => "emp_shock",
            Self::RamPlow => "ram_plow",
            Self::SentryTrailer => "sentry_trailer",
        }
    }

    pub fn fits(self, shell: Shell) -> bool {
        self != Self::SentryTrailer || shell.class() == VehicleClass::BigRig
    }

    /// Where the model is bolted on.
    pub fn mount(self, shell: Shell) -> Vec3 {
        let spec = shell.spec();
        match self {
            Self::HomingMissiles => spec.rack_mount,
            Self::CapMines | Self::GlueDispenser | Self::OilDispenser | Self::SentryTrailer => {
                spec.rear_mount
            }
            Self::EmpShock | Self::RamPlow => spec.front_mount,
        }
    }

    pub fn cost(self) -> Budget {
        match self {
            Self::HomingMissiles => Budget::new(4.0, 3.0, 3.0),
            Self::CapMines => Budget::new(3.0, 1.0, 0.0),
            Self::GlueDispenser | Self::OilDispenser => Budget::new(3.0, 1.0, 1.0),
            Self::EmpShock => Budget::new(3.0, 6.0, 4.0),
            Self::RamPlow => Budget::new(7.0, 0.0, 0.0),
            Self::SentryTrailer => Budget::new(9.0, 4.0, 2.0),
        }
    }
}

/// Motor and battery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum PowerCore {
    /// Quick acceleration, runs hot.
    #[default]
    HighRevBrushless,
    /// Slow to spin up, pushes and tows anything.
    TwinMotorTorque,
    /// Ordinary motor with a big burst of nitro behind it.
    NitroCapacitor,
}

impl PowerCore {
    pub const ALL: [Self; 3] = [
        Self::HighRevBrushless,
        Self::TwinMotorTorque,
        Self::NitroCapacitor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HighRevBrushless => "High-RPM Brushless",
            Self::TwinMotorTorque => "Twin-Motor Torque",
            Self::NitroCapacitor => "Nitro Capacitor",
        }
    }

    pub fn cost(self) -> Budget {
        match self {
            Self::HighRevBrushless => Budget::new(2.0, 7.0, 4.5),
            Self::TwinMotorTorque => Budget::new(7.0, 6.0, 2.0),
            Self::NitroCapacitor => Budget::new(4.0, 5.0, 3.5),
        }
    }
}

/// The three things every part costs. A build is legal while each stays within the shell's limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
pub struct Budget {
    pub weight: f32,
    pub power: f32,
    pub heat: f32,
}

impl Budget {
    pub const fn new(weight: f32, power: f32, heat: f32) -> Self {
        Self {
            weight,
            power,
            heat,
        }
    }

    pub fn fits_in(self, limit: Self) -> bool {
        const SLACK: f32 = 1e-3;
        self.weight <= limit.weight + SLACK
            && self.power <= limit.power + SLACK
            && self.heat <= limit.heat + SLACK
    }
}

impl std::ops::Add for Budget {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(
            self.weight + other.weight,
            self.power + other.power,
            self.heat + other.heat,
        )
    }
}

/// Stripe layout painted over the base coat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum StripePattern {
    #[default]
    None,
    /// Two bands along the middle, nose to tail.
    Rally,
    /// One wide band along the middle.
    Center,
    /// Wedge along the sides.
    SideWedge,
    /// Hazard chevrons.
    Chevron,
    /// Flames from the nose.
    Flames,
    /// Two-tone split at the belt line.
    TwoTone,
    /// Racing check at the rear.
    Checker,
}

impl StripePattern {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Rally,
        Self::Center,
        Self::SideWedge,
        Self::Chevron,
        Self::Flames,
        Self::TwoTone,
        Self::Checker,
    ];
}

/// Sticker artwork. All of it is original and drawn in code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum DecalArt {
    #[default]
    None,
    /// The race number in a circle.
    Roundel,
    Bolt,
    Skull,
    Star,
    Crown,
    Paw,
    Cherry,
    Eye,
    Wrench,
    Dice,
    Rocket,
}

impl DecalArt {
    pub const ALL: [Self; 12] = [
        Self::None,
        Self::Roundel,
        Self::Bolt,
        Self::Skull,
        Self::Star,
        Self::Crown,
        Self::Paw,
        Self::Cherry,
        Self::Eye,
        Self::Wrench,
        Self::Dice,
        Self::Rocket,
    ];
}

/// Which face of the body a sticker is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum DecalFace {
    #[default]
    Sides,
    Top,
    Front,
    Rear,
}

/// One sticker. Position and size are fractions of the body box, stored in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
#[serde(default)]
pub struct Decal {
    pub art: DecalArt,
    pub face: DecalFace,
    /// 0..255 across the face, left to right.
    pub u: u8,
    /// 0..255 up the face.
    pub v: u8,
    /// Size, 255 = half the face.
    pub size: u8,
    /// Rotation, 256 steps per turn.
    pub turn: u8,
    pub color: [u8; 3],
}

/// The paint shop's layered material, bottom to top. Bytes are 0..255 for 0..1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
#[serde(default)]
pub struct PaintJob {
    /// sRGB base coat.
    pub base: [u8; 3],
    /// sRGB second colour: stripes, roof, trim.
    pub accent: [u8; 3],
    /// Metal flake amount under the clear coat.
    pub flake: u8,
    /// Roughness of the base coat: 0 is mirror gloss, 255 is chalk.
    pub roughness: u8,
    /// Clear coat strength.
    pub clearcoat: u8,
    /// Scratches, edge wear and dust.
    pub weathering: u8,
    pub stripes: StripePattern,
    /// Race number, 0..=99.
    pub number: u8,
    pub decals: [Decal; 4],
}

impl Default for PaintJob {
    fn default() -> Self {
        Self {
            base: [214, 38, 30],
            accent: [245, 240, 226],
            flake: 120,
            roughness: 70,
            clearcoat: 230,
            weathering: 60,
            stripes: StripePattern::Rally,
            number: 64,
            decals: [
                Decal {
                    art: DecalArt::Roundel,
                    face: DecalFace::Sides,
                    u: 128,
                    v: 110,
                    size: 120,
                    turn: 0,
                    color: [245, 240, 226],
                },
                Decal::default(),
                Decal::default(),
                Decal::default(),
            ],
        }
    }
}

/// A complete vehicle build. In JSON and RON files, fields that are left out get their default.
#[derive(Component, Clone, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
#[serde(default)]
pub struct Loadout {
    /// The name the player gave it.
    pub name: String,
    pub shell: Shell,
    pub drivetrain: Drivetrain,
    pub primary: PrimaryWeapon,
    pub secondary: SecondaryWeapon,
    pub core: PowerCore,
    pub paint: PaintJob,
}

/// Why a build cannot leave the garage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadoutIssue {
    DrivetrainDoesNotFit,
    SecondaryDoesNotFit,
    TooHeavy,
    TooMuchPower,
    TooHot,
}

impl LoadoutIssue {
    pub fn label(self) -> &'static str {
        match self {
            Self::DrivetrainDoesNotFit => "These wheels do not fit this shell",
            Self::SecondaryDoesNotFit => "This item needs a trailer hitch",
            Self::TooHeavy => "Over the weight limit",
            Self::TooMuchPower => "The battery cannot power all of this",
            Self::TooHot => "It would cook itself",
        }
    }
}

impl Loadout {
    /// The recommended build for a shell. Always legal.
    pub fn stock(shell: Shell) -> Self {
        use Drivetrain as D;
        use PowerCore as C;
        use PrimaryWeapon as P;
        use SecondaryWeapon as S;
        let (drivetrain, primary, secondary, core) = match shell {
            Shell::Dustmite => (D::Knobby, P::NailGatling, S::CapMines, C::NitroCapacitor),
            Shell::Zipline => (D::Slick, P::Torch, S::OilDispenser, C::NitroCapacitor),
            Shell::Brickhouse => (D::Slick, P::Mortar, S::HomingMissiles, C::HighRevBrushless),
            Shell::Nightshift => (D::Slick, P::NailGatling, S::EmpShock, C::HighRevBrushless),
            Shell::BigGulch => (D::Knobby, P::SawLauncher, S::RamPlow, C::TwinMotorTorque),
            Shell::Ridgeback => (
                D::Knobby,
                P::RailZapper,
                S::GlueDispenser,
                C::NitroCapacitor,
            ),
            Shell::Longhaul => (
                D::Slick,
                P::NailGatling,
                S::SentryTrailer,
                C::TwinMotorTorque,
            ),
            Shell::Slabside => (D::Slick, P::Torch, S::RamPlow, C::TwinMotorTorque),
            Shell::Thimble => (D::Treads, P::Mortar, S::HomingMissiles, C::TwinMotorTorque),
            Shell::Bulwark => (D::Treads, P::Mortar, S::EmpShock, C::TwinMotorTorque),
            Shell::Forkful => (
                D::Slick,
                P::SawLauncher,
                S::GlueDispenser,
                C::TwinMotorTorque,
            ),
            Shell::Skiff => (D::HoverPads, P::RailZapper, S::CapMines, C::NitroCapacitor),
        };
        Self {
            name: shell.spec().name.to_owned(),
            shell,
            drivetrain,
            primary,
            secondary,
            core,
            paint: PaintJob::factory(shell),
        }
    }

    pub fn limit(&self) -> Budget {
        let [weight, power, heat] = self.shell.spec().budget;
        Budget::new(weight, power, heat)
    }

    pub fn used(&self) -> Budget {
        self.drivetrain.cost() + self.primary.cost() + self.secondary.cost() + self.core.cost()
    }

    /// Everything wrong with the build. Empty means it is legal.
    pub fn issues(&self) -> Vec<LoadoutIssue> {
        let mut issues = Vec::new();
        if !self.drivetrain.fits(self.shell) {
            issues.push(LoadoutIssue::DrivetrainDoesNotFit);
        }
        if !self.secondary.fits(self.shell) {
            issues.push(LoadoutIssue::SecondaryDoesNotFit);
        }
        let (used, limit) = (self.used(), self.limit());
        if !Budget::new(used.weight, 0.0, 0.0).fits_in(limit) {
            issues.push(LoadoutIssue::TooHeavy);
        }
        if !Budget::new(0.0, used.power, 0.0).fits_in(limit) {
            issues.push(LoadoutIssue::TooMuchPower);
        }
        if !Budget::new(0.0, 0.0, used.heat).fits_in(limit) {
            issues.push(LoadoutIssue::TooHot);
        }
        issues
    }

    pub fn is_legal(&self) -> bool {
        self.issues().is_empty()
    }

    /// The build itself if it is legal, otherwise the stock build with the same name and paint.
    /// The server runs every loadout it receives through this.
    pub fn sanitized(mut self) -> Self {
        self.name = self
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(24)
            .collect();
        self.paint.number = self.paint.number.min(99);
        if self.is_legal() {
            return self;
        }
        Self {
            name: self.name,
            paint: self.paint,
            ..Self::stock(self.shell)
        }
    }

    /// Compact bytes for the network.
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).unwrap_or_default()
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        postcard::from_bytes::<Self>(bytes)
            .ok()
            .map(Self::sanitized)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str::<Self>(text)
            .map(Self::sanitized)
            .map_err(|e| e.to_string())
    }

    pub fn to_ron(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).unwrap_or_default()
    }

    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str::<Self>(text)
            .map(Self::sanitized)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stock_build_is_legal() {
        for shell in Shell::ALL {
            let loadout = Loadout::stock(shell);
            assert!(
                loadout.is_legal(),
                "{}: {:?}, used {:?} of {:?}",
                shell.spec().name,
                loadout.issues(),
                loadout.used(),
                loadout.limit()
            );
        }
    }

    #[test]
    fn no_shell_can_carry_the_most_expensive_of_everything() {
        for shell in Shell::ALL {
            let worst = |costs: Vec<Budget>| {
                costs.into_iter().fold(Budget::default(), |a, b| {
                    Budget::new(
                        a.weight.max(b.weight),
                        a.power.max(b.power),
                        a.heat.max(b.heat),
                    )
                })
            };
            let greedy = worst(PrimaryWeapon::ALL.map(PrimaryWeapon::cost).to_vec())
                + worst(PowerCore::ALL.map(PowerCore::cost).to_vec())
                + worst(
                    SecondaryWeapon::ALL
                        .into_iter()
                        .filter(|s| s.fits(shell))
                        .map(SecondaryWeapon::cost)
                        .collect(),
                )
                + worst(
                    Drivetrain::ALL
                        .into_iter()
                        .filter(|d| d.fits(shell))
                        .map(Drivetrain::cost)
                        .collect(),
                );
            let [weight, power, heat] = shell.spec().budget;
            assert!(
                !greedy.fits_in(Budget::new(weight, power, heat)),
                "{}",
                shell.spec().name
            );
        }
    }

    #[test]
    fn builds_survive_every_save_format() {
        for shell in Shell::ALL {
            let loadout = Loadout::stock(shell);
            assert_eq!(Loadout::decode(&loadout.encode()).unwrap(), loadout);
            assert_eq!(Loadout::from_json(&loadout.to_json()).unwrap(), loadout);
            assert_eq!(Loadout::from_ron(&loadout.to_ron()).unwrap(), loadout);
            assert!(
                loadout.encode().len() <= 96,
                "{} bytes",
                loadout.encode().len()
            );
        }
    }

    #[test]
    fn files_may_leave_fields_out() {
        let json = r#"{ "name": "Half a build", "shell": "Bulwark", "drivetrain": "Treads",
            "paint": { "base": [1, 2, 3] } }"#;
        let build = Loadout::from_json(json).unwrap();
        assert_eq!(build.shell, Shell::Bulwark);
        assert_eq!(build.paint.base, [1, 2, 3]);
        assert_eq!(build.paint.accent, PaintJob::default().accent);
        assert_eq!(
            Loadout::from_ron("(shell: Dustmite)").unwrap().shell,
            Shell::Dustmite
        );
    }

    #[test]
    fn illegal_builds_fall_back_to_stock() {
        let cheat = Loadout {
            name: "Cheater\n\u{7}".into(),
            drivetrain: Drivetrain::Treads,
            secondary: SecondaryWeapon::SentryTrailer,
            ..Loadout::stock(Shell::Dustmite)
        };
        let clean = cheat.sanitized();
        assert!(clean.is_legal());
        assert_eq!(clean.name, "Cheater");
    }
}
