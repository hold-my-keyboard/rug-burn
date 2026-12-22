//! Tyres: slicks, knobbies and spiked foam, with raised lettering on the side wall.

pub mod flat;
mod tread;

use super::font;
use super::kit::{finish, revolve};
use super::section::Section;
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// The pattern of a tyre. The first group is the `Slick` drivetrain, the second the `Knobby` one; each
/// class of vehicle has its own version of both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tread {
    /// Square-shouldered drag slick with white letters.
    Drag,
    /// Low street slick with two rain grooves.
    Street,
    /// Round slick of a radio-controlled car.
    Race,
    /// Fat, nearly smooth balloon with fine ribs, for sand and for monster trucks.
    Balloon,
    /// Ribbed highway tyre.
    Highway,

    /// Rows of square pins.
    Pins,
    /// Many small blocks.
    Rally,
    /// Swept bars that meet in the middle, for the biggest wheels.
    Chevron,
    /// Interlocking blocks with shoulder claws and biters down the side wall.
    Claw,
    /// Deep cross bars for hauling.
    Traction,
    /// Soft foam full of little spikes.
    Spikes,
}

impl Tread {
    /// Height of blocks or spikes, as a share of the radius.
    fn stand(self) -> f32 {
        match self {
            Self::Drag | Self::Street | Self::Race | Self::Balloon | Self::Highway => 0.0,
            Self::Pins => 0.115,
            Self::Rally => 0.075,
            Self::Chevron => 0.115,
            Self::Claw => 0.105,
            Self::Traction => 0.085,
            Self::Spikes => 0.085,
        }
    }

    /// 2 is a balloon, 5 a flat crown with sharp shoulders.
    fn square(self) -> f32 {
        match self {
            Self::Drag => 4.6,
            Self::Street => 4.2,
            Self::Race => 3.2,
            Self::Balloon => 2.5,
            Self::Highway => 4.4,
            Self::Pins => 3.4,
            Self::Rally => 3.6,
            Self::Chevron => 3.0,
            Self::Claw => 3.2,
            Self::Traction => 3.8,
            Self::Spikes => 3.8,
        }
    }
}

/// Everything a tyre is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreSpec {
    pub tread: Tread,
    pub radius: f32,
    /// Overall width; of both tyres together for twins.
    pub width: f32,
    /// Radius where the rubber meets the rim.
    pub rim: f32,
    /// Two narrow tyres side by side, as at the back of a truck.
    pub twin: bool,
}

/// Width of one tyre of a pair, as a share of both.
const TWIN_SHARE: f32 = 0.47;
/// Position of the bead, as a share of the half width.
const BEAD: f32 = 0.74;
/// Faces around a tyre per unit of radius, and the least.
const AROUND: (f32, f32) = (52.0, 48.0);
/// How far lettering stands out, and how deep it is rooted.
const LETTER_RAISE: f32 = 0.014;
/// Angles of the two words.
const WORDS_AT: [f32; 2] = [0.0, PI];

impl TyreSpec {
    /// Names the shape in the store.
    pub fn key(&self) -> String {
        format!(
            "{:?}:{:.3}:{:.3}:{:.3}:{}",
            self.tread, self.radius, self.width, self.rim, self.twin
        )
    }

    /// Width of one tyre.
    pub fn single_width(&self) -> f32 {
        self.width * if self.twin { TWIN_SHARE } else { 1.0 }
    }

    /// Where the middles of the tyres are along the axle, outermost first.
    pub fn offsets(&self) -> Vec<f32> {
        if self.twin {
            let x = (self.width - self.single_width()) * 0.5;
            vec![x, -x]
        } else {
            vec![0.0]
        }
    }

    /// Half the distance between the two beads of one tyre: the rim is made to this.
    pub fn bead(&self) -> f32 {
        self.single_width() * 0.5 * BEAD
    }

    fn stand(&self) -> f32 {
        self.radius * self.tread.stand()
    }

    /// The bare carcass that blocks stand on.
    fn section(&self) -> Section {
        let stand = self.stand();
        // Shoulder lugs lean out over the side wall, so the carcass is a little narrower.
        let half = self.single_width() * 0.5 - stand * 0.55;
        Section::tyre(
            self.radius - stand,
            half,
            self.rim,
            self.bead(),
            self.tread.square(),
        )
    }

