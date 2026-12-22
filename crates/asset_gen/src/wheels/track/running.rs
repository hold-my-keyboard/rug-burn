//! The wheels inside a belt: road wheels, sprocket, idler and rollers. Outer face towards `+X`.

use crate::mesh::MeshData;
use crate::wheels::kit::{Profile, pattern};
use crate::wheels::plate::{Cell, Relief, Window, arc, plate, sector};
use crate::wheels::rim::bolt;
use crate::wheels::stamp::{self, half_circle, half_window};
use bevy::prelude::*;
use std::f32::consts::PI;

/// Two discs with a slot between them for the guide horns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwinWheel {
    pub radius: f32,
    /// Inner and outer edge of one disc along the axle.
    pub slot: f32,
    pub edge: f32,
    /// Holes in the outer disc.
    pub holes: u32,
    pub kind: WheelKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelKind {
    /// Rubber tyre, round holes.
    Road,
    /// Bare steel with spokes.
    Idler,
}

pub struct TwinWheelMeshes {
    pub rubber: MeshData,
    pub metal: MeshData,
    pub hardware: MeshData,
}

impl TwinWheel {
    pub fn key(&self) -> String {
        format!(
            "{:?}:{:.3}:{:.3}:{:.3}:{}",
            self.kind, self.radius, self.slot, self.edge, self.holes
        )
    }

    pub fn build(&self) -> TwinWheelMeshes {
        let r = self.radius;
        let width = self.edge - self.slot;
        let mut rubber = MeshData::default();
        let mut metal = MeshData::default();
        let rim = match self.kind {
            WheelKind::Road => r * 0.80,
            WheelKind::Idler => r,
        };
        for side in [1.0, -1.0] {
            let middle = side * (self.slot + self.edge) * 0.5;
            let at = Transform::from_xyz(middle, 0.0, 0.0);
            if self.kind == WheelKind::Road {
                rubber.append(&band(r, rim * 0.97, width), at);
            }
            metal.append(&felloe(rim, rim * 0.80, width), at);
        }
        metal.append(&self.outer_disc(rim), Transform::IDENTITY);
        metal.append(&self.inner_disc(rim), Transform::IDENTITY);
        TwinWheelMeshes {
            rubber,
            metal,
            hardware: self.hardware(rim),
        }
    }

    /// Where the hub stands and where the disc meets its rim.
    fn heights(&self) -> (f32, f32) {
        let width = self.edge - self.slot;
        (self.edge - width * 0.10, self.slot + width * 0.36)
    }

    /// A cone with holes from the rim up to a turned hub.
    fn outer_disc(&self, rim: f32) -> MeshData {
        let (hub, edge) = self.heights();
        let half = PI / self.holes as f32;
        let (inner, reach) = (rim * 0.34, rim * 0.84);
        let window = match self.kind {
            WheelKind::Road => Window::circle(
                Vec2::X * rim * 0.605,
                (rim * 0.605 * half.sin() * 0.66).min(rim * 0.150),
            ),
            WheelKind::Idler => {
                // Straight spokes, narrower towards the rim.
                let mut hole = arc(rim * 0.75, -half * 0.70, half * 0.70, 6);
                hole.extend(arc(rim * 0.46, half * 0.52, -half * 0.52, 3));
                Window::new(&hole, rim * 0.05)
            }
        };
        let cell = Cell {
            border: sector(inner, reach, half, 5, 6, 4),
            window: Some(window),
        };
        // Height of the cone, over the shoulder that joins it to the hub.
        let shoulder = edge + (hub - edge) * 0.45;
        let front = |p: Vec2| {
            let t = (p.length() - inner) / (reach - inner);
            shoulder + (edge - shoulder) * t
        };
        let back = |p: Vec2| front(p) - rim * 0.075;
        let relief = Relief {
            front: &front,
            back: &back,
            bevel: rim * 0.030,
            bevel_steps: 1,
            rows: 1,
        };
        let mut out = plate(&[cell], self.holes, &relief);
        let r = rim;
        let turned = Profile::new()
            .corner(0.0, shoulder - r * 0.12)
            .corner(r * 0.40, shoulder - r * 0.12)
            .corner(r * 0.40, shoulder - r * 0.02)
            .to(r * 0.385, shoulder + r * 0.025)
            .to(r * 0.35, shoulder + r * 0.045)
            .to(r * 0.32, shoulder + (hub - shoulder) * 0.55)
            .to(r * 0.30, hub - r * 0.03)
            .to(r * 0.275, hub)
            .corner(0.0, hub)
            .close()
            .revolve(24);
        out.append(&turned, Transform::IDENTITY);
        out
    }

