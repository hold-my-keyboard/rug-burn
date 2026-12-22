//! Which rims go with which car. There is no rim menu in the garage: the shell decides what fits and
//! the paint job picks among it, so a car looks as if one person had put it together.

use crate::surface::{Surface, SurfaceKind};
use core_sim::loadout::PaintJob;
use core_sim::shells::{Shell, VehicleClass};

/// The shape of a rim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RimDesign {
    /// Five tapered spokes with a ridge, a deep polished lip and five nuts.
    FiveSpoke,
    /// Three-piece tuner wheel: split spokes far inside, a stepped lip with a ring of small bolts.
    DeepDish,
    /// Crossed thin spokes.
    Mesh,
    /// Pressed steel with slots and a chrome cap.
    WagonSteel,
    /// Clamp ring with bolts around the edge, thick windowed centre, planetary hub.
    BeadLock,
    /// Truck wheel: ten hand holes, ten nuts, hub cap.
    TruckHub,
    /// One-piece moulded star with a hex nut in the middle, as on radio-controlled cars.
    RcStar,
}

impl RimDesign {
    pub const ALL: [Self; 7] = [
        Self::FiveSpoke,
        Self::DeepDish,
        Self::Mesh,
        Self::WagonSteel,
        Self::BeadLock,
        Self::TruckHub,
        Self::RcStar,
    ];
}

/// What a rim is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RimFinish {
    /// All bright.
    Chrome,
    /// Spokes in the accent colour of the paint job, polished lip.
    Accent,
    /// Dark spokes, polished lip.
    Dark,
    /// Gold spokes, chrome lip.
    Gold,
    /// Dark spokes, the lip or clamp ring in the accent colour.
    Ring,
}

/// Everything about a rim that is not its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RimStyle {
    pub design: RimDesign,
    pub finish: RimFinish,
}

impl RimFinish {
    /// The spokes and the middle.
    pub fn face(self) -> Surface {
        match self {
            Self::Chrome => SurfaceKind::Chrome.into(),
            Self::Accent => SurfaceKind::TrimPaint.into(),
            Self::Dark | Self::Ring => SurfaceKind::Gunmetal.into(),
            Self::Gold => SurfaceKind::Brass.into(),
        }
    }

    /// Wheels inside a belt, roller wheels and pads: painted, so that they show between the rubber.
    pub fn painted(self) -> Surface {
        match self {
            Self::Chrome => SurfaceKind::Chrome.into(),
            Self::Gold => SurfaceKind::Brass.into(),
            Self::Accent | Self::Dark | Self::Ring => SurfaceKind::TrimPaint.into(),
        }
    }

    /// The barrel and the lip.
    pub fn barrel(self) -> Surface {
        match self {
            Self::Chrome | Self::Gold => SurfaceKind::Chrome.into(),
            Self::Accent | Self::Dark => SurfaceKind::BrushedSteel.into(),
            Self::Ring => SurfaceKind::TrimPaint.into(),
        }
    }

    /// Nuts, bolts and caps.
    pub fn hardware(self) -> Surface {
        match self {
            Self::Chrome => SurfaceKind::Gunmetal.into(),
            _ => SurfaceKind::Chrome.into(),
        }
    }
}

/// Paint with this much flake wants show wheels.
const SHOWY_FLAKE: u8 = 170;
/// Paint this worn wants plain steel wheels.
const RATTY_WEAR: u8 = 150;
/// Paint this rough is matte, and gets dark wheels.
const MATTE_ROUGHNESS: u8 = 140;

/// The rims a shell wears with a paint job. The same input always gives the same rims.
pub fn rim_style(shell: Shell, paint: &PaintJob) -> RimStyle {
    use RimDesign as D;
    // For every shell: its own look, the plain one, the showy one.
    let [own, plain, showy] = match shell {
        Shell::Dustmite => [D::WagonSteel, D::BeadLock, D::RcStar],
        Shell::Zipline => [D::RcStar, D::WagonSteel, D::Mesh],
        Shell::Brickhouse => [D::FiveSpoke, D::WagonSteel, D::Mesh],
        Shell::Nightshift => [D::DeepDish, D::FiveSpoke, D::Mesh],
        Shell::BigGulch => [D::BeadLock, D::WagonSteel, D::FiveSpoke],
        Shell::Ridgeback => [D::WagonSteel, D::BeadLock, D::DeepDish],
        _ if shell.class() == VehicleClass::BigRig => [D::TruckHub; 3],
        _ => [D::BeadLock; 3],
    };
    let design = if paint.weathering >= RATTY_WEAR {
        plain
    } else if paint.flake >= SHOWY_FLAKE {
        showy
    } else {
        own
    };
    let finish = if paint.roughness >= MATTE_ROUGHNESS {
        if design == D::BeadLock {
            RimFinish::Ring
        } else {
            RimFinish::Dark
        }
    } else if paint.flake >= SHOWY_FLAKE {
        RimFinish::Gold
    } else {
        match design {
            D::WagonSteel | D::RcStar => RimFinish::Accent,
            D::FiveSpoke => RimFinish::Dark,
            D::BeadLock => RimFinish::Ring,
            D::DeepDish | D::Mesh => RimFinish::Gold,
            // One of the two rigs is all polish, the other works for a living.
            D::TruckHub if shell == Shell::Slabside => RimFinish::Accent,
            D::TruckHub => RimFinish::Chrome,
        }
    };
    RimStyle { design, finish }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paint_job_picks_the_rims() {
        let own = rim_style(Shell::Brickhouse, &PaintJob::default());
        assert_eq!(own.design, RimDesign::FiveSpoke);
        let worn = PaintJob {
            weathering: 220,
            ..PaintJob::default()
        };
        assert_eq!(
            rim_style(Shell::Brickhouse, &worn).design,
            RimDesign::WagonSteel
        );
        let sparkling = PaintJob {
            flake: 255,
            ..PaintJob::default()
        };
        assert_ne!(rim_style(Shell::Brickhouse, &sparkling), own);
    }
}
