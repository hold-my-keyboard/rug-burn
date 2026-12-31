//! What a build is good and bad at, worked out from the numbers the simulation really uses.
//!
//! Nothing here is a hand-written score: when somebody retunes a weapon, the garage tells the truth
//! about it without being touched.

use super::parts::{Part, Slot};
use core_sim::combat::{
    CANNON_BLAST, CANNON_TANK_BONUS, EMP_MAX, LOCK_TIME, MINE_ARM_TIME, NAIL_POP_CHANCE,
    SAW_BOUNCES, SAW_POP_CHANCE, SAW_SPEED, SENTRY_HEALTH, TORCH_BURN_SECONDS,
};
use core_sim::prelude::*;
use std::sync::LazyLock;

/// One row of the statistics panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stat {
    TopSpeed,
    Acceleration,
    Boost,
    Wood,
    Rug,
    Track,
    Firepower,
    Stamina,
    Armor,
    Ramming,
}

/// Longer than this without overheating is as good as for ever.
const LONG_ENOUGH: f32 = 20.0;

impl Stat {
    pub const ALL: [Self; 10] = [
        Self::TopSpeed,
        Self::Acceleration,
        Self::Boost,
        Self::Wood,
        Self::Rug,
        Self::Track,
        Self::Firepower,
        Self::Stamina,
        Self::Armor,
        Self::Ramming,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TopSpeed => "Top speed",
            Self::Acceleration => "Acceleration",
            Self::Boost => "Boost",
            Self::Wood => "Grip, wood",
            Self::Rug => "Grip, rug",
            Self::Track => "Grip, track",
            Self::Firepower => "Firepower",
            Self::Stamina => "Stays cool",
            Self::Armor => "Armor",
            Self::Ramming => "Ramming",
        }
    }

    /// What the number means, for the tooltip.
    pub fn help(self) -> &'static str {
        match self {
            Self::TopSpeed => "Scale speed on a wooden floor, without boost",
            Self::Acceleration => "Push from a standstill",
            Self::Boost => "Speed gained from one full tank",
            Self::Wood => "Cornering and braking on floorboards, desk and dresser",
            Self::Rug => "Cornering and braking on carpet and bedding",
            Self::Track => "Cornering and braking on the plastic stunt track",
            Self::Firepower => "Damage per second of the main weapon while it fires",
            Self::Stamina => "Seconds of full throttle and full fire before it overheats",
            Self::Armor => "Damage it takes from all sides before it is a wreck",
            Self::Ramming => "Damage it does by driving into somebody",
        }
    }

    pub fn value(self, build: &Loadout) -> f32 {
        let stats = VehicleStats::from_loadout(build);
        let grip = |ground: GroundSurface| stats.grip * ground.contact(build.drivetrain).grip;
        match self {
            Self::TopSpeed => scale_kmh(stats.top_speed),
            Self::Acceleration => stats.acceleration,
            Self::Boost => stats.boost_thrust * stats.boost_seconds,
            Self::Wood => grip(GroundSurface::Hardwood),
            Self::Rug => grip(GroundSurface::Carpet),
            Self::Track => grip(GroundSurface::PlasticTrack),
            Self::Firepower => fire(build, &stats).0,
            Self::Stamina => stamina(build, &stats),
            Self::Armor => {
                let a = stats.armor;
                stats.hit_points * 5.0 / (a.front + a.side + a.rear + a.top + a.under)
            }
            // Share of the crash that goes into the other car, if that one is of medium weight.
            Self::Ramming => {
                stats.ram_power * stats.mass / (stats.mass + Shell::Brickhouse.spec().mass)
            }
        }
    }

    /// Length of the bar: 1 is the best any car in the game can do.
    pub fn share(self, value: f32) -> f32 {
        (value / BEST[self as usize]).clamp(0.0, 1.0)
    }

    /// Units where a player knows them, a score out of 100 elsewhere.
    pub fn text(self, value: f32) -> String {
        match self {
            Self::TopSpeed => format!("{value:.0} km/h"),
            Self::Firepower => format!("{value:.0} /s"),
            Self::Stamina if value >= LONG_ENOUGH => "for ever".into(),
            Self::Stamina => format!("{value:.1} s"),
            Self::Armor => format!("{value:.0} HP"),
            _ => format!("{:.0}", self.share(value) * 100.0),
        }
    }
}

