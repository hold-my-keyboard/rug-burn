//! What the ground is made of, as far as tyres care.

use crate::loadout::Drivetrain;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Put this on every collider a vehicle can drive on. Colliders without it count as [`Hardwood`].
///
/// [`Hardwood`]: GroundSurface::Hardwood
#[derive(
    Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize,
)]
#[reflect(Component)]
pub enum GroundSurface {
    /// Varnished floorboards, desk and dresser tops.
    #[default]
    Hardwood,
    /// Shag rug: drags on slicks.
    Carpet,
    /// Bedding, clothes, socks.
    Fabric,
    /// Snap-together stunt track: the best grip there is.
    PlasticTrack,
    Cardboard,
    /// Book covers and pages.
    Paper,
    Metal,
    /// Toy blocks and bricks.
    HardPlastic,
    Glass,
    /// Rubber and foam: sneaker soles, erasers.
    Rubber,
    /// Spilled soda: sticky, slows everything.
    Soda,
    /// Sprayed oil: almost no grip.
    Oil,
    /// Sprayed glue: grabs hold.
    Glue,
}

/// How a tyre behaves on a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TireContact {
    /// Friction multiplier, 1 = slick on hardwood.
    pub grip: f32,
    /// Rolling resistance in units/s² at full speed.
    pub drag: f32,
}

impl GroundSurface {
    pub const ALL: [Self; 13] = [
        Self::Hardwood,
        Self::Carpet,
        Self::Fabric,
        Self::PlasticTrack,
        Self::Cardboard,
        Self::Paper,
        Self::Metal,
        Self::HardPlastic,
        Self::Glass,
        Self::Rubber,
        Self::Soda,
        Self::Oil,
        Self::Glue,
    ];

    /// Finds a surface by its variant name, for collision shapes named in Blender.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| format!("{s:?}") == name)
    }

    pub fn contact(self, tires: Drivetrain) -> TireContact {
        let c = |grip, drag| TireContact { grip, drag };
        if tires == Drivetrain::HoverPads {
            // An air cushion does not care, except that glue still catches the skirt.
            return if self == Self::Glue {
                c(0.9, 10.0)
            } else {
                c(1.0, 2.0)
            };
        }
        let slick = match self {
            Self::Hardwood => c(1.0, 2.0),
            Self::Carpet => c(0.62, 32.0),
            Self::Fabric => c(0.62, 24.0),
            Self::PlasticTrack => c(1.12, 1.0),
            Self::Cardboard => c(0.92, 3.0),
            Self::Paper => c(0.88, 3.0),
            Self::Metal => c(0.85, 1.5),
            Self::HardPlastic => c(0.9, 2.0),
            Self::Glass => c(0.7, 1.5),
            Self::Rubber => c(1.15, 4.0),
            Self::Soda => c(0.60, 50.0),
            Self::Oil => c(0.16, 1.0),
            Self::Glue => c(1.2, 72.0),
        };
        match tires {
            Drivetrain::Slick | Drivetrain::HoverPads => slick,
            Drivetrain::Knobby => match self {
                Self::Carpet | Self::Fabric => c(1.0, 3.0),
                Self::Paper | Self::Cardboard | Self::HardPlastic | Self::Rubber => c(1.05, 3.0),
                Self::Soda => c(0.75, 38.0),
                Self::Oil => c(0.28, 2.0),
                _ => c(slick.grip * 0.86, slick.drag + 2.5),
            },
            Drivetrain::Treads => match self {
                Self::Carpet | Self::Fabric => c(1.0, 5.0),
                Self::Soda => c(0.85, 30.0),
                Self::Oil => c(0.4, 3.0),
                Self::Glue => c(1.1, 55.0),
                _ => c(slick.grip * 0.95, slick.drag + 4.0),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tyre_has_a_home_ground() {
        let grip = |s: GroundSurface, t| s.contact(t).grip;
        use Drivetrain::*;
        use GroundSurface::*;
        assert!(grip(Hardwood, Slick) > grip(Hardwood, Knobby));
        assert!(grip(PlasticTrack, Slick) > grip(PlasticTrack, Knobby));
        assert!(grip(Carpet, Knobby) > grip(Carpet, Slick));
        assert!(grip(Oil, Treads) > grip(Oil, Slick));
        assert!(Carpet.contact(Slick).drag > Carpet.contact(Knobby).drag);
    }
}