    /// The far disc is plain: one only sees it through the holes and in the slot.
    fn inner_disc(&self, rim: f32) -> MeshData {
        let (_, edge) = self.heights();
        let thick = rim * 0.09;
        Profile::new()
            .corner(0.0, -self.edge * 0.98)
            .corner(rim * 0.24, -self.edge * 0.98)
            .corner(rim * 0.24, -edge - thick)
            .corner(rim * 0.84, -edge - thick * 0.5)
            .corner(rim * 0.84, -edge + thick * 0.5)
            .corner(rim * 0.22, -edge + thick)
            .corner(rim * 0.22, edge - thick * 0.5)
            .corner(0.0, edge - thick * 0.5)
            .close()
            .revolve(20)
    }

    fn hardware(&self, rim: f32) -> MeshData {
        let (hub, _) = self.heights();
        let r = rim;
        let mut out = Profile::new()
            .corner(0.0, hub - r * 0.05)
            .corner(r * 0.145, hub - r * 0.05)
            .to(r * 0.145, hub + r * 0.045)
            .to(r * 0.120, hub + r * 0.075)
            .to(r * 0.060, hub + r * 0.085)
            .corner(0.0, hub + r * 0.088)
            .close()
            .revolve(20);
        let count = if self.holes > 6 { 8 } else { 6 };
        let ring = bolt(r * 0.044).transformed(Transform::from_xyz(hub, r * 0.205, 0.0));
        out.append(&pattern(&ring, count, 0.0), Transform::IDENTITY);
        out
    }
}

fn around(radius: f32) -> u32 {
    ((radius * 90.0) as u32).clamp(20, 44)
}

/// The rubber on a road wheel: rounded edges and a fine groove in the middle of the side.
fn band(outer: f32, inner: f32, width: f32) -> MeshData {
    let h = width * 0.5;
    let k = (outer - inner) * 0.30;
    Profile::new()
        .corner(inner, -h)
        .to(outer - k, -h)
        .to(outer - k * 0.3, -h + k * 0.3)
        .to(outer, -h + k)
        .to(outer, h - k)
        .to(outer - k * 0.3, h - k * 0.3)
        .to(outer - k, h)
        .corner(inner, h)
        .close()
        .revolve(around(outer))
}

/// The steel ring under the rubber, thicker at its edges.
fn felloe(outer: f32, inner: f32, width: f32) -> MeshData {
    let h = width * 0.5;
    let lip = (outer - inner) * 0.35;
    Profile::new()
        .corner(inner + lip, -h * 0.97)
        .corner(outer, -h * 0.97)
        .corner(outer, h * 0.97)
        .to(outer - lip * 0.6, h * 1.04)
        .corner(outer - lip, h * 1.04)
        .corner(inner + lip * 0.8, h * 0.70)
        .corner(inner, h * 0.30)
        .corner(inner, -h * 0.30)
        .close()
        .revolve(around(outer))
}

/// How far the middle of a sprocket lies behind its teeth, as a share of its radius.
const DISH: f32 = 0.11;
/// Sprockets with more teeth than this have a web with spokes instead of a hole under every tooth.
const HOLE_PER_TOOTH: u32 = 12;
const WEB_SPOKES: u32 = 6;

/// The wheel whose teeth push the pins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SprocketWheel {
    pub teeth: u32,
    /// Radius on which the pins lie.
    pub radius: f32,
    /// How thick what the teeth grip is: half of it is the depth of the valleys.
    pub pin: f32,
    /// How much longer than thick it is, half of it. 0 for a round pin.
    pub grip: f32,
    /// How far the teeth stand out past the pins.
    pub rise: f32,
    /// Position of the toothed rings along the axle, and their thickness.
    pub ring: f32,
    pub thick: f32,
}

pub struct SprocketMeshes {
    pub metal: MeshData,
    pub hardware: MeshData,
}