/// Damage per second and heat per second of the main weapon with the trigger held.
fn fire(build: &Loadout, stats: &VehicleStats) -> (f32, f32) {
    let spec = build.primary.spec();
    // A rail shot has to be charged every time; the gatling spins up only once.
    let charge = if build.primary == PrimaryWeapon::RailZapper {
        spec.warm_up
    } else {
        0.0
    };
    let interval = spec.interval * stats.fire_interval + charge;
    let tank = build.primary == PrimaryWeapon::Mortar && build.shell.class() == VehicleClass::Tank;
    let damage = spec.damage * if tank { CANNON_TANK_BONUS } else { 1.0 };
    (damage / interval, spec.heat / interval)
}

fn stamina(build: &Loadout, stats: &VehicleStats) -> f32 {
    let gain = fire(build, stats).1 + stats.engine_heat - stats.cooling;
    if gain <= 1.0 / LONG_ENOUGH {
        LONG_ENOUGH
    } else {
        1.0 / gain
    }
}

/// Every build that can be bolted together, over budget or not.
fn all_builds() -> impl Iterator<Item = Loadout> {
    Shell::ALL.into_iter().flat_map(|shell| {
        let stock = Loadout::stock(shell);
        Slot::ALL[1..].iter().fold(vec![stock], |builds, slot| {
            builds
                .iter()
                .flat_map(|build| {
                    slot.parts()
                        .into_iter()
                        .filter(move |part| part.misfit(shell).is_none())
                        .map(|part| swapped(build, part))
                })
                .collect()
        })
    })
}

static BEST: LazyLock<[f32; Stat::ALL.len()]> = LazyLock::new(|| {
    let mut best = [f32::EPSILON; Stat::ALL.len()];
    for build in all_builds().filter(Loadout::is_legal) {
        for (stat, best) in Stat::ALL.into_iter().zip(&mut best) {
            *best = best.max(stat.value(&build));
        }
    }
    best
});

/// The build with one part replaced. A shell keeps the other parts.
fn swapped(build: &Loadout, part: Part) -> Loadout {
    let mut build = build.clone();
    match part {
        Part::Shell(s) => build.shell = s,
        Part::Drivetrain(d) => build.drivetrain = d,
        Part::Primary(p) => build.primary = p,
        Part::Secondary(s) => build.secondary = s,
        Part::Core(c) => build.core = c,
    }
    build
}

/// Good and bad things about a part, most important first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub pros: Vec<String>,
    pub cons: Vec<String>,
}

/// More lines than this do not fit the panel and nobody reads them.
const MOST_LINES: usize = 4;
/// Smaller differences are not worth a line.
const NOTICEABLE: f32 = 0.05;
/// Gadgets change little but the weight: only real differences count there.
const NOTICEABLE_GADGET: f32 = 0.12;

/// Pros and cons of a part on this build, compared with the other parts for the same place.
pub fn facts(part: Part, build: &Loadout) -> Facts {
    let mut facts = Facts::default();
    traits(part, build, &mut facts);
    compare(part, build, &mut facts);
    facts.pros.truncate(MOST_LINES);
    facts.cons.truncate(MOST_LINES);
    facts
}

