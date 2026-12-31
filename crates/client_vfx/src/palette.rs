//! Colours of smoke, dust and light.

use super::kit::paint;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Smoke of an explosion after the fire is out.
pub const DARK_SMOKE: LinearRgba = LinearRgba::rgb(0.095, 0.088, 0.082);
pub const GREY_SMOKE: LinearRgba = LinearRgba::rgb(0.34, 0.33, 0.32);
/// Powder smoke, steam, tyre smoke.
pub const WHITE_SMOKE: LinearRgba = LinearRgba::rgb(0.74, 0.73, 0.71);

/// Light of fire, for lamps.
pub const FIRE_LIGHT: LinearRgba = LinearRgba::rgb(1.0, 0.46, 0.14);
/// Light of a muzzle flash.
pub const FLASH_LIGHT: LinearRgba = LinearRgba::rgb(1.0, 0.74, 0.42);
/// Electricity: rail, EMP.
pub const ARC_LIGHT: LinearRgba = LinearRgba::rgb(0.32, 0.55, 1.0);

/// The colour of electricity at this brightness.
pub fn electric(nits: f32) -> LinearRgba {
    LinearRgba::rgb(0.30 * nits, 0.58 * nits, 1.0 * nits)
}

/// Dust that comes off a surface when something scrapes or hits it.
pub fn dust(ground: GroundSurface) -> LinearRgba {
    use GroundSurface as G;
    match ground {
        G::Hardwood => paint(196, 172, 140),
        // Years of dust come out of a rug: darker than its pile, or nobody would see it.
        G::Carpet => paint(164, 148, 127),
        G::Fabric => paint(196, 193, 192),
        G::PlasticTrack => paint(206, 196, 186),
        G::Cardboard => paint(186, 148, 104),
        G::Paper => paint(226, 222, 210),
        G::Metal => paint(170, 170, 172),
        G::HardPlastic => paint(206, 206, 210),
        G::Glass => paint(220, 226, 228),
        G::Rubber => paint(96, 92, 90),
        G::Soda => paint(142, 92, 60),
        G::Oil => paint(60, 50, 42),
        G::Glue => paint(236, 232, 214),
    }
}

/// What flies off a surface as solid bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bits {
    Splinters,
    Fluff,
    Paper,
    Shards,
    Glass,
    /// Nothing but sparks.
    Metal,
    /// Drops.
    Wet,
}

pub fn bits(ground: GroundSurface) -> Bits {
    use GroundSurface as G;
    match ground {
        G::Hardwood => Bits::Splinters,
        G::Carpet | G::Fabric => Bits::Fluff,
        G::Cardboard | G::Paper => Bits::Paper,
        G::PlasticTrack | G::HardPlastic | G::Rubber => Bits::Shards,
        G::Glass => Bits::Glass,
        G::Metal => Bits::Metal,
        G::Soda | G::Oil | G::Glue => Bits::Wet,
    }
}

/// Colour of those bits.
pub fn bit_color(ground: GroundSurface) -> LinearRgba {
    use GroundSurface as G;
    match ground {
        G::Hardwood => paint(214, 170, 112),
        G::Carpet => paint(226, 210, 186),
        G::Fabric => paint(236, 236, 240),
        G::PlasticTrack => paint(236, 106, 24),
        G::Cardboard => paint(178, 134, 86),
        G::Paper => paint(240, 236, 224),
        G::Metal => paint(150, 152, 156),
        G::HardPlastic => paint(206, 40, 34),
        G::Glass => paint(214, 236, 236),
        G::Rubber => paint(44, 42, 42),
        G::Soda => paint(92, 44, 22),
        G::Oil => paint(24, 18, 12),
        G::Glue => paint(244, 240, 220),
    }
}

/// Hard surfaces throw sparks and squeal; soft ones swallow both.
pub fn is_hard(ground: GroundSurface) -> bool {
    use GroundSurface as G;
    !matches!(
        ground,
        G::Carpet | G::Fabric | G::Soda | G::Oil | G::Glue | G::Rubber
    )
}