impl SprocketWheel {
    pub fn key(&self) -> String {
        format!(
            "{}:{:.4}:{:.3}:{:.4}:{:.4}:{:.3}:{:.3}",
            self.teeth, self.radius, self.pin, self.grip, self.rise, self.ring, self.thick
        )
    }

    pub fn build(&self) -> SprocketMeshes {
        let r = self.radius;
        let ring = self.toothed_ring();
        let mut metal = ring.transformed(Transform::from_xyz(self.ring, 0.0, 0.0));
        // The far ring is the same one turned round. Pins point straight up, so the teeth stay in step.
        let turned =
            Transform::from_xyz(-self.ring, 0.0, 0.0).with_rotation(Quat::from_rotation_y(PI));
        metal.append(&ring, turned);
        let x = self.ring - r * DISH;
        let drum = Profile::new()
            .corner(0.0, -x)
            .corner(r * 0.50, -x)
            .to(r * 0.46, -x * 0.70)
            .to(r * 0.46, x * 0.70)
            .corner(r * 0.50, x)
            .corner(0.0, x)
            .close()
            .revolve(28);
        metal.append(&drum, Transform::IDENTITY);

        // A stepped cover with bolts: the end of the final drive.
        let face = x + self.thick * 0.5;
        let mut hardware = Profile::new()
            .corner(0.0, face - r * 0.10)
            .corner(r * 0.36, face - r * 0.10)
            .to(r * 0.36, face + r * 0.020)
            .to(r * 0.335, face + r * 0.045)
            .corner(r * 0.20, face + r * 0.045)
            .to(r * 0.19, face + r * 0.085)
            .to(r * 0.16, face + r * 0.105)
            .corner(0.0, face + r * 0.105)
            .close()
            .revolve(28);
        let one =
            bolt(r * 0.036).transformed(Transform::from_xyz(face + r * 0.045, r * 0.272, 0.0));
        hardware.append(&pattern(&one, 10, 0.0), Transform::IDENTITY);
        SprocketMeshes { metal, hardware }
    }

    /// A flat ring with a seat for every pin. Small wheels have a hole under every tooth, large ones
    /// a web with spokes. One pin position points straight up.
    fn toothed_ring(&self) -> MeshData {
        let r = self.radius;
        let half = PI / self.teeth as f32;
        let seat = self.pin * 0.55;
        let tip = r + self.rise;
        let few = self.teeth <= HOLE_PER_TOOTH;
        // From the bottom of a seat up its side.
        let steps = if few { 3 } else { 2 };
        let mut side: Vec<Vec2> = (0..=steps)
            .map(|k| {
                let turn = k as f32 / steps as f32 * PI * 0.47;
                Vec2::new(r - seat * turn.cos(), self.grip + seat * turn.sin())
            })
            .collect();
        // Up to the middle of the tooth. It is thinner at the tip than between the pins, or a link
        // could not leave.
        let root = r * half.sin() - (self.grip + seat) * half.cos();
        let narrow = (tip * (half * 0.36).sin()).min(root * 0.6).max(tip * 0.01);
        side.push(Vec2::from_angle(half - (narrow / tip).asin()) * tip);
        side.push(Vec2::from_angle(half) * tip * 1.004);
        let other = side.iter().rev().map(|p| Vec2::new(p.x, -p.y));
        let mut outer: Vec<Vec2> = other.chain(side.iter().copied()).collect();
        // A round seat has one lowest point, not two.
        outer.dedup();
        let thick = self.thick * 0.5;
        let bevel = self.thick * 0.22;
        let deep = r * DISH;
        let (hole, inner) = if few {
            let at = r * 0.69;
            (
                vec![half_circle(half, at, at * half.sin() * 0.56, 7)],
                r * 0.45,
            )
        } else {
            (Vec::new(), r * 0.77)
        };
        let ring = stamp::sector(half, &outer, &hole, inner, if few { 3 } else { 1 });
        let mut out = stamp::stamp(&ring, self.teeth, -thick, thick, bevel, 1);
        if !few {
            // The web is thinner than the ring it carries.
            let half = PI / WEB_SPOKES as f32;
            let window = half_window(half, r * 0.705, r * 0.46, (r * 0.055, r * 0.080), r * 0.045);
            let web = stamp::sector(half, &arc(r * 0.80, -half, half, 5), &[window], r * 0.38, 3);
            let web = stamp::stamp(&web, WEB_SPOKES, -thick * 0.6, thick * 0.6, bevel, 1);
            out.append(&web, Transform::IDENTITY);
        }
        // The middle lies deeper, so that the cover on it does not stand out past the teeth.
        let edge = thick * 0.45;
        let dish = Profile::new()
            .corner(0.0, -deep - thick * 0.9)
            .corner(r * 0.41, -deep - thick * 0.9)
            .corner(r * 0.51, -edge)
            .corner(r * 0.51, edge)
            .corner(r * 0.40, thick * 0.9 - deep)
            .corner(0.0, thick * 0.9 - deep)
            .close()
            .revolve(28);
        out.append(&dish, Transform::IDENTITY);
        out
    }
}