/// Differences in the statistics against the average of the alternatives, largest first.
fn compare(part: Part, build: &Loadout, facts: &mut Facts) {
    let with = |other: Part| match other {
        Part::Shell(shell) => Loadout::stock(shell),
        _ => swapped(build, other),
    };
    let alternatives: Vec<Loadout> = part
        .slot()
        .parts()
        .into_iter()
        .filter(|other| *other != part && other.misfit(build.shell).is_none())
        .map(with)
        .collect();
    if alternatives.is_empty() {
        return;
    }
    let mine = with(part);
    let least = if part.slot() == Slot::Secondary {
        NOTICEABLE_GADGET
    } else {
        NOTICEABLE
    };
    let mut changes: Vec<(f32, Stat)> = Stat::ALL
        .into_iter()
        .map(|stat| {
            let average =
                alternatives.iter().map(|b| stat.value(b)).sum::<f32>() / alternatives.len() as f32;
            (stat.value(&mine) / average - 1.0, stat)
        })
        .filter(|(change, _)| change.abs() >= least)
        .collect();
    changes.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    for (change, stat) in changes {
        let name = stat.label().to_lowercase();
        let line = format!("{name} {:+.0}%", change * 100.0);
        let mut line = line.replace('-', "\u{2212}");
        if let Some(first) = line.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        if change > 0.0 {
            facts.pros.push(line);
        } else {
            facts.cons.push(line);
        }
    }
}

fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

