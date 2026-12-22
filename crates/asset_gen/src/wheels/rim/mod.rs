//! Rims: a barrel the tyre sits on, a centre with spokes or windows, and the hardware on it.

mod designs;
mod hardware;
mod pressed;

use hardware::valve;
pub use hardware::{bolt, hex, nut};

use super::kit::{Profile, pattern};
use super::style::RimDesign;
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Everything a rim is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RimSpec {
    pub design: RimDesign,
    /// Radius of the seat the rubber sits on.
    pub radius: f32,
    /// Half the distance between the two beads of one tyre.
    pub bead: f32,
    /// Distance of the tyre middles from the wheel centre when there are two, else 0.
    pub twin: f32,
    /// Bolts and nuts.
    pub nuts: u32,
}

/// The meshes of one rim, one per material. Outer face towards `+X`.
pub struct RimMeshes {
    pub barrel: MeshData,
    pub face: MeshData,
    pub hardware: MeshData,
}

/// How far the flange stands out over the seat, and how thick the metal is, as shares of the radius.
const FLANGE: f32 = 0.075;
const METAL: f32 = 0.062;
/// Depth of the drop centre: the inside of the barrel is this much smaller than the seat.
const DROP: f32 = 0.10;

impl RimSpec {
    pub fn key(&self) -> String {
        format!(
            "{:?}:{:.3}:{:.3}:{:.3}:{}",
            self.design, self.radius, self.bead, self.twin, self.nuts
        )
    }

    fn metal(&self) -> f32 {
        self.radius * METAL
    }

    /// Radius of the clear space inside the barrel.
    pub fn inside(&self) -> f32 {
        self.radius * (1.0 - DROP) - self.metal()
    }

    /// Outer edge of the lip along the axle.
    pub fn lip(&self) -> f32 {
        self.twin + self.bead + self.metal()
    }

    /// Where the back of the centre is at the hub: brakes and hub stay behind it.
    pub fn hub_face(&self) -> f32 {
        designs::layout(self).seat
    }

    /// The furthest any spoke reaches back: brakes stay behind this.
    pub fn clear_back(&self) -> f32 {
        designs::layout(self).back
    }
}

pub fn rim(spec: &RimSpec) -> RimMeshes {
    let (face, hardware) = designs::center(spec);
    let mut barrels = MeshData::default();
    let one = barrel(spec);
    if spec.twin > 0.0 {
        for x in [spec.twin, -spec.twin] {
            barrels.append(&one, Transform::from_xyz(x, 0.0, 0.0));
        }
    } else {
        barrels = one;
    }
    if spec.design == RimDesign::BeadLock {
        barrels.append(&designs::clamp_ring(spec), Transform::IDENTITY);
    }
    let mut hardware = hardware;
    hardware.append(&valve(spec), Transform::IDENTITY);
    RimMeshes {
        barrel: barrels,
        face,
        hardware,
    }
}

/// The ring the tyre sits on, centred on its own tyre.
fn barrel(spec: &RimSpec) -> MeshData {
    let (r, b, t) = (spec.radius, spec.bead, spec.metal());
    let flange = r * (1.0 + FLANGE);
    let drop = r * (1.0 - DROP);
    let inside = spec.inside();
    let round = t * 0.5;
    let mut profile = Profile::new()
        .arc(flange - round, -b - round, round, 180.0, 360.0, 3)
        .to(flange, -b)
        .to(r + 0.3 * t, -b + 0.1 * t)
        .to(r, -b + 0.5 * t)
        .to(r, -b * 0.80)
        .to(drop, -b * 0.55)
        .to(drop, b * 0.35)
        .to(r, b * 0.72)
        .to(r, b - 0.5 * t)
        .to(r + 0.3 * t, b - 0.1 * t)
        .to(flange, b)
        .arc(flange - round, b + round, round, 0.0, 180.0, 4);
    // The visible inside, from the lip down to the centre.
    for (radius, along) in designs::dish(spec) {
        profile = profile.to(radius, along);
    }
    profile
        .to(inside, -b * 0.45)
        .to(r - t, -b * 0.78)
        .to(r - t, -b + 0.2 * t)
        .close()
        .revolve(((r * 104.0) as u32).clamp(48, 72))
}

/// `count` copies of a piece that points along `+X`, on a circle of radius `r` at height `x`.
fn circle_of(piece: &MeshData, count: u32, r: f32, x: f32, phase: f32) -> MeshData {
    let placed = piece.transformed(Transform::from_xyz(x, r, 0.0));
    pattern(&placed, count, phase * TAU / count as f32)
}

#[cfg(test)]
mod tests {
    use super::super::kit::{open_edges, signed_volume};
    use super::*;

    #[test]
    fn every_design_is_closed_and_stays_inside_the_lip() {
        for design in [
            RimDesign::FiveSpoke,
            RimDesign::DeepDish,
            RimDesign::Mesh,
            RimDesign::WagonSteel,
            RimDesign::BeadLock,
            RimDesign::TruckHub,
            RimDesign::RcStar,
        ] {
            let spec = RimSpec {
                design,
                radius: 0.41,
                bead: 0.22,
                twin: 0.0,
                nuts: 5,
            };
            let meshes = rim(&spec);
            for (name, mesh) in [
                ("barrel", &meshes.barrel),
                ("face", &meshes.face),
                ("hardware", &meshes.hardware),
            ] {
                assert_eq!(open_edges(mesh), 0, "{design:?} {name} leaks");
                assert!(signed_volume(mesh) > 0.0, "{design:?} {name} inside out");
                let far = mesh
                    .positions
                    .iter()
                    .map(|p| p.yz().length())
                    .fold(0.0, f32::max);
                assert!(far <= spec.radius * 1.09, "{design:?} {name}: {far}");
            }
        }
    }
}
