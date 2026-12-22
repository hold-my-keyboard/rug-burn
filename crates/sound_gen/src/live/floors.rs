//! How every ground and every kind of tyre sounds, as data.

/// A resonance of rolling noise: centre in Hz, sharpness, loudness.
pub type Band = (f32, f32, f32);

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

/// The sound of rolling and sliding on one floor.
#[derive(Clone, Copy, Debug)]
pub struct FloorSound {
    /// The hollow note of what the car drives on: floorboards, a box, a track piece.
    pub body: Band,
    pub hum: Band,
    pub hiss: Band,
    /// Distance between joints in units (0 = none), their loudness and their knock in Hz.
    pub seam: (f32, f32, f32),
    /// Crackles per unit of way, their loudness and centre: crumbs, creases, sticky soda.
    pub grit: (f32, f32, f32),
    /// Tyre squeal: loudness and pitch.
    pub squeal: (f32, f32),
    /// Dry scrubbing of a slide.
    pub scrub: Band,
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

    pub fn sound(self) -> &'static FloorSound {
        &FLOORS[self as usize]
    }
}

static FLOORS: [FloorSound; 13] = [
    // Hardwood: a hollow floor with a joint every board.
    FloorSound {
        body: (118.0, 1.6, 1.0),
        hum: (430.0, 0.9, 0.45),
        hiss: (2600.0, 0.6, 0.10),
        seam: (11.0, 0.55, 190.0),
        grit: (0.02, 0.15, 2500.0),
        squeal: (0.85, 760.0),
        scrub: (1100.0, 0.8, 0.8),
    },
    // Carpet: swallows everything but a soft rush.
    FloorSound {
        body: (85.0, 0.8, 0.28),
        hum: (260.0, 0.7, 0.36),
        hiss: (1500.0, 0.5, 0.22),
        seam: (0.0, 0.0, 200.0),
        grit: (0.0, 0.0, 1500.0),
        squeal: (0.0, 500.0),
        scrub: (620.0, 0.5, 1.0),
    },
    // Fabric
    FloorSound {
        body: (70.0, 0.8, 0.28),
        hum: (190.0, 0.7, 0.30),
        hiss: (900.0, 0.5, 0.12),
        seam: (0.0, 0.0, 200.0),
        grit: (0.0, 0.0, 1500.0),
        squeal: (0.0, 500.0),
        scrub: (420.0, 0.5, 0.7),
    },
    // Plastic track: a thin trough that sings, with a clack at every joint.
    FloorSound {
        body: (310.0, 2.0, 0.80),
        hum: (760.0, 1.2, 0.50),
        hiss: (3400.0, 0.7, 0.20),
        seam: (24.0, 1.0, 520.0),
        grit: (0.0, 0.0, 2500.0),
        squeal: (0.9, 940.0),
        scrub: (1700.0, 0.9, 0.7),
    },
    // Cardboard: a drum that crinkles.
    FloorSound {
        body: (165.0, 1.8, 1.05),
        hum: (380.0, 1.2, 0.40),
        hiss: (2000.0, 0.5, 0.10),
        seam: (0.0, 0.0, 200.0),
        grit: (0.45, 0.55, 2800.0),
        squeal: (0.2, 540.0),
        scrub: (900.0, 0.6, 0.9),
    },
    // Paper
    FloorSound {
        body: (120.0, 1.0, 0.45),
        hum: (420.0, 0.8, 0.30),
        hiss: (3000.0, 0.5, 0.18),
        seam: (0.0, 0.0, 200.0),
        grit: (0.35, 0.40, 4200.0),
        squeal: (0.2, 620.0),
        scrub: (1900.0, 0.6, 0.8),
    },
    // Metal
    FloorSound {
        body: (240.0, 3.0, 0.70),
        hum: (900.0, 2.5, 0.50),
        hiss: (4200.0, 1.0, 0.26),
        seam: (0.0, 0.0, 600.0),
        grit: (0.02, 0.2, 3500.0),
        squeal: (0.9, 1180.0),
        scrub: (2600.0, 1.2, 0.8),
    },
    // Hard plastic: the studs of toy bricks hum under the wheels.
    FloorSound {
        body: (360.0, 1.8, 0.60),
        hum: (880.0, 1.2, 0.50),
        hiss: (3000.0, 0.7, 0.18),
        seam: (0.8, 0.22, 900.0),
        grit: (0.0, 0.0, 2500.0),
        squeal: (0.75, 880.0),
        scrub: (1600.0, 0.9, 0.8),
    },
    // Glass
    FloorSound {
        body: (420.0, 2.0, 0.32),
        hum: (1200.0, 1.0, 0.25),
        hiss: (5200.0, 0.7, 0.16),
        seam: (0.0, 0.0, 900.0),
        grit: (0.01, 0.2, 5200.0),
        squeal: (1.0, 1350.0),
        scrub: (2800.0, 1.0, 0.5),
    },
    // Rubber
    FloorSound {
        body: (100.0, 1.2, 0.50),
        hum: (300.0, 0.8, 0.25),
        hiss: (1200.0, 0.5, 0.06),
        seam: (0.0, 0.0, 200.0),
        grit: (0.0, 0.0, 1500.0),
        squeal: (0.65, 510.0),
        scrub: (700.0, 0.6, 0.9),
    },
    // Soda: the tyres peel off the floor with every turn.
    FloorSound {
        body: (110.0, 1.2, 0.35),
        hum: (700.0, 0.7, 0.30),
        hiss: (3600.0, 0.5, 0.45),
        seam: (0.0, 0.0, 200.0),
        grit: (1.4, 0.55, 1700.0),
        squeal: (0.0, 600.0),
        scrub: (1400.0, 0.5, 0.7),
    },
    // Oil
    FloorSound {
        body: (90.0, 1.0, 0.30),
        hum: (500.0, 0.6, 0.25),
        hiss: (4200.0, 0.5, 0.40),
        seam: (0.0, 0.0, 200.0),
        grit: (0.0, 0.0, 2500.0),
        squeal: (0.0, 600.0),
        scrub: (3000.0, 0.5, 0.45),
    },
    // Glue
    FloorSound {
        body: (90.0, 1.2, 0.40),
        hum: (420.0, 0.8, 0.30),
        hiss: (1500.0, 0.6, 0.30),
        seam: (0.0, 0.0, 200.0),
        grit: (2.2, 0.75, 900.0),
        squeal: (0.0, 500.0),
        scrub: (600.0, 0.7, 1.0),
    },
];

/// What the tyre adds to the floor's sound.
#[derive(Clone, Copy, Debug)]
pub struct TyreSound {
    pub roll: f32,
    pub squeal: f32,
    pub scrub: f32,
    /// Distance between knobs or rollers in units and how strongly they chop the noise.
    pub knobs: (f32, f32),
}

impl Tyre {
    pub fn sound(self) -> TyreSound {
        match self {
            Self::Slick => TyreSound {
                roll: 1.0,
                squeal: 1.0,
                scrub: 1.0,
                knobs: (0.3, 0.06),
            },
            Self::Knobby => TyreSound {
                roll: 1.3,
                squeal: 0.12,
                scrub: 1.3,
                knobs: (0.46, 0.75),
            },
            Self::Rollers => TyreSound {
                roll: 1.15,
                squeal: 0.15,
                scrub: 0.8,
                knobs: (0.62, 0.65),
            },
            Self::Treads => TyreSound {
                roll: 1.0,
                squeal: 0.0,
                scrub: 1.2,
                knobs: (0.6, 0.5),
            },
        }
    }
}