/// What a part does that no bar shows.
fn traits(part: Part, build: &Loadout, facts: &mut Facts) {
    let mut pro = |line: String| facts.pros.push(line);
    let mut cons = Vec::new();
    let mut con = |line: String| cons.push(line);
    match part {
        Part::Shell(shell) => {
            let (good, bad) = match shell.class() {
                VehicleClass::Buggy => (
                    "Small, quick to turn and hard to hit",
                    "Anything heavy can drive over it",
                ),
                VehicleClass::Muscle => (
                    "Slides on the handbrake, has no weakness",
                    "Has no real speciality either",
                ),
                VehicleClass::Crawler => (
                    "Climbs over books and over buggies",
                    "High centre of gravity, big target",
                ),
                VehicleClass::BigRig => ("Unstoppable in a straight line", "Turns like a wardrobe"),
                VehicleClass::Tank => (
                    "Turns on the spot and takes a beating",
                    "Everybody arrives before it does",
                ),
                VehicleClass::Loader => (
                    "Drives sideways, lifts and throws things",
                    "Built for work, not for speed",
                ),
            };
            pro(good.into());
            con(bad.into());
        }
        Part::Drivetrain(tires) => {
            let rug = GroundSurface::Carpet.contact(tires);
            let wood = GroundSurface::Hardwood.contact(tires);
            if matches!(tires, Drivetrain::Treads | Drivetrain::HoverPads) {
                pro("Cannot be popped".into());
            } else {
                con("Nails and blades can pop them".into());
            }
            if rug.grip >= wood.grip * 0.95 {
                pro("Holds the rug as well as the floor".into());
            } else {
                con(format!(
                    "Loses {} of its grip on the rug",
                    percent(1.0 - rug.grip / wood.grip)
                ));
            }
            if rug.drag >= 6.5 {
                con("The rug drags it down".into());
            }
            if tires == Drivetrain::HoverPads {
                con("Glides a little wide in every corner".into());
            }
            if wood.drag >= 3.5 {
                con("Rolls heavily on any floor".into());
            }
            let oil = GroundSurface::Oil.contact(tires).grip;
            if oil >= 0.9 {
                pro("Puddles do nothing to it".into());
            } else if oil < 0.2 {
                con("Hopeless in oil".into());
            }
        }
        Part::Primary(weapon) => {
            let spec = weapon.spec();
            let kick = scale_kmh(spec.recoil / VehicleStats::from_loadout(build).mass.sqrt());
            match weapon {
                PrimaryWeapon::NailGatling => {
                    pro("Hits the moment you fire".into());
                    pro(format!(
                        "{} chance per hit to pop a tyre",
                        percent(NAIL_POP_CHANCE)
                    ));
                    con(format!("Takes {} s to spin up", spec.warm_up));
                    con("Scatters more the longer it runs".into());
                }
                PrimaryWeapon::Mortar => {
                    pro(format!(
                        "Blast reaches {CANNON_BLAST:.0} cm, near misses count"
                    ));
                    let pause = spec.interval * VehicleStats::from_loadout(build).fire_interval;
                    con(format!("{pause:.1} s between shells: a miss hurts"));
                    match build.shell.class() {
                        VehicleClass::Tank => pro("Flat and hard shot from a tank turret".into()),
                        VehicleClass::Buggy => con("Lobbed on a light shell: aim ahead".into()),
                        _ => con("The shell takes its time: aim ahead".into()),
                    }
                }
                PrimaryWeapon::RailZapper => {
                    pro(format!("Reaches {:.0} cm in no time at all", spec.range));
                    pro("Goes through toys, arcs to a second car".into());
                    con(format!("{} s to charge a full shot", spec.warm_up));
                    con(format!(
                        "One shot is {} of the heat limit",
                        percent(spec.heat)
                    ));
                }
                PrimaryWeapon::Torch => {
                    pro(format!(
                        "Keeps burning {TORCH_BURN_SECONDS} s after you stop"
                    ));
                    pro("Sets oil puddles on fire".into());
                    con(format!("Reaches only {:.0} cm", spec.range));
                }
                PrimaryWeapon::SawLauncher => {
                    pro("Hold to charge: full power crosses the room".into());
                    pro("Flies, drops, then rolls on along the ground".into());
                    pro(format!(
                        "Bounces up to {SAW_BOUNCES} times, also around corners"
                    ));
                    pro(format!("{} chance to cut a tyre", percent(SAW_POP_CHANCE)));
                    con(format!(
                        "Needs {:.1} s to cross its range",
                        spec.range / SAW_SPEED[1]
                    ));
                }
            }
            if kick > 12.0 {
                con(format!("Kicks this car back at {kick:.0} km/h"));
            }
        }
        Part::Secondary(item) => {
            let spec = item.spec();
            match item {
                SecondaryWeapon::HomingMissiles => {
                    pro(format!("Locks on in {LOCK_TIME} s, then steers itself"));
                    pro(format!(
                        "{} missiles, {:.0} damage each",
                        spec.ammo, spec.damage
                    ));
                    con("Loses you behind furniture".into());
                }
                SecondaryWeapon::CapMines => {
                    pro(format!(
                        "{} mines that wait {:.0} s for a guest",
                        spec.ammo, spec.life
                    ));
                    pro("Makes no heat".into());
                    con(format!("Needs {MINE_ARM_TIME} s before it goes off"));
                    con("Only for people who follow you".into());
                }
                SecondaryWeapon::GlueDispenser => {
                    pro(format!("Holds everybody up for {:.0} s", spec.life));
                    pro("Can be thrown ahead or dropped behind".into());
                    con("Does no damage at all".into());
                }
                SecondaryWeapon::OilDispenser => {
                    pro(format!("No grip for anybody for {:.0} s", spec.life));
                    pro("Burns when somebody lights it".into());
                    con("Your own wheels slip on it too".into());
                }
                SecondaryWeapon::EmpShock => {
                    pro(format!("Switches cars off for up to {EMP_MAX} s"));
                    pro(format!("Reaches {:.0} cm in every direction", spec.radius));
                    con(format!("{:.0} s between two shocks", spec.cooldown));
                    con(format!(
                        "Each one is {} of the heat limit",
                        percent(spec.heat)
                    ));
                }
                SecondaryWeapon::RamPlow => {
                    let with = VehicleStats::from_loadout(&swapped(build, part));
                    let mut bare = build.clone();
                    bare.secondary = SecondaryWeapon::CapMines;
                    let without = VehicleStats::from_loadout(&bare);
                    pro(format!(
                        "Takes {} less from the front",
                        percent(1.0 - with.armor.front / without.armor.front)
                    ));
                    pro("Never runs out".into());
                    con("Does nothing to anybody far away".into());
                }
                SecondaryWeapon::SentryTrailer => {
                    pro(format!(
                        "A gun that guards {:.0} cm for {:.0} s",
                        spec.radius, spec.life
                    ));
                    con(format!("{:.0} s until the next trailer", spec.reload));
                    con(format!("{SENTRY_HEALTH:.0} damage and it is scrap"));
                }
            }
        }
        Part::Core(core) => {
            let stats = VehicleStats::from_loadout(&swapped(build, part));
            match core {
                PowerCore::HighRevBrushless => {}
                PowerCore::TwinMotorTorque => pro("Pushes anything out of the way".into()),
                PowerCore::NitroCapacitor => {
                    pro(format!("{:.1} s of nitro in the tank", stats.boost_seconds));
                }
            }
            // The share of the cooling that the motor alone eats up at full throttle.
            let eaten = stats.engine_heat / stats.cooling;
            if eaten > 0.25 {
                con(format!(
                    "Full throttle eats {} of the cooling",
                    percent(eaten)
                ));
            } else {
                pro("Runs cool".into());
            }
        }
    }
    facts.cons.extend(cons);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_reach_the_end_for_somebody_and_never_overflow() {
        for stat in Stat::ALL {
            let shares: Vec<f32> = all_builds()
                .filter(Loadout::is_legal)
                .map(|b| stat.share(stat.value(&b)))
                .collect();
            let top = shares.iter().copied().fold(0.0, f32::max);
            assert!((top - 1.0).abs() < 1e-4, "{stat:?} {top}");
            assert!(shares.iter().all(|s| s.is_finite() && *s > 0.0));
            // A bar that looks the same for every car tells nobody anything.
            let low = shares.iter().copied().fold(1.0, f32::min);
            assert!(low < 0.8, "{stat:?} {low}");
        }
    }

    #[test]
    fn stats_agree_with_the_simulation() {
        let build = Loadout::stock(Shell::Dustmite);
        let stats = VehicleStats::from_loadout(&build);
        assert_eq!(Stat::TopSpeed.value(&build), scale_kmh(stats.top_speed));
        let slick = swapped(&build, Part::Drivetrain(Drivetrain::Slick));
        assert!(Stat::Rug.value(&build) > Stat::Rug.value(&slick));
        assert!(Stat::Wood.value(&build) < Stat::Wood.value(&slick));
    }

    #[test]
    fn every_part_has_something_good_and_something_bad_on_every_shell() {
        for shell in Shell::ALL {
            let build = Loadout::stock(shell);
            for part in Slot::ALL.into_iter().flat_map(Slot::parts) {
                if part.misfit(shell).is_some() {
                    continue;
                }
                let facts = facts(part, &build);
                assert!(!facts.pros.is_empty(), "{shell:?} {part:?}");
                assert!(!facts.cons.is_empty(), "{shell:?} {part:?}");
                assert!(facts.pros.len() <= MOST_LINES && facts.cons.len() <= MOST_LINES);
                for line in facts.pros.iter().chain(&facts.cons) {
                    assert!(line.chars().count() <= 44, "{} {line}", line.len());
                    assert!(!line.contains("inf") && !line.contains("NaN"), "{line}");
                }
            }
        }
    }

    #[test]
    fn comparisons_point_the_right_way() {
        let build = Loadout::stock(Shell::Brickhouse);
        let treads = facts(Part::Drivetrain(Drivetrain::Treads), &build);
        assert!(
            treads.cons.iter().any(|l| l.contains("Top speed")),
            "{treads:?}"
        );
        let nitro = facts(Part::Core(PowerCore::NitroCapacitor), &build);
        assert!(nitro.pros.iter().any(|l| l.contains("Boost")), "{nitro:?}");
    }
}
