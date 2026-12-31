//! The grounds and the kinds of tyres.

/// What is under the tyres. Same order as the simulation's ground surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Floor {
    Hardwood,
    Carpet,
    Fabric,
    PlasticTrack,
    Cardboard,
    Paper,
    Metal,
    HardPlastic,
    Glass,
    Rubber,
    Soda,
    Oil,
    Glue,
}

/// What rolls over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tyre {
    Slick,
    Knobby,
    /// Mecanum wheels: a ring of small rollers.
    Rollers,
    Treads,
}

impl Floor {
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
}

/// What the tyre adds to the floor's sound.
#[derive(Clone, Copy, Debug)]
pub struct TyreSound {
    pub roll: f32,
    /// Distance between knobs or rollers in units and how strongly they chop the noise.
    pub knobs: (f32, f32),
}

impl Tyre {
    pub fn sound(self) -> TyreSound {
        match self {
            Self::Slick => TyreSound {
                roll: 1.0,
                knobs: (0.3, 0.06),
            },
            Self::Knobby => TyreSound {
                roll: 1.3,
                knobs: (0.46, 0.75),
            },
            Self::Rollers => TyreSound {
                roll: 1.15,
                knobs: (0.62, 0.65),
            },
            Self::Treads => TyreSound {
                roll: 1.0,
                knobs: (0.6, 0.5),
            },
        }
    }
}