/// A small double roller on a stub axle that carries the upper run. The axle ends `reach` inside.
pub fn roller(radius: f32, slot: f32, edge: f32, reach: f32) -> MeshData {
    let mut out = MeshData::default();
    let width = edge - slot;
    for side in [1.0, -1.0] {
        let at = Transform::from_xyz(side * (slot + edge) * 0.5, 0.0, 0.0);
        out.append(&band(radius, radius * 0.4, width), at);
    }
    let axle = Profile::new()
        .corner(0.0, -reach)
        .corner(radius * 0.42, -reach)
        .to(radius * 0.42, edge + width * 0.06)
        .to(radius * 0.34, edge + width * 0.14)
        .corner(0.0, edge + width * 0.14)
        .close()
        .revolve(14);
    out.append(&axle, Transform::IDENTITY);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::kit::{open_edges, signed_volume};

    #[test]
    fn everything_inside_a_belt_is_closed() {
        let mut all = Vec::new();
        for (kind, holes) in [
            (WheelKind::Road, 6),
            (WheelKind::Idler, 6),
            (WheelKind::Road, 10),
        ] {
            let wheel = TwinWheel {
                radius: 0.4,
                slot: 0.065,
                edge: 0.31,
                holes,
                kind,
            }
            .build();
            all.extend([wheel.rubber, wheel.metal, wheel.hardware]);
        }
        let sprocket = SprocketWheel {
            teeth: 9,
            radius: 0.43,
            pin: 0.08,
            grip: 0.0,
            rise: 0.05,
            ring: 0.42,
            thick: 0.05,
        }
        .build();
        all.extend([sprocket.metal, sprocket.hardware]);
        all.push(roller(0.1, 0.06, 0.25, 0.4));
        for (i, mesh) in all.iter().enumerate() {
            assert_eq!(open_edges(mesh), 0, "{i} leaks");
            assert!(signed_volume(mesh) >= 0.0, "{i} is inside out");
        }
    }

    #[test]
    fn a_long_connector_lies_between_two_teeth() {
        let wheel = SprocketWheel {
            teeth: 10,
            radius: 0.43,
            pin: 0.09,
            grip: 0.043,
            rise: 0.056,
            ring: 0.42,
            thick: 0.05,
        };
        let mesh = wheel.toothed_ring();
        assert_eq!(open_edges(&mesh), 0);
        // What lies in the seat straight up: a bar with round ends, 0.088 to each side.
        let nearest = mesh
            .positions
            .iter()
            .filter(|p| p.y > 0.0)
            .map(|p| Vec2::new(p.y - wheel.radius, (p.z.abs() - wheel.grip).max(0.0)).length())
            .fold(f32::MAX, f32::min);
        assert!(nearest > wheel.pin * 0.5, "{nearest}");
        // And the teeth are still there.
        let tip = mesh.positions.iter().map(|p| p.yz().length());
        let tip = tip.fold(0.0, f32::max);
        assert!((tip / (wheel.radius + wheel.rise) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_sprocket_has_a_valley_straight_up() {
        let wheel = SprocketWheel {
            teeth: 9,
            radius: 0.43,
            pin: 0.08,
            grip: 0.0,
            rise: 0.05,
            ring: 0.42,
            thick: 0.05,
        };
        let mesh = wheel.toothed_ring();
        let top = mesh
            .positions
            .iter()
            .filter(|p| p.y > wheel.radius * 0.8 && p.z.abs() < 0.005)
            .map(|p| p.y)
            .fold(0.0, f32::max);
        assert!(top < wheel.radius - wheel.pin * 0.4, "{top}");
    }
}
