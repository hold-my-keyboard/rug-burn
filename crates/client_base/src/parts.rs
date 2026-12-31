//! The five places a part goes, and every part that can go there, as one type for the interface.

use core_sim::loadout::Budget;
use core_sim::prelude::*;

/// A place on the car that takes one part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Slot {
    #[default]
    Shell,
    Drivetrain,
    Primary,
    Secondary,
    Core,
}

impl Slot {
    pub const ALL: [Self; 5] = [
        Self::Shell,
        Self::Drivetrain,
        Self::Primary,
        Self::Secondary,
        Self::Core,
    ];

    /// Every part made for this place, whether it fits the current shell or not.
    pub fn parts(self) -> Vec<Part> {
        match self {
            Self::Shell => Shell::ALL.map(Part::Shell).to_vec(),
            Self::Drivetrain => Drivetrain::ALL.map(Part::Drivetrain).to_vec(),
            Self::Primary => PrimaryWeapon::ALL.map(Part::Primary).to_vec(),
            Self::Secondary => SecondaryWeapon::ALL.map(Part::Secondary).to_vec(),
            Self::Core => PowerCore::ALL.map(Part::Core).to_vec(),
        }
    }
}

/// Anything that can be picked from a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Shell(Shell),
    Drivetrain(Drivetrain),
    Primary(PrimaryWeapon),
    Secondary(SecondaryWeapon),
    Core(PowerCore),
}

impl Part {
    /// Every part there is, shells first.
    pub fn all() -> impl Iterator<Item = Self> {
        Slot::ALL.into_iter().flat_map(Slot::parts)
    }

    pub fn slot(self) -> Slot {
        match self {
            Self::Shell(_) => Slot::Shell,
            Self::Drivetrain(_) => Slot::Drivetrain,
            Self::Primary(_) => Slot::Primary,
            Self::Secondary(_) => Slot::Secondary,
            Self::Core(_) => Slot::Core,
        }
    }

    /// The part a build has in this place.
    pub fn of(build: &Loadout, slot: Slot) -> Self {
        match slot {
            Slot::Shell => Self::Shell(build.shell),
            Slot::Drivetrain => Self::Drivetrain(build.drivetrain),
            Slot::Primary => Self::Primary(build.primary),
            Slot::Secondary => Self::Secondary(build.secondary),
            Slot::Core => Self::Core(build.core),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Shell(s) => s.spec().name,
            Self::Drivetrain(d) => d.label(),
            Self::Primary(p) => p.label(),
            Self::Secondary(s) => s.label(),
            Self::Core(c) => c.label(),
        }
    }

    /// One dry line for the card.
    pub fn line(self) -> &'static str {
        match self {
            Self::Shell(s) => s.spec().blurb,
            Self::Drivetrain(d) => match d {
                Drivetrain::Slick => "Sticks to wood like gum. The rug sticks back.",
                Drivetrain::Knobby => "Eats carpet. Climbs books it never read.",
                Drivetrain::Treads => "Cannot be popped. Cannot be hurried either.",
                Drivetrain::HoverPads => "No grip, no problem. Puddles wave back.",
            },
            Self::Primary(p) => match p {
                PrimaryWeapon::NailGatling => "Quantity is a quality.",
                PrimaryWeapon::Mortar => "Knocks first. Then comes in anyway.",
                PrimaryWeapon::RailZapper => "Charge. Hold breath. Delete.",
                PrimaryWeapon::Torch => "Friendly up close. That is the problem.",
                PrimaryWeapon::SawLauncher => "Bounces off walls and off good advice.",
            },
            Self::Secondary(s) => match s {
                SecondaryWeapon::HomingMissiles => "Four small friends who know where you parked.",
                SecondaryWeapon::CapMines => "A surprise party in a bottle cap.",
                SecondaryWeapon::GlueDispenser => "White glue, black humour.",
                SecondaryWeapon::OilDispenser => "Turns a corner into a suggestion.",
                SecondaryWeapon::EmpShock => "Rub on carpet. Touch friend.",
                SecondaryWeapon::RamPlow => "For people who find aiming tiresome.",
                SecondaryWeapon::SentryTrailer => "Unhitch it. It holds the grudge for you.",
            },
            Self::Core(c) => match c {
                PowerCore::HighRevBrushless => "Screams off the line, then keeps screaming.",
                PowerCore::TwinMotorTorque => "Slow to anger. Moves furniture.",
                PowerCore::NitroCapacitor => "An ordinary motor with one very bad habit.",
            },
        }
    }

    /// What it takes out of the budget. A shell gives a budget instead.
    pub fn cost(self) -> Option<Budget> {
        match self {
            Self::Shell(_) => None,
            Self::Drivetrain(d) => Some(d.cost()),
            Self::Primary(p) => Some(p.cost()),
            Self::Secondary(s) => Some(s.cost()),
            Self::Core(c) => Some(c.cost()),
        }
    }

    /// Why it cannot be bolted onto this shell at all, whatever the budget says. Short: it has to
    /// fit across the picture on a card.
    pub fn misfit(self, shell: Shell) -> Option<&'static str> {
        use core_sim::shells::DriveKind;
        match self {
            Self::Drivetrain(d) if !d.fits(shell) => Some(match (d, shell.spec().drive) {
                (Drivetrain::HoverPads, _) => "Hover shells only",
                (_, DriveKind::Hover) => "This shell floats",
                (Drivetrain::Treads, DriveKind::Mecanum) => "Roller hubs only",
                (_, DriveKind::Tracked) => "Runs on its own tracks",
                _ => "Does not fit",
            }),
            Self::Secondary(s) if !s.fits(shell) => Some("Needs a trailer hitch"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn misfits_agree_with_the_rules() {
        for shell in Shell::ALL {
            for drivetrain in Drivetrain::ALL {
                let misfit = Part::Drivetrain(drivetrain).misfit(shell);
                assert_eq!(misfit.is_none(), drivetrain.fits(shell));
            }
            for secondary in SecondaryWeapon::ALL {
                let misfit = Part::Secondary(secondary).misfit(shell);
                assert_eq!(misfit.is_none(), secondary.fits(shell));
            }
        }
    }

    #[test]
    fn every_part_knows_its_place_and_has_a_line() {
        let parts: Vec<Part> = Part::all().collect();
        assert_eq!(parts.len(), 12 + 4 + 5 + 7 + 3);
        for part in parts {
            assert!(part.slot().parts().contains(&part));
            assert!((10..=80).contains(&part.line().len()), "{}", part.line());
        }
    }
}