    /// The carcass with its grooves and ribs.
    fn moulded_section(&self) -> Section {
        let section = self.section();
        let half = self.single_width() * 0.5;
        let r = self.radius;
        let wall = r - self.rim;
        let fine = (0.010 + 0.006 * r).min(0.02);
        let section = section.rib(self.rim + wall * 0.17, fine * 1.3, fine).rib(
            self.rim + wall * 0.60,
            fine * 0.8,
            fine * 0.7,
        );
        match self.tread {
            // The worn band: a fine line where the contact patch ends.
            Tread::Drag => section.groove(half * 0.66, fine, fine * 1.1),
            Tread::Street => section.groove(half * 0.26, fine * 1.5, fine * 2.4).groove(
                half * 0.70,
                fine * 0.8,
                fine,
            ),
            Tread::Race => section.groove(half * 0.42, fine * 0.8, fine),
            Tread::Balloon => section
                .groove(0.0, fine * 1.6, fine * 1.8)
                .groove(half * 0.20, fine * 1.6, fine * 1.8)
                .groove(half * 0.40, fine * 1.6, fine * 1.8),
            Tread::Highway => section.groove(half * 0.22, fine * 1.2, fine * 2.6).groove(
                half * 0.62,
                fine * 1.2,
                fine * 2.6,
            ),
            _ => section,
        }
    }
}

/// The rubber of one wheel, outer side towards `+X`, axle along `X`, centred on the wheel centre.
pub fn tyre(spec: &TyreSpec) -> MeshData {
    let segments = (spec.radius * AROUND.0).max(AROUND.1) as u32;
    // The toe ends inside the metal of the rim.
    let liner = spec.rim * 0.975;
    let mut one = revolve(&spec.moulded_section().profile(liner).0, segments);
    one.append(&tread::blocks(spec, &spec.section()), Transform::IDENTITY);
    let mut out = MeshData::default();
    for x in spec.offsets() {
        out.append(&one, Transform::from_xyz(x, 0.0, 0.0));
    }
    if !white_letters(spec.tread) {
        out.append(&lettering(spec), Transform::IDENTITY);
    }
    out
}

/// Whether the lettering is white rubber, a mesh of its own.
pub fn white_letters(tread: Tread) -> bool {
    matches!(tread, Tread::Drag | Tread::Balloon | Tread::Chevron)
}

/// The two words on a side wall. Foam has no moulded side wall and no words.
fn words(tread: Tread) -> Option<[&'static str; 2]> {
    Some(match tread {
        Tread::Drag => ["GRIPJOY", "DRAG 64"],
        Tread::Street => ["GRIPJOY", "STREET 64"],
        Tread::Race => ["GRIPJOY", "RC 64"],
        Tread::Balloon => ["WALLOWER", "SOFT 64"],
        Tread::Highway => ["LONGMILE", "HAUL 64"],
        Tread::Pins => ["MUDLUNGE", "PINS 64"],
        Tread::Rally => ["MUDLUNGE", "RALLY 64"],
        Tread::Chevron => ["MUDLUNGE", "BIG 64"],
        Tread::Claw => ["MUDLUNGE", "CLAW 64"],
        Tread::Traction => ["LONGMILE", "TRACTION"],
        Tread::Spikes => return None,
    })
}

/// Middle radius and height of the letters: between the two ribs of the moulded section, and clear of
/// the lugs that come down the side wall.
fn letter_band(spec: &TyreSpec) -> (f32, f32) {
    let wall = spec.radius - spec.rim;
    (spec.rim + wall * 0.355, wall * 0.25)
}

/// Raised words on the outer side wall.
pub fn lettering(spec: &TyreSpec) -> MeshData {
    let Some(words) = words(spec.tread) else {
        return MeshData::default();
    };
    let section = spec.section();
    let (middle, height) = letter_band(spec);
    let raise = LETTER_RAISE * (spec.radius / 0.6).clamp(0.8, 1.8);
    let mut out = MeshData::default();
    for (word, phi0) in words.into_iter().zip(WORDS_AT) {
        let (mut flat, width) = font::text(word, height, raise, raise);
        for p in &mut flat.positions {
            let r = middle + p.y - height * 0.5;
            // Seen from outside, reading direction runs against the angle.
            let phi = phi0 - (p.x - width * 0.5) / middle;
            let (at, normal) = section.at(section.side_arc(r));
            let (sin, cos) = phi.sin_cos();
            let (r, a) = (at.x + normal.x * p.z, at.y + normal.y * p.z);
            *p = Vec3::new(a, r * cos, r * sin);
        }
        out.append(&flat, Transform::IDENTITY);
    }
    let mut out = finish(&out, 35.0);
    let x = spec.offsets()[0];
    for p in &mut out.positions {
        p.x += x;
    }
    out
}

/// Whether something `half` radians wide to each side would stand on a word at this angle.
fn under_a_word(spec: &TyreSpec, phi: f32, half: f32) -> bool {
    let (middle, height) = letter_band(spec);
    words(spec.tread).is_some_and(|words| {
        words.into_iter().zip(WORDS_AT).any(|(word, at)| {
            let reach = font::width(word, height) * 0.5 / middle + half;
            let away = (phi - at + PI).rem_euclid(TAU) - PI;
            away.abs() < reach
        })
    })
}

/// Angle of the `i`th of `n` pitches.
fn pitch_angle(i: u32, n: u32) -> f32 {
    i as f32 / n as f32 * TAU
}
